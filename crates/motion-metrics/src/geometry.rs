//! Vectors and rotations of the records in `f64`, and points carried by a part.

use glam::{DQuat, DVec3};
use motion_formats::body::{Body, Joint};
use motion_formats::episode::PartState;

use crate::number::as_f32;

/// How far the length of a rotation may be from 1.
const ROTATION_TOLERANCE: f64 = 1e-2;

/// A vector of a record as `f64`.
pub(crate) fn vec3(v: &[f32; 3]) -> DVec3 {
    DVec3::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]))
}

/// A vector as the files hold it.
pub(crate) fn single(v: DVec3) -> [f32; 3] {
    v.to_array().map(as_f32)
}

/// Whether the numbers are a rotation: a length of 1 within 1e-2, which NaN and infinite numbers
/// never have.
pub(crate) fn is_rotation(rotation: &[f32; 4]) -> bool {
    let squares: f64 = rotation.iter().map(|&v| f64::from(v).powi(2)).sum();
    (squares.sqrt() - 1.0).abs() <= ROTATION_TOLERANCE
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

/// A joint's position (spec §5.6): its anchor, which the child part carries.
#[derive(Debug, Clone)]
pub(crate) struct Anchor {
    /// The place of the child part in the body.
    pub child: usize,
    /// The anchor in the frame of the child: `anchor − position` of the body file.
    pub local: DVec3,
}

impl Anchor {
    /// The anchor of `joint`; none when `body` does not have its child.
    pub fn of(body: &Body, joint: &Joint) -> Option<Self> {
        let child = body.part_index(&joint.child)?;
        let local = vec3(&joint.anchor) - vec3(&body.parts[child].position);
        Some(Self { child, local })
    }
}
