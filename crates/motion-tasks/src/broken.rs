//! When a state is no simulation to train on, for every task.

use motion_formats::episode::{PartState, Step};
use motion_metrics::is_broken;

/// A part further than this from the origin, in m, breaks the episode.
pub const MAX_DISTANCE: f64 = 100.0;

/// Whether a part is further than [`MAX_DISTANCE`] from the origin.
fn is_far(part: &PartState) -> bool {
    let squared: f64 = part
        .position
        .iter()
        .map(|x| f64::from(*x) * f64::from(*x))
        .sum();
    squared > MAX_DISTANCE * MAX_DISTANCE
}

/// Whether `step` is broken: a number the metrics cannot read (`motion_metrics::is_broken`), or a
/// part beyond [`MAX_DISTANCE`].
#[must_use]
pub fn is_out_of_bounds(step: &Step) -> bool {
    is_broken(step) || step.parts.iter().any(is_far)
}

#[cfg(test)]
mod tests {
    use motion_sim::world::empty_step;

    use super::*;

    fn step_with(position: [f32; 3]) -> Step {
        let mut step = empty_step();
        step.parts = vec![PartState {
            position,
            rotation: [0.0, 0.0, 0.0, 1.0],
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
        }];
        step
    }

    // AC: MP-10.1
    #[test]
    fn a_part_beyond_100_m_is_out_of_bounds() {
        assert!(!is_out_of_bounds(&step_with([70.0, 1.0, 70.0])));
        assert!(is_out_of_bounds(&step_with([80.0, 1.0, 61.0])));
    }

    // AC: MP-10.1
    #[test]
    fn a_number_that_is_not_finite_is_out_of_bounds() {
        assert!(is_out_of_bounds(&step_with([f32::NAN, 1.0, 0.0])));
    }
}
