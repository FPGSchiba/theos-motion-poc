//! Vectors and rotations of the records in `f64`, and points carried by a part.

use glam::{DQuat, DVec3};
use motion_formats::episode::PartState;

/// A vector of a record as `f64`.
pub(crate) fn vec3(v: &[f32; 3]) -> DVec3 {
    DVec3::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]))
}

/// A rotation of a record as `f64`, normalised: the records hold single-precision rotations that
/// are only about 1 long.
pub(crate) fn quat(q: &[f32; 4]) -> DQuat {
    DQuat::from_xyzw(
        f64::from(q[0]),
        f64::from(q[1]),
        f64::from(q[2]),
        f64::from(q[3]),
    )
    .normalize()
}

/// The place in the world of the point that is at `local` in the frame of the part in `state`.
pub(crate) fn carried(state: &PartState, local: DVec3) -> DVec3 {
    carried_by(&state.position, &state.rotation, local)
}

/// [`carried`] for a part given by its `position` and `rotation`.
pub(crate) fn carried_by(position: &[f32; 3], rotation: &[f32; 4], local: DVec3) -> DVec3 {
    vec3(position) + quat(rotation) * local
}

/// Where `world` is in the frame of the part in `state`: the inverse of [`carried`].
pub(crate) fn local_of(state: &PartState, world: DVec3) -> DVec3 {
    quat(&state.rotation).inverse() * (world - vec3(&state.position))
}
