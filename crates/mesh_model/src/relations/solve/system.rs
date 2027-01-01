//! One try's equations and the steps toward meeting them.

use super::{
    DIFFERENCE_STEP, Goal, HARDLY_CLOSER, MAX_PULL_STEPS, MAX_RETRIES, MAX_STEP_SHARE, MAX_STEPS,
    MAX_TURNING_STEP_SHARE, MOST_IDLE_STEPS, PULL_KEPT_SHARE, SNAP_SHARE, SOLVE_TARGET,
    SOLVED_TOLERANCE, Trial, Unknown, read_edges,
};
use crate::ids::VertexId;
use crate::model::BlockMeshModel;
use crate::relations::measure::Positions;
use glam::DVec3;
use std::collections::BTreeMap;

/// One try's equations: the goals, the unknowns and which goal reads which.
pub(super) struct System<'s, 'g> {
    pub(super) goals: &'s [Goal<'g>],
    pub(super) unknowns: &'s [Unknown],
    /// Per goal, the indices of the unknowns it reads.
    pub(super) readers: Vec<Vec<usize>>,
    /// Per goal, its first residual row (and the total at the end).
    pub(super) row_starts: Vec<usize>,
    pub(super) weights: &'s [f64],
    pub(super) scale: f64,
}

impl System<'_, '_> {
    /// Moves the unknowns by damped Gauss-Newton steps, each the smallest that meets the
    /// goals as they look from where the trial is, until they are met or nothing helps any
    /// more. Returns the residuals there.
    pub(super) fn approach(&self, trial: &mut Trial) -> Vec<f64> {
        let (unknowns, weights, scale) = (self.unknowns, self.weights, self.scale);
        let n = unknowns.len();
        let n_rows = *self.row_starts.last().expect("starts with 0");
        let cap = if trial.holds_lengths {
            MAX_STEP_SHARE
        } else {
            MAX_TURNING_STEP_SHARE
        };
        let mut residuals = self.residuals(trial);
        let mut cost = squared_norm(&residuals);
        let mut damping = 1e-9;
        let mut n_idle = 0;
        for _ in 0..MAX_STEPS {
            if n == 0 || max_abs(&residuals) <= SOLVE_TARGET || n_idle >= MOST_IDLE_STEPS {
                break;
            }
            let (readers, row_starts) = (&self.readers, &self.row_starts);
            let jacobian = differentiate(trial, self.goals, unknowns, readers, row_starts, scale);
            let normal = weighted_normal(&jacobian, weights, n_rows);
            let start: Vec<f64> = unknowns.iter().map(|u| trial.value(*u)).collect();
            let mut has_improved = false;
            for _ in 0..MAX_RETRIES {
                let mut damped = normal.clone();
                for i in 0..n_rows {
                    damped[i * n_rows + i] += damping;
                }
                let Some(multipliers) = cholesky_solve(&damped, n_rows, &residuals) else {
                    damping *= 10.0;
                    continue;
                };
                let along = |j: usize| {
                    let rows = (0..n_rows).map(|i| jacobian[i * n + j] * multipliers[i]);
                    -rows.sum::<f64>() / weights[j]
                };
                let mut step: Vec<f64> = (0..n).map(along).collect();
                let longest = max_abs(&step);
                if longest > cap {
                    step.iter_mut().for_each(|s| *s *= cap / longest);
                }
                for (j, unknown) in unknowns.iter().enumerate() {
                    trial.set(*unknown, start[j] + step[j] * scale);
                }
                let tried = self.residuals(trial);
                let tried_cost = squared_norm(&tried);
                if tried_cost < cost {
                    let is_idle = longest <= cap && tried_cost > cost * (1.0 - HARDLY_CLOSER);
                    n_idle = if is_idle { n_idle + 1 } else { 0 };
                    residuals = tried;
                    cost = tried_cost;
                    damping = (damping / 10.0).max(1e-15);
                    has_improved = true;
                    break;
                }
                damping *= 10.0;
            }
            if !has_improved {
                for (j, unknown) in unknowns.iter().enumerate() {
                    trial.set(*unknown, start[j]);
                }
                break;
            }
        }
        residuals
    }

    /// Moves a solved trial to the solution nearest to `anchor`, and what need not move at
    /// all back onto it. Returns the residuals there.
    ///
    /// For an edge that had to turn (it lay across its axis) the nearest is the edge squashed
    /// to a point. Then the pull-back goes again from the turned solution with the lengths of
    /// the edges the goals read held as solved: what is left to undo is the sliding and the
    /// nudge.
    pub(super) fn settle_near(
        &self,
        trial: &mut Trial,
        anchor: &[f64],
        residuals: Vec<f64>,
    ) -> Vec<f64> {
        let model = trial.model;
        let solved = (trial.points.clone(), trial.handles.clone());
        let mut residuals = self.pull_back(trial, anchor, residuals);
        let length = |points: &BTreeMap<VertexId, DVec3>, (a, b): (VertexId, VertexId)| {
            let at = |id| points.get(&id).copied().or_else(|| model.point(id));
            at(a).zip(at(b)).map_or(0.0, |(p, q)| p.distance(q))
        };
        let nowhere = BTreeMap::new();
        let pairs = read_edges(model, self.goals);
        let squashes = pairs.iter().any(|pair| {
            let before = length(&nowhere, *pair).min(length(&solved.0, *pair));
            length(&trial.points, *pair) < PULL_KEPT_SHARE * before
        });
        if squashes {
            (trial.points, trial.handles) = solved;
            let mut holding: Vec<Goal> = self.goals.to_vec();
            holding.extend(pairs.iter().map(|(start, end)| Goal::KeepsLength {
                start: *start,
                end: *end,
                length: length(&trial.points, (*start, *end)),
            }));
            let held = System::new(model, &holding, self.unknowns, self.weights, self.scale);
            let rows = held.residuals(trial);
            held.pull_back(trial, anchor, rows);
            residuals = self.residuals(trial);
        }
        self.snap(trial, anchor, residuals)
    }
}

impl<'s, 'g> System<'s, 'g> {
    /// The system of `goals` over `unknowns` on `model`.
    pub(super) fn new(
        model: &BlockMeshModel,
        goals: &'s [Goal<'g>],
        unknowns: &'s [Unknown],
        weights: &'s [f64],
        scale: f64,
    ) -> Self {
        let mut row_starts = Vec::with_capacity(goals.len() + 1);
        row_starts.push(0);
        for goal in goals {
            row_starts.push(row_starts.last().expect("starts with 0") + goal.rows(model));
        }
        let readers = goals
            .iter()
            .map(|goal| {
                (0..unknowns.len())
                    .filter(|j| goal.reads(model, &unknowns[*j]))
                    .collect()
            })
            .collect();
        Self {
            goals,
            unknowns,
            readers,
            row_starts,
            weights,
            scale,
        }
    }

    /// Every residual at `trial`.
    fn residuals(&self, trial: &Trial) -> Vec<f64> {
        let mut rows = Vec::with_capacity(*self.row_starts.last().expect("starts with 0"));
        for goal in self.goals {
            goal.push_residuals(trial, self.scale, &mut rows);
        }
        rows
    }

    /// The weighted squared distance of `trial` from `anchor`, in shares of the model.
    fn distance(&self, trial: &Trial, anchor: &[f64]) -> f64 {
        self.unknowns
            .iter()
            .zip(anchor)
            .zip(self.weights)
            .map(|((u, a), w)| w * ((trial.value(*u) - a) / self.scale).powi(2))
            .sum()
    }

    /// From a solution, steps to the solution nearest `anchor` (see the module
    /// documentation): each goes for the anchor and corrects what the goals need on the way.
    /// A step is kept only if the goals still hold and it comes closer; a shorter go for the
    /// anchor is tried before giving up. Returns the residuals at the end.
    fn pull_back(&self, trial: &mut Trial, anchor: &[f64], mut residuals: Vec<f64>) -> Vec<f64> {
        let (n, n_rows) = (self.unknowns.len(), residuals.len());
        let mut distance = self.distance(trial, anchor);
        for _ in 0..MAX_PULL_STEPS {
            if distance <= (SNAP_SHARE * SNAP_SHARE) * 1e-4 {
                break;
            }
            let jacobian = differentiate(
                trial,
                self.goals,
                self.unknowns,
                &self.readers,
                &self.row_starts,
                self.scale,
            );
            let mut normal = weighted_normal(&jacobian, self.weights, n_rows);
            // A whisker of damping: redundant goals make J W⁻¹ Jᵀ singular.
            let trace: f64 = (0..n_rows).map(|i| normal[i * n_rows + i]).sum();
            for i in 0..n_rows {
                normal[i * n_rows + i] += 1e-12 * (trace / n_rows.max(1) as f64) + 1e-30;
            }
            let start: Vec<f64> = self.unknowns.iter().map(|u| trial.value(*u)).collect();
            let towards: Vec<f64> = (0..n)
                .map(|j| (anchor[j] - start[j]) / self.scale)
                .collect();
            let mut has_improved = false;
            let mut share = 1.0;
            for _ in 0..12 {
                // r + J (share·d), then dx = share·d − W⁻¹ Jᵀ A⁻¹ (r + J share·d).
                let wanted: Vec<f64> = (0..n_rows)
                    .map(|i| {
                        residuals[i]
                            + (0..n)
                                .map(|j| jacobian[i * n + j] * share * towards[j])
                                .sum::<f64>()
                    })
                    .collect();
                let Some(multipliers) = cholesky_solve(&normal, n_rows, &wanted) else {
                    break;
                };
                for (j, unknown) in self.unknowns.iter().enumerate() {
                    let correction: f64 = (0..n_rows)
                        .map(|i| jacobian[i * n + j] * multipliers[i])
                        .sum::<f64>()
                        / self.weights[j];
                    trial.set(
                        *unknown,
                        start[j] + (share * towards[j] - correction) * self.scale,
                    );
                }
                let tried = self.residuals(trial);
                let tried_distance = self.distance(trial, anchor);
                let allowed = (SOLVED_TOLERANCE * 0.1).max(max_abs(&residuals));
                if max_abs(&tried) <= allowed && tried_distance < distance {
                    residuals = tried;
                    distance = tried_distance;
                    has_improved = true;
                    break;
                }
                share *= 0.5;
            }
            if !has_improved {
                for (j, unknown) in self.unknowns.iter().enumerate() {
                    trial.set(*unknown, start[j]);
                }
                break;
            }
        }
        residuals
    }

    /// Puts every coordinate that ended within `SNAP_SHARE` of its anchor back on it
    /// exactly, if the goals still hold so; else leaves them all as they were. Returns the
    /// residuals at the end.
    fn snap(&self, trial: &mut Trial, anchor: &[f64], residuals: Vec<f64>) -> Vec<f64> {
        let solved: Vec<f64> = self.unknowns.iter().map(|u| trial.value(*u)).collect();
        let mut has_snapped = false;
        for (j, unknown) in self.unknowns.iter().enumerate() {
            if solved[j] != anchor[j] && (solved[j] - anchor[j]).abs() <= SNAP_SHARE * self.scale {
                trial.set(*unknown, anchor[j]);
                has_snapped = true;
            }
        }
        if !has_snapped {
            return residuals;
        }
        let snapped = self.residuals(trial);
        if max_abs(&snapped) <= SOLVED_TOLERANCE {
            return snapped;
        }
        for (j, unknown) in self.unknowns.iter().enumerate() {
            trial.set(*unknown, solved[j]);
        }
        residuals
    }
}

/// `J W⁻¹ Jᵀ` (rows × rows, row-major) for the row-major `jacobian` (rows × unknowns).
pub(super) fn weighted_normal(jacobian: &[f64], weights: &[f64], n_rows: usize) -> Vec<f64> {
    let n = weights.len();
    let mut normal = vec![0.0; n_rows * n_rows];
    for i in 0..n_rows {
        for k in 0..=i {
            let sum: f64 = (0..n)
                .map(|j| jacobian[i * n + j] * jacobian[k * n + j] / weights[j])
                .sum();
            normal[i * n_rows + k] = sum;
            normal[k * n_rows + i] = sum;
        }
    }
    normal
}

/// The Jacobian (row-major, rows × unknowns) by central differences, per unit share of the
/// model's size: each goal only over the unknowns it reads.
pub(super) fn differentiate(
    trial: &mut Trial,
    goals: &[Goal],
    unknowns: &[Unknown],
    readers: &[Vec<usize>],
    row_starts: &[usize],
    scale: f64,
) -> Vec<f64> {
    let n = unknowns.len();
    let n_rows = *row_starts.last().expect("starts with 0");
    let mut jacobian = vec![0.0; n_rows * n];
    let step = DIFFERENCE_STEP * scale;
    let mut ahead = Vec::new();
    let mut behind = Vec::new();
    for (g, goal) in goals.iter().enumerate() {
        for &j in &readers[g] {
            let unknown = unknowns[j];
            let value = trial.value(unknown);
            trial.set(unknown, value + step);
            ahead.clear();
            goal.push_residuals(trial, scale, &mut ahead);
            trial.set(unknown, value - step);
            behind.clear();
            goal.push_residuals(trial, scale, &mut behind);
            trial.set(unknown, value);
            for (r, (a, b)) in ahead.iter().zip(&behind).enumerate() {
                jacobian[(row_starts[g] + r) * n + j] = (a - b) / (2.0 * DIFFERENCE_STEP);
            }
        }
    }
    jacobian
}

/// Solves `a x = b` for a symmetric positive definite `a` (row-major `n × n`) by Cholesky;
/// `None` if `a` is not (numerically) positive definite, which the caller answers with
/// more damping.
pub(super) fn cholesky_solve(a: &[f64], n: usize, b: &[f64]) -> Option<Vec<f64>> {
    let mut lower = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a[i * n + j];
            for k in 0..j {
                sum -= lower[i * n + k] * lower[j * n + k];
            }
            if i == j {
                if !(sum > 0.0 && sum.is_finite()) {
                    return None;
                }
                lower[i * n + i] = sum.sqrt();
            } else {
                lower[i * n + j] = sum / lower[j * n + j];
            }
        }
    }
    let mut y = vec![0.0; n];
    for i in 0..n {
        let sum: f64 = (0..i).map(|k| lower[i * n + k] * y[k]).sum();
        y[i] = (b[i] - sum) / lower[i * n + i];
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let sum: f64 = (i + 1..n).map(|k| lower[k * n + i] * x[k]).sum();
        x[i] = (y[i] - sum) / lower[i * n + i];
    }
    Some(x)
}

/// The largest absolute entry (0 for none).
pub(super) fn max_abs(values: &[f64]) -> f64 {
    values.iter().fold(0.0, |worst, v| worst.max(v.abs()))
}

/// The sum of squares.
pub(super) fn squared_norm(values: &[f64]) -> f64 {
    values.iter().map(|v| v * v).sum()
}
