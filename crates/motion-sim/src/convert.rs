//! Conversions between the plain values of the formats and the types of Rapier.

use rapier3d::prelude::{Rotation, Vector};

/// The Rapier vector of three numbers `[x, y, z]`.
#[must_use]
pub fn vector(v: [f32; 3]) -> Vector {
    Vector::new(v[0], v[1], v[2])
}

/// The Rapier rotation of a quaternion `[x, y, z, w]` of length 1.
#[must_use]
pub fn rotation(q: [f32; 4]) -> Rotation {
    Rotation::from_array(q)
}
