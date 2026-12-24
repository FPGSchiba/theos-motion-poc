//! The pose a sampler gives: the root and every joint, with velocities.

use glam::{DQuat, DVec3};
use motion_formats::angles::joint_angles;
use motion_formats::body::Body;
use motion_formats::episode::Target;

use crate::rotation::{array, array3};

/// The state of a body at one time: the root in the world and every joint relative to its parent.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    /// The root, the pelvis.
    pub root: RootState,
    /// The joints, in the order of `body.joints`.
    pub joints: Vec<JointState>,
}

/// The pelvis in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootState {
    /// The centre of the pelvis, in m.
    pub position: [f32; 3],
    /// The rotation `[x, y, z, w]`.
    pub rotation: [f32; 4],
    /// The linear velocity, in m/s.
    pub velocity: [f32; 3],
    /// The angular velocity in the world, in rad/s.
    pub angular_velocity: [f32; 3],
}

/// One joint: its rotation `r` relative to the parent (see `docs/contracts/body.md`) and how fast
/// it turns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointState {
    /// The rotation `inverse(parent) · child`, `[x, y, z, w]`.
    pub rotation: [f32; 4],
    /// The angular velocity of the child relative to the parent, in the joint frame on the
    /// parent's side, in rad/s.
    pub angular_velocity: [f32; 3],
}

impl Pose {
    /// The target of every axis of the body, in the order of the axis list: the angle of the
    /// joint's rotation about the axis and the angular velocity component along it.
    #[must_use]
    pub fn targets(&self, body: &Body) -> Vec<Target> {
        body.joints
            .iter()
            .zip(&self.joints)
            .flat_map(|(joint, state)| {
                let angles = joint_angles(state.rotation, joint);
                joint
                    .axes
                    .iter()
                    .zip(angles)
                    .map(|(axis, angle)| Target {
                        angle,
                        velocity: state.angular_velocity[axis.axis.index()],
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// A [`Pose`] in `f64`, before it is narrowed to the precision of the files.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactPose {
    /// The root.
    pub root: ExactRoot,
    /// The joints, in the order of `body.joints`.
    pub joints: Vec<ExactJoint>,
}

/// The root of an [`ExactPose`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExactRoot {
    /// The centre of the pelvis, in m.
    pub position: DVec3,
    /// The rotation in the world.
    pub rotation: DQuat,
    /// The linear velocity, in m/s.
    pub velocity: DVec3,
    /// The angular velocity in the world, in rad/s.
    pub angular_velocity: DVec3,
}

/// A joint of an [`ExactPose`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExactJoint {
    /// The rotation `inverse(parent) · child`.
    pub rotation: DQuat,
    /// In the joint frame on the parent's side, in rad/s.
    pub angular_velocity: DVec3,
}

impl ExactPose {
    /// The same pose with every velocity 0.
    #[must_use]
    pub fn at_rest(&self) -> Self {
        Self {
            root: ExactRoot {
                velocity: DVec3::ZERO,
                angular_velocity: DVec3::ZERO,
                ..self.root
            },
            joints: self
                .joints
                .iter()
                .map(|joint| ExactJoint {
                    angular_velocity: DVec3::ZERO,
                    ..*joint
                })
                .collect(),
        }
    }
}

impl From<&ExactPose> for Pose {
    fn from(pose: &ExactPose) -> Self {
        Self {
            root: RootState {
                position: array3(pose.root.position),
                rotation: array(pose.root.rotation),
                velocity: array3(pose.root.velocity),
                angular_velocity: array3(pose.root.angular_velocity),
            },
            joints: pose
                .joints
                .iter()
                .map(|joint| JointState {
                    rotation: array(joint.rotation),
                    angular_velocity: array3(joint.angular_velocity),
                })
                .collect(),
        }
    }
}
