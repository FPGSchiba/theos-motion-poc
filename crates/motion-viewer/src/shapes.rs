//! The shapes of the parts as rerun draws them (§6.2).

use motion_formats::body::Shape;
use rerun::{AsComponents, Color, FillMode, Quaternion, SerializedComponentBatch};

use crate::picture::{CapsulePlacement, capsule_placement};

/// The components that draw `shape` in one colour, below the pose of its part.
pub(crate) fn solid(shape: &Shape, color: Color) -> Vec<SerializedComponentBatch> {
    match *shape {
        Shape::Box { half_extents } => rerun::Boxes3D::from_half_sizes([half_extents])
            .with_colors([color])
            .with_fill_mode(FillMode::Solid)
            .as_serialized_batches(),
        Shape::Ball { radius } => rerun::Ellipsoids3D::from_radii([radius])
            .with_colors([color])
            .with_fill_mode(FillMode::Solid)
            .as_serialized_batches(),
        Shape::Capsule {
            axis,
            half_length,
            radius,
        } => {
            let CapsulePlacement {
                length,
                radius,
                offset,
                rotation,
            } = capsule_placement(axis, half_length, radius);
            rerun::Capsules3D::from_lengths_and_radii([length], [radius])
                .with_translations([offset])
                .with_quaternions([Quaternion::from_xyzw(rotation)])
                .with_colors([color])
                .with_fill_mode(FillMode::Solid)
                .as_serialized_batches()
        }
    }
}
