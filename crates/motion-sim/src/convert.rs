//! Conversions between the plain values of the formats and the types of Rapier.

use rapier3d::prelude::Vector;

/// The Rapier vector of three numbers `[x, y, z]`.
#[must_use]
pub fn vector(v: [f32; 3]) -> Vector {
    Vector::new(v[0], v[1], v[2])
}
