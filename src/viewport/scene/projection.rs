//! Where blockMesh will put what the dictionary projects onto geometry, worked out from the
//! surfaces read from the case, so the scene can show projected points, edges and faces
//! where they will be instead of where they are written.
//!
//! The projections themselves are blockMesh's own, in the `geometry` crate
//! ([`geometry::project_point`], [`geometry::project_edge`], [`geometry::project_face`]).
//! Here they are given the surfaces by name and their results are remembered: the scene is
//! built again after every edit and on every frame of a drag, and projecting onto a large
//! triangulated surface is too slow to repeat for everything that did not change.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};

use glam::DVec3;

use geometry::{Surface, project_edge, project_face, project_point};

use crate::project::geometry::CaseGeometry;
use text_src::{Message, StatusId, status};

/// Above this many remembered projections the memory starts afresh.
const MAX_REMEMBERED: usize = 4096;
/// Points along a projected edge as it is drawn.
pub const EDGE_PREVIEW_POINTS: usize = 25;

/// Results of edge and face projections by what they were made from, kept between builds of
/// the scene (also across the undo worker's thread).
#[derive(Debug, Default)]
pub struct ProjectionCache {
    remembered: Mutex<HashMap<u64, Arc<Vec<DVec3>>>>,
}

impl ProjectionCache {
    /// The result under `key`, made by `make` if it is not remembered.
    fn get_or_make(&self, key: u64, make: impl FnOnce() -> Vec<DVec3>) -> Arc<Vec<DVec3>> {
        if let Some(found) = self
            .remembered
            .lock()
            .ok()
            .and_then(|m| m.get(&key).cloned())
        {
            return found;
        }
        let made = Arc::new(make());
        if let Ok(mut remembered) = self.remembered.lock() {
            if remembered.len() >= MAX_REMEMBERED {
                remembered.clear();
            }
            remembered.insert(key, Arc::clone(&made));
        }
        made
    }

    /// How many results are remembered.
    pub fn len(&self) -> usize {
        self.remembered.lock().map_or(0, |m| m.len())
    }

    /// True if nothing is remembered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Feeds positions into a hash by their exact bits.
fn hash_points(hasher: &mut DefaultHasher, points: &[DVec3]) {
    for point in points {
        for value in point.to_array() {
            value.to_bits().hash(hasher);
        }
    }
}

/// The projections onto the surfaces of one case.
#[derive(Clone, Copy, Debug)]
pub struct ProjectionPreview<'a> {
    geometry: &'a CaseGeometry,
    cache: &'a ProjectionCache,
}

impl<'a> ProjectionPreview<'a> {
    /// Projections onto the surfaces of `geometry`, remembered in `cache`.
    pub fn new(geometry: &'a CaseGeometry, cache: &'a ProjectionCache) -> Self {
        Self { geometry, cache }
    }

    /// The surfaces called `names`; `None` if there is no name or one of them has no
    /// surface (its type is not shown, or its file could not be read).
    fn surfaces(&self, names: &[String]) -> Option<Vec<&'a Surface>> {
        if names.is_empty() {
            return None;
        }
        names
            .iter()
            .map(|name| self.geometry.surface(name).map(Arc::as_ref))
            .collect()
    }

    /// True if everything in `names` has a surface, so projections onto them are shown.
    pub fn has_surfaces(&self, names: &[String]) -> bool {
        self.surfaces(names).is_some()
    }

    /// Why there is no preview for a projection onto `names`: the first of them without a
    /// surface, with the reason. `None` if all have one.
    pub fn missing(&self, names: &[String]) -> Option<Message<StatusId>> {
        use crate::project::geometry::GeometryState;
        names.iter().find_map(|name| {
            let item = self.geometry.items().iter().find(|item| item.name == *name);
            match item.map(|item| &item.state) {
                Some(GeometryState::Ready { .. }) => None,
                Some(GeometryState::NotShown) => Some(
                    Message::new(status::window::project_edges::TYPE_NOT_SHOWN)
                        .with("name", name)
                        .with("geometry_type", item.map_or("", |i| i.type_word.as_str())),
                ),
                Some(GeometryState::Failed(problem)) => Some(
                    Message::new(status::window::project_edges::GEOMETRY_PROBLEM)
                        .with("name", name)
                        .with_text("problem", problem.clone()),
                ),
                None => {
                    Some(Message::new(status::window::project_edges::NOT_READ).with("name", name))
                }
            }
        })
    }

    /// A stamp of the surfaces: their addresses, which stay while the geometry stays.
    fn stamp(surfaces: &[&Surface], hasher: &mut DefaultHasher) {
        for surface in surfaces {
            (std::ptr::from_ref::<Surface>(surface) as usize).hash(hasher);
        }
    }

    /// Where blockMesh puts a point written at `written` and projected onto `names`.
    pub fn point(&self, written: DVec3, names: &[String]) -> Option<DVec3> {
        Some(project_point(&self.surfaces(names)?, written))
    }

    /// Where blockMesh puts the points of an edge from `start` to `end` projected onto
    /// `names`, at the shares `lambdas` of its length. `metres_per_unit` is the
    /// dictionary's scale.
    pub fn edge(
        &self,
        start: DVec3,
        end: DVec3,
        names: &[String],
        lambdas: &[f64],
        metres_per_unit: f64,
    ) -> Option<Arc<Vec<DVec3>>> {
        let surfaces = self.surfaces(names)?;
        let mut hasher = DefaultHasher::new();
        "edge".hash(&mut hasher);
        Self::stamp(&surfaces, &mut hasher);
        hash_points(&mut hasher, &[start, end]);
        for lambda in lambdas {
            lambda.to_bits().hash(&mut hasher);
        }
        metres_per_unit.to_bits().hash(&mut hasher);
        Some(self.cache.get_or_make(hasher.finish(), || {
            project_edge(&surfaces, start, end, lambdas, metres_per_unit)
        }))
    }

    /// An edge as it is drawn: [`EDGE_PREVIEW_POINTS`] points evenly along it.
    pub fn drawn_edge(
        &self,
        start: DVec3,
        end: DVec3,
        names: &[String],
        metres_per_unit: f64,
    ) -> Option<Arc<Vec<DVec3>>> {
        let last = (EDGE_PREVIEW_POINTS - 1) as f64;
        let lambdas: Vec<f64> = (0..EDGE_PREVIEW_POINTS).map(|k| k as f64 / last).collect();
        self.edge(start, end, names, &lambdas, metres_per_unit)
    }

    /// Where blockMesh puts the grid `points` of a face (`n.0` by `n.1`, point `(i, j)` at
    /// `i + j * n.0`) projected onto the surface called `name`.
    pub fn face(
        &self,
        name: &str,
        points: &[DVec3],
        n: (usize, usize),
        metres_per_unit: f64,
    ) -> Option<Arc<Vec<DVec3>>> {
        let surface = self.geometry.surface(name).map(Arc::as_ref)?;
        let mut hasher = DefaultHasher::new();
        "face".hash(&mut hasher);
        Self::stamp(&[surface], &mut hasher);
        n.hash(&mut hasher);
        hash_points(&mut hasher, points);
        metres_per_unit.to_bits().hash(&mut hasher);
        Some(self.cache.get_or_make(hasher.finish(), || {
            let mut projected = points.to_vec();
            project_face(surface, &mut projected, n, metres_per_unit);
            projected
        }))
    }
}

#[cfg(test)]
mod tests {
    use geometry::{GeometryEntry, GeometryShape};

    use super::*;

    fn ball_and_plate() -> CaseGeometry {
        let entries = [
            GeometryEntry {
                name: "ball".to_string(),
                shape: GeometryShape::Sphere {
                    centre: DVec3::ZERO,
                    radius: 1.0,
                },
            },
            GeometryEntry {
                name: "plate".to_string(),
                shape: GeometryShape::External {
                    type_name: "plate".to_string(),
                    entries: Vec::new(),
                    authored_scale: 1.0,
                    sub_dicts: Vec::new(),
                },
            },
        ];
        CaseGeometry::load(std::path::Path::new("/nowhere"), &entries).0
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn projections_need_every_surface_they_name() {
        let geometry = ball_and_plate();
        let cache = ProjectionCache::default();
        let preview = ProjectionPreview::new(&geometry, &cache);
        assert_eq!(
            preview.point(DVec3::new(3.0, 0.0, 0.0), &names(&["ball"])),
            Some(DVec3::X)
        );
        assert_eq!(preview.point(DVec3::X, &names(&["ball", "plate"])), None);
        assert_eq!(preview.point(DVec3::X, &names(&["nothing"])), None);
        assert_eq!(preview.point(DVec3::X, &[]), None);
        assert!(preview.has_surfaces(&names(&["ball"])));
        assert_eq!(preview.missing(&names(&["ball"])), None);
        assert_eq!(
            preview
                .missing(&names(&["ball", "plate"]))
                .unwrap()
                .to_string(),
            "`plate` is of type plate, which is not shown"
        );
        assert_eq!(
            preview.missing(&names(&["nothing"])).unwrap().to_string(),
            "`nothing` is not read (yet)"
        );
    }

    #[test]
    fn an_edge_projected_twice_is_worked_out_once() {
        let geometry = ball_and_plate();
        let cache = ProjectionCache::default();
        let preview = ProjectionPreview::new(&geometry, &cache);
        let first = preview
            .drawn_edge(DVec3::X, DVec3::Y, &names(&["ball"]), 1.0)
            .unwrap();
        assert_eq!(first.len(), EDGE_PREVIEW_POINTS);
        assert!(first.iter().all(|p| (p.length() - 1.0).abs() < 1e-3));
        assert_eq!(cache.len(), 1);
        let again = preview
            .drawn_edge(DVec3::X, DVec3::Y, &names(&["ball"]), 1.0)
            .unwrap();
        assert!(
            Arc::ptr_eq(&first, &again),
            "the remembered result is handed out"
        );
        preview.drawn_edge(DVec3::X, DVec3::Z, &names(&["ball"]), 1.0);
        assert_eq!(cache.len(), 2, "another edge is another result");
    }

    #[test]
    fn the_memory_starts_afresh_when_it_is_full() {
        let cache = ProjectionCache::default();
        for key in 0..MAX_REMEMBERED as u64 + 5 {
            cache.get_or_make(key, Vec::new);
        }
        assert_eq!(cache.len(), 5);
        assert!(!cache.is_empty());
    }
}
