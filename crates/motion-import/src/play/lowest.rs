//! The lowest point of a part's shape.

use glam::DMat3;
use motion_clips::rotation::quat;
use motion_formats::body::Shape;
use motion_formats::episode::PartState;

/// The height of the lowest point of `shape` as the part `state` carries it.
///
/// With `R` the part's rotation and `y` the height of its centre: a box reaches down by
/// `Σ|R[1][i]|·half_i`, a capsule by `|R[1][axis]|·half_length + radius`, a ball by `radius`.
pub(super) fn of(shape: &Shape, state: &PartState) -> f64 {
    let rotation = DMat3::from_quat(quat(state.rotation));
    let y = f64::from(state.position[1]);
    // `R[1][i]` is the height of the part's own axis `i`.
    let along = |axis: usize| rotation.col(axis).y.abs();
    match shape {
        Shape::Box { half_extents } => {
            y - (0..3)
                .map(|i| along(i) * f64::from(half_extents[i]))
                .sum::<f64>()
        }
        Shape::Capsule {
            axis,
            half_length,
            radius,
        } => y - along(axis.index()) * f64::from(*half_length) - f64::from(*radius),
        Shape::Ball { radius } => y - f64::from(*radius),
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use motion_clips::rotation::{array, array3, exp};
    use motion_formats::body::Axis;

    use super::*;

    fn state(height: f64, turn: DVec3) -> PartState {
        PartState {
            position: array3(DVec3::new(0.3, height, -0.2)),
            rotation: array(exp(turn)),
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
        }
    }

    #[test]
    fn a_ball_reaches_down_by_its_radius_whatever_its_turn() {
        let ball = Shape::Ball { radius: 0.1 };
        assert!((of(&ball, &state(1.0, DVec3::new(0.3, 1.0, -0.4))) - 0.9).abs() < 1e-6);
    }

    #[test]
    fn an_upright_capsule_reaches_down_by_half_length_and_radius() {
        let capsule = Shape::Capsule {
            axis: Axis::Y,
            half_length: 0.3,
            radius: 0.05,
        };
        assert!((of(&capsule, &state(1.0, DVec3::ZERO)) - 0.65).abs() < 1e-6);
    }

    #[test]
    fn a_tilted_capsule_reaches_down_by_the_height_of_its_axis() {
        let capsule = Shape::Capsule {
            axis: Axis::Y,
            half_length: 0.3,
            radius: 0.05,
        };
        let theta = 0.6_f64;
        let want = 1.0 - libm::cos(theta) * 0.3 - 0.05;
        assert!((of(&capsule, &state(1.0, DVec3::X * theta)) - want).abs() < 1e-6);
        // Lying along X and turned about Z by a quarter turn, it stands: reaches 0.3 down.
        let lying = Shape::Capsule {
            axis: Axis::X,
            half_length: 0.3,
            radius: 0.05,
        };
        let stood = state(1.0, DVec3::Z * std::f64::consts::FRAC_PI_2);
        assert!((of(&lying, &stood) - 0.65).abs() < 1e-6);
        assert!((of(&lying, &state(1.0, DVec3::ZERO)) - 0.95).abs() < 1e-6);
    }

    #[test]
    fn a_box_turned_by_a_quarter_turn_swaps_its_sides() {
        let shape = Shape::Box {
            half_extents: [0.1, 0.2, 0.3],
        };
        assert!((of(&shape, &state(1.0, DVec3::ZERO)) - 0.8).abs() < 1e-6);
        let quarter = std::f64::consts::FRAC_PI_2;
        assert!((of(&shape, &state(1.0, DVec3::Z * quarter)) - 0.9).abs() < 1e-6);
        assert!((of(&shape, &state(1.0, DVec3::X * quarter)) - 0.7).abs() < 1e-6);
    }
}
