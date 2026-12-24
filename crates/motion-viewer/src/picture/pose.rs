//! Poses and the placement of a capsule below the pose of its part (§6.2).

use std::f32::consts::FRAC_1_SQRT_2;

use motion_formats::body::Axis;

/// Where a thing is: a position in m and a unit rotation as `[x, y, z, w]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// The position in m.
    pub position: [f32; 3],
    /// The rotation as a unit quaternion `[x, y, z, w]`.
    pub rotation: [f32; 4],
}

impl Pose {
    /// A pose that can be drawn: every number finite and the rotation of length above 0, scaled to
    /// length 1. None for anything else.
    #[must_use]
    pub fn drawable(position: [f32; 3], rotation: [f32; 4]) -> Option<Pose> {
        if !position.iter().chain(&rotation).all(|v| v.is_finite()) {
            return None;
        }
        // In f64, so that the square of 1e30 does not overflow.
        let length = rotation
            .iter()
            .map(|&v| f64::from(v).powi(2))
            .sum::<f64>()
            .sqrt();
        if !(length.is_finite() && length > 0.0) {
            return None;
        }
        let unit = rotation.map(|v| narrow(f64::from(v) / length));
        Some(Pose {
            position,
            rotation: unit,
        })
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a component of a unit quaternion is within ±1"
)]
fn narrow(v: f64) -> f32 {
    v as f32
}

/// How the shape of a capsule is placed below the pose of its part.
///
/// A viewer's capsule runs along +Z from its own origin; ours is centred and lies along an axis.
/// A point `p` of the viewer's capsule is at `rotation · p + offset` below the part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapsulePlacement {
    /// The length of the cylinder between the two spheres' centres, in m.
    pub length: f32,
    /// The radius in m.
    pub radius: f32,
    /// The offset in m, applied after the rotation.
    pub offset: [f32; 3],
    /// The rotation as `[x, y, z, w]` that turns +Z onto the axis.
    pub rotation: [f32; 4],
}

/// The placement of a capsule of the given half length and radius that lies along `axis`.
#[must_use]
pub fn capsule_placement(axis: Axis, half_length: f32, radius: f32) -> CapsulePlacement {
    let mut offset = [0.0; 3];
    offset[axis.index()] = -half_length;
    let rotation = match axis {
        Axis::X => [0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2],
        Axis::Y => [-FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2],
        Axis::Z => [0.0, 0.0, 0.0, 1.0],
    };
    CapsulePlacement {
        length: 2.0 * half_length,
        radius,
        offset,
        rotation,
    }
}

#[cfg(test)]
mod tests;
