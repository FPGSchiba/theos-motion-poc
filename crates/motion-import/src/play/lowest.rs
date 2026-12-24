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
