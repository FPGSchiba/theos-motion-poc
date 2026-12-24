//! Forward kinematics: where every part of a body is when its root and its joint rotations are
//! known. It is geometry only, without physics, limits or time.
//!
//! The rest pose of a body has no rotations (`docs/contracts/body.md`), so a part is placed by
//! carrying the anchor of its joint with the parent, and the part's centre with the part.

use crate::body::Body;
use crate::quaternion::{multiply, normalise, rotate};

/// Where a part is in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartPose {
    /// The centre of the part, in m.
    pub position: [f32; 3],
    /// The rotation, `[x, y, z, w]`.
    pub rotation: [f32; 4],
}

/// Why the parts of a body cannot be placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum KinematicsError {
    /// There is not one rotation per joint.
    #[error("got {got} joint rotations for a body with {expected} joints")]
    RotationCount {
        /// The joints of the body.
        expected: usize,
        /// The rotations given.
        got: usize,
    },
    /// The parts and joints are not one tree below the pelvis. [`crate::body::validate`] refuses
    /// such a body.
    #[error("the parts of the body are not one tree below the pelvis")]
    NotATree,
}

/// The pose of every part, in the order of [`Body::parts`].
///
/// - `root_position` and `root_rotation` are the centre and the rotation of the pelvis in the
///   world.
/// - `joint_rotations` has one rotation per joint, in the order of [`Body::joints`]: inverse(parent
///   rotation) · child rotation, the `r` of [`crate::angles`]. The joints may be listed in any
///   order, also a child before its parent.
///
/// Rotations are scaled to length 1 first. They are used as given: a rotation that a joint cannot
/// reach is not replaced (see [`crate::angles::reachable_rotation`]).
///
/// A failed simulation stays visible: NaN or infinity in a rotation makes that part and all parts
/// below it NaN, and the others stay as they are.
///
/// # Errors
/// [`KinematicsError`] for a wrong number of rotations or a body that is not one tree.
pub fn part_poses(
    body: &Body,
    root_position: [f32; 3],
    root_rotation: [f32; 4],
    joint_rotations: &[[f32; 4]],
) -> Result<Vec<PartPose>, KinematicsError> {
    if joint_rotations.len() != body.joints.len() {
        return Err(KinematicsError::RotationCount {
            expected: body.joints.len(),
            got: joint_rotations.len(),
        });
    }
    let pelvis = body.pelvis().ok_or(KinematicsError::NotATree)?;
    let mut poses: Vec<Option<PartPose>> = vec![None; body.parts.len()];
    poses[pelvis] = Some(PartPose {
        position: root_position,
        rotation: normalise(root_rotation),
    });
    let mut open = vec![pelvis];
    while let Some(index) = open.pop() {
        let part = &body.parts[index];
        let Some(parent) = poses[index] else {
            continue;
        };
        for (joint, &rotation) in body.joints.iter().zip(joint_rotations) {
            if joint.parent != part.name {
                continue;
            }
            let child = body
                .part_index(&joint.child)
                .filter(|&child| poses[child].is_none())
                .ok_or(KinematicsError::NotATree)?;
            let rotation = normalise(multiply(parent.rotation, normalise(rotation)));
            let to_anchor = rotate(parent.rotation, subtract(joint.anchor, part.position));
            let to_centre = rotate(rotation, subtract(body.parts[child].position, joint.anchor));
            poses[child] = Some(PartPose {
                position: add(add(parent.position, to_anchor), to_centre),
                rotation,
            });
            open.push(child);
        }
    }
    poses
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or(KinematicsError::NotATree)
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn subtract(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[cfg(test)]
mod tests;
