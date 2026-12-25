//! The state of every part of a body for a pose: where it is and how it moves.

use glam::{DQuat, DVec3};
use motion_formats::body::{Body, Joint};
use motion_formats::episode::PartState;
use motion_formats::kinematics::{KinematicsError, PartPose, part_poses};

use crate::error::ClipError;
use crate::pose::Pose;
use crate::rotation::{array3, quat, vec3};

/// How a part moves in the world: the velocity of its centre and its angular velocity.
#[derive(Debug, Clone, Copy)]
struct Motion {
    velocity: DVec3,
    angular_velocity: DVec3,
}

/// The place, rotation, velocity and angular velocity of every part, in the order of
/// `body.parts`. The joints of the body may be listed in any order.
///
/// A part turns with its parent and with its joint, and its centre follows the joint's anchor:
/// `v_c = v_p + ω_p × (a - x_p) + ω_c × (x_c - a)`. NaN in the pose reaches the parts below it.
///
/// # Errors
/// [`ClipError::Kinematics`] when the pose has not one joint per joint of the body, or the body
/// is not one tree below the pelvis.
pub fn part_states(body: &Body, pose: &Pose) -> Result<Vec<PartState>, ClipError> {
    let rotations: Vec<[f32; 4]> = pose.joints.iter().map(|joint| joint.rotation).collect();
    let places = part_poses(body, pose.root.position, pose.root.rotation, &rotations)?;
    let pelvis = body.pelvis().ok_or(KinematicsError::NotATree)?;
    let mut motions: Vec<Option<Motion>> = vec![None; body.parts.len()];
    motions[pelvis] = Some(Motion {
        velocity: vec3(pose.root.velocity),
        angular_velocity: vec3(pose.root.angular_velocity),
    });
    let mut open = vec![pelvis];
    while let Some(index) = open.pop() {
        let Some(parent) = motions[index] else {
            continue;
        };
        for (joint, state) in body.joints.iter().zip(&pose.joints) {
            if joint.parent != body.parts[index].name {
                continue;
            }
            let child = body
                .part_index(&joint.child)
                .ok_or(KinematicsError::NotATree)?;
            let turn = vec3(state.angular_velocity);
            motions[child] = Some(follow(
                body,
                joint,
                (&places[index], index, parent),
                (&places[child], turn),
            ));
            open.push(child);
        }
    }
    places
        .iter()
        .zip(motions)
        .map(|(place, motion)| {
            let motion = motion.ok_or(KinematicsError::NotATree)?;
            Ok(PartState {
                position: place.position,
                rotation: place.rotation,
                velocity: array3(motion.velocity),
                angular_velocity: array3(motion.angular_velocity),
            })
        })
        .collect()
}

/// The motion of the child below `joint`, whose own turn is `turn` in the joint frame on the
/// parent's side.
fn follow(
    body: &Body,
    joint: &Joint,
    (parent_place, parent_index, parent): (&PartPose, usize, Motion),
    (child_place, turn): (&PartPose, DVec3),
) -> Motion {
    let parent_rotation = quat(parent_place.rotation);
    let frame = joint.frame.map_or(DQuat::IDENTITY, quat);
    let angular_velocity = parent.angular_velocity + parent_rotation * (frame * turn);
    let parent_centre = vec3(parent_place.position);
    let anchor = parent_centre
        + parent_rotation * (vec3(joint.anchor) - vec3(body.parts[parent_index].position));
    let velocity = parent.velocity
        + parent.angular_velocity.cross(anchor - parent_centre)
        + angular_velocity.cross(vec3(child_place.position) - anchor);
    Motion {
        velocity,
        angular_velocity,
    }
}
