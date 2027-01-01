//! What is kept of the values of all faces and cells: the extremes, the counts, and the worst.

use std::collections::BTreeMap;

use glam::DVec3;

use crate::foam::{SMALL, V_SMALL};
use crate::mesh::Mesh;
use crate::{BlockQuality, Limits, Measure, Summary, WorstCell};

/// A cell, by the place of its block and its own place there.
pub(crate) type Cell = (usize, usize);

/// The extremes of a block.
#[derive(Clone, Copy, Debug)]
struct Extremes {
    min_cosine: f64,
    max_skewness: f64,
    max_aspect_ratio: f64,
    min_volume: f64,
}

impl Default for Extremes {
    fn default() -> Self {
        Self {
            min_cosine: 1.0,
            max_skewness: 0.0,
            max_aspect_ratio: 0.0,
            min_volume: f64::INFINITY,
        }
    }
}

/// A cell with a value beyond a limit; the larger `rank`, the worse.
#[derive(Clone, Copy, Debug)]
struct Poor {
    cell: Cell,
    value: f64,
    rank: f64,
}

/// The worst cells for one measure.
#[derive(Clone, Debug, Default)]
struct Worst {
    /// How many are wanted. Twice as many are kept before the better half goes, and a cell
    /// can be there for several of its faces.
    n: usize,
    found: Vec<Poor>,
}

impl Worst {
    /// The most that are kept before those that are better go.
    fn room(&self) -> usize {
        16 * self.n + 64
    }

    fn take(&mut self, poor: Poor) {
        if self.n == 0 {
            return;
        }
        self.found.push(poor);
        if self.found.len() >= self.room() {
            self.tidy();
        }
    }

    /// Leaves each cell once, with its worst value, and only as many as are wanted.
    fn tidy(&mut self) {
        let mut by_cell: BTreeMap<Cell, Poor> = BTreeMap::new();
        for poor in self.found.drain(..) {
            let kept = by_cell.entry(poor.cell).or_insert(poor);
            if poor.rank > kept.rank {
                *kept = poor;
            }
        }
        self.found = by_cell.into_values().collect();
        self.found
            .sort_by(|a, b| b.rank.total_cmp(&a.rank).then(a.cell.cmp(&b.cell)));
        self.found.truncate(self.n);
    }
}

/// Everything that is kept while the cells are gone through.
#[derive(Clone, Debug)]
pub(crate) struct Tally {
    severe_cosine: f64,
    skewness_limit: f64,
    aspect_ratio_limit: f64,
    blocks: Vec<Extremes>,
    summary: Summary,
    sum_cosines: f64,
    n_cosines: u64,
    non_orthogonal: Worst,
    skew: Worst,
    long: Worst,
    without_volume: Worst,
}

impl Tally {
    /// An empty one for a mesh of `n_blocks` blocks.
    pub(crate) fn new(n_blocks: usize, limits: &Limits) -> Self {
        let worst = Worst {
            n: limits.max_worst,
            found: Vec::new(),
        };
        Self {
            severe_cosine: limits.non_orthogonality.to_radians().cos(),
            skewness_limit: limits.skewness,
            aspect_ratio_limit: limits.aspect_ratio,
            blocks: vec![Extremes::default(); n_blocks],
            summary: Summary {
                n_cells: 0,
                n_inner_faces: 0,
                max_non_orthogonality: 0.0,
                average_non_orthogonality: 0.0,
                n_severely_non_orthogonal: 0,
                n_non_orthogonality_errors: 0,
                max_skewness: 0.0,
                n_skew: 0,
                max_aspect_ratio: 0.0,
                n_long: 0,
                min_volume: f64::INFINITY,
                max_volume: f64::NEG_INFINITY,
                total_volume: 0.0,
                n_negative_volumes: 0,
                min_face_area: f64::INFINITY,
                max_face_area: f64::NEG_INFINITY,
                n_wrongly_oriented: 0,
            },
            sum_cosines: 0.0,
            n_cosines: 0,
            non_orthogonal: worst.clone(),
            skew: worst.clone(),
            long: worst.clone(),
            without_volume: worst,
        }
    }

    /// Takes the cosine at a face between the `cells`. Both sides of a coupled face are asked
    /// for, and only the first `is_counted` in the average.
    pub(crate) fn take_cosine(&mut self, cells: &[Cell], cosine: f64, is_counted: bool) {
        if is_counted {
            self.sum_cosines += cosine;
            self.n_cosines += 1;
        }
        for (block, _) in cells {
            let extremes = &mut self.blocks[*block];
            extremes.min_cosine = extremes.min_cosine.min(cosine);
        }
        if cosine < self.severe_cosine {
            if cosine > SMALL {
                self.summary.n_severely_non_orthogonal += 1;
            } else {
                self.summary.n_non_orthogonality_errors += 1;
            }
            for cell in cells {
                self.non_orthogonal.take(Poor {
                    cell: *cell,
                    value: degrees(cosine),
                    rank: -cosine,
                });
            }
        }
    }

    /// Takes the skewness of a face of the `cells`.
    pub(crate) fn take_skewness(&mut self, cells: &[Cell], skewness: f64, is_counted: bool) {
        for (block, _) in cells {
            let extremes = &mut self.blocks[*block];
            extremes.max_skewness = extremes.max_skewness.max(skewness);
        }
        if skewness > self.skewness_limit {
            self.summary.n_skew += u64::from(is_counted);
            for cell in cells {
                self.skew.take(Poor {
                    cell: *cell,
                    value: skewness,
                    rank: skewness,
                });
            }
        }
    }

    /// Takes the area of a face and the volumes between it and the centres of its cells.
    pub(crate) fn take_face(&mut self, area: f64, pyramids: &[f64]) {
        let summary = &mut self.summary;
        summary.n_inner_faces += u64::from(pyramids.len() == 2);
        summary.min_face_area = summary.min_face_area.min(area);
        summary.max_face_area = summary.max_face_area.max(area);
        let n_wrong = pyramids.iter().filter(|volume| **volume < -SMALL).count();
        summary.n_wrongly_oriented += n_wrong as u64;
    }

    /// Takes the volume and the aspect ratio of a cell.
    pub(crate) fn take_cell(&mut self, cell: Cell, volume: f64, aspect_ratio: f64) {
        let extremes = &mut self.blocks[cell.0];
        extremes.min_volume = extremes.min_volume.min(volume);
        extremes.max_aspect_ratio = extremes.max_aspect_ratio.max(aspect_ratio);
        let summary = &mut self.summary;
        summary.n_cells += 1;
        summary.total_volume += volume;
        summary.max_volume = summary.max_volume.max(volume);
        if volume < V_SMALL {
            summary.n_negative_volumes += 1;
            self.without_volume.take(Poor {
                cell,
                value: volume,
                rank: -volume,
            });
        }
        if aspect_ratio > self.aspect_ratio_limit {
            summary.n_long += 1;
            self.long.take(Poor {
                cell,
                value: aspect_ratio,
                rank: aspect_ratio,
            });
        }
    }

    /// Adds what `other` has kept of other faces and cells of the same mesh.
    pub(crate) fn add(&mut self, other: Self) {
        for (own, other) in self.blocks.iter_mut().zip(&other.blocks) {
            own.min_cosine = own.min_cosine.min(other.min_cosine);
            own.max_skewness = own.max_skewness.max(other.max_skewness);
            own.max_aspect_ratio = own.max_aspect_ratio.max(other.max_aspect_ratio);
            own.min_volume = own.min_volume.min(other.min_volume);
        }
        let (own, more) = (&mut self.summary, &other.summary);
        own.n_cells += more.n_cells;
        own.n_inner_faces += more.n_inner_faces;
        own.n_severely_non_orthogonal += more.n_severely_non_orthogonal;
        own.n_non_orthogonality_errors += more.n_non_orthogonality_errors;
        own.n_skew += more.n_skew;
        own.n_long += more.n_long;
        own.n_negative_volumes += more.n_negative_volumes;
        own.n_wrongly_oriented += more.n_wrongly_oriented;
        own.total_volume += more.total_volume;
        own.max_volume = own.max_volume.max(more.max_volume);
        own.min_face_area = own.min_face_area.min(more.min_face_area);
        own.max_face_area = own.max_face_area.max(more.max_face_area);
        self.sum_cosines += other.sum_cosines;
        self.n_cosines += other.n_cosines;
        for (own, more) in [
            (&mut self.non_orthogonal, other.non_orthogonal),
            (&mut self.skew, other.skew),
            (&mut self.long, other.long),
            (&mut self.without_volume, other.without_volume),
        ] {
            for poor in more.found {
                own.take(poor);
            }
        }
    }

    /// The values of the whole mesh.
    pub(crate) fn summary(&self) -> Summary {
        let of = |pick: fn(&Extremes) -> f64, worse: fn(f64, f64) -> f64, start: f64| {
            self.blocks.iter().map(pick).fold(start, worse)
        };
        let average = if self.n_cosines > 0 {
            degrees(self.sum_cosines / self.n_cosines as f64)
        } else {
            0.0
        };
        let mut summary = Summary {
            max_non_orthogonality: degrees(of(|b| b.min_cosine, f64::min, 1.0)),
            average_non_orthogonality: average,
            max_skewness: of(|b| b.max_skewness, f64::max, 0.0),
            max_aspect_ratio: of(|b| b.max_aspect_ratio, f64::max, 0.0),
            min_volume: of(|b| b.min_volume, f64::min, f64::INFINITY),
            ..self.summary
        };
        if summary.n_cells == 0 {
            summary.min_volume = 0.0;
            summary.max_volume = 0.0;
            summary.min_face_area = 0.0;
            summary.max_face_area = 0.0;
        }
        summary
    }

    /// The values of each block of `mesh`.
    pub(crate) fn blocks(&self, mesh: &Mesh) -> Vec<BlockQuality> {
        (mesh.blocks.iter().zip(&self.blocks))
            .map(|(block, extremes)| BlockQuality {
                block: block.id,
                n_cells: block.grid.n_cells() as u64,
                max_non_orthogonality: degrees(extremes.min_cosine),
                max_skewness: extremes.max_skewness,
                max_aspect_ratio: extremes.max_aspect_ratio,
                min_volume: extremes.min_volume,
            })
            .collect()
    }

    /// The worst cells for each measure.
    pub(crate) fn worst_cells(&mut self, mesh: &Mesh) -> Vec<WorstCell> {
        let measures = [
            (Measure::Volume, &mut self.without_volume),
            (Measure::NonOrthogonality, &mut self.non_orthogonal),
            (Measure::Skewness, &mut self.skew),
            (Measure::AspectRatio, &mut self.long),
        ];
        let mut cells = Vec::new();
        for (measure, worst) in measures {
            worst.tidy();
            for poor in &worst.found {
                let block = &mesh.blocks[poor.cell.0];
                let [nx, ny, _] = block.grid.n;
                let at = poor.cell.1;
                let place = [at % nx, at / nx % ny, at / (nx * ny)];
                let corners = block.cell_corners(place);
                cells.push(WorstCell {
                    measure,
                    value: poor.value,
                    block: block.id,
                    cell: place.map(|p| p as u32),
                    centre: corners.iter().copied().sum::<DVec3>() / 8.0,
                    corners,
                });
            }
        }
        cells
    }
}

/// The angle in degrees with the cosine `cosine`.
fn degrees(cosine: f64) -> f64 {
    cosine.clamp(-1.0, 1.0).acos().to_degrees()
}
