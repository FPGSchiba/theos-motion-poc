//! A body file as a doll in a Rapier world (§6.2): one rigid body and collider per part, one
//! impulse joint with motors per joint.
//!
//! A world may hold several dolls. All of them share one [`PairFilter`], which every step of the
//! world needs: `world.step_with_events(&filter, &())`.

mod build;
mod filter;

use motion_formats::body::Body;
use motion_formats::episode::{PartState, Target};
use motion_formats::{FormatError, Problem};
use rapier3d::prelude::{
    ColliderHandle, ImpulseJointHandle, JointAxis, PhysicsWorld, RigidBody, RigidBodyHandle,
};

use crate::error::SimError;

pub use filter::PairFilter;

/// The state of a part that Rapier gave up on.
const FAILED: PartState = PartState {
    position: [f32::NAN; 3],
    rotation: [f32::NAN; 4],
    velocity: [f32::NAN; 3],
    angular_velocity: [f32::NAN; 3],
};

/// A body in a Rapier world. It holds only handles: the world owns the parts and joints, and every
/// method needs the world the doll was inserted into.
#[derive(Debug, Clone)]
pub struct Doll {
    parts: Vec<RigidBodyHandle>,
    pelvis: RigidBodyHandle,
    colliders: Vec<ColliderHandle>,
    joints: Vec<ImpulseJointHandle>,
    /// Every motor axis, in the order of the axis list of the body.
    axes: Vec<(ImpulseJointHandle, JointAxis)>,
}

impl Doll {
    /// Puts a body into the world with one state per part, in body order. The motors hold the rest
    /// pose until [`Doll::set_targets`]. The `no_contact` pairs of the body go into `filter`.
    ///
    /// The rotations of `states` must have length 1. Nothing is inserted when it fails.
    ///
    /// # Errors
    /// [`SimError::Format`] for an invalid body, [`SimError::StateCount`] when there is not one
    /// state per part.
    pub fn insert(
        world: &mut PhysicsWorld,
        filter: &mut PairFilter,
        body: &Body,
        states: &[PartState],
    ) -> Result<Self, SimError> {
        build::insert(world, filter, body, states)
    }

    /// The rigid bodies of the parts, in body order.
    #[must_use]
    pub fn parts(&self) -> &[RigidBodyHandle] {
        &self.parts
    }

    /// The rigid body of the part with the role `Pelvis`.
    #[must_use]
    pub fn pelvis(&self) -> RigidBodyHandle {
        self.pelvis
    }

    /// The colliders of the parts, in body order.
    #[must_use]
    pub fn colliders(&self) -> &[ColliderHandle] {
        &self.colliders
    }

    /// The joints, in the order of the file.
    #[must_use]
    pub fn joints(&self) -> &[ImpulseJointHandle] {
        &self.joints
    }

    /// Sets the targets of the motors, one per axis in the order of the axis list. They hold until
    /// they are set again. An axis without a target keeps its old one, and targets beyond the last
    /// axis are ignored.
    pub fn set_targets(&self, world: &mut PhysicsWorld, targets: &[Target]) {
        for (&(joint, axis), target) in self.axes.iter().zip(targets) {
            // Parts never sleep, so there is nothing to wake up.
            if let Some(joint) = world.impulse_joints.get_mut(joint, false) {
                let motor = &mut joint.data.motors[axis as usize];
                motor.target_pos = target.angle;
                motor.target_vel = target.velocity;
            }
        }
    }

    /// Writes the state of every part into `out`, in body order; what was in `out` is dropped.
    ///
    /// A part that went non-finite is all NaN from that step on. Rapier itself hides such a
    /// failure: it puts the part back to its last finite pose and disables it.
    pub fn states(&self, world: &PhysicsWorld, out: &mut Vec<PartState>) {
        out.clear();
        out.extend(
            self.parts
                .iter()
                .map(|&part| working_part(world, part).map_or(FAILED, state_of)),
        );
    }

    /// The largest joint gap, in m: the distance between a joint's anchor as carried by the parent
    /// and as carried by the child. It is 0 without joints and NaN when a jointed part went
    /// non-finite.
    #[must_use]
    pub fn max_joint_gap(&self, world: &PhysicsWorld) -> f32 {
        // `f32::max` would drop a NaN.
        self.joints.iter().fold(0.0, |max, &joint| {
            let gap = joint_gap(world, joint).unwrap_or(f32::NAN);
            if max.is_nan() || max >= gap { max } else { gap }
        })
    }
}

/// The states of a body in its rest pose: the positions of the file, not turned and not moving.
#[must_use]
pub fn rest_states(body: &Body) -> Vec<PartState> {
    body.parts
        .iter()
        .map(|part| PartState {
            position: part.position,
            rotation: [0.0, 0.0, 0.0, 1.0],
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
        })
        .collect()
}

/// The place of the pelvis in the list of parts.
///
/// # Errors
/// [`SimError::Format`] when no part has the role `Pelvis`; a valid body has one.
pub(crate) fn pelvis_index(body: &Body) -> Result<usize, SimError> {
    body.pelvis()
        .ok_or_else(|| invalid("parts".to_owned(), "must have a part with the role Pelvis"))
}

/// The error for one broken rule of a body.
fn invalid(path: String, message: &str) -> SimError {
    SimError::Format(FormatError::Invalid(vec![Problem {
        path,
        message: message.to_owned(),
    }]))
}

/// The rigid body of a part, or `None` when the part has failed. We never disable a body or a
/// collider ourselves, so one that is disabled was quarantined by Rapier for a value that is not
/// finite.
fn working_part(world: &PhysicsWorld, part: RigidBodyHandle) -> Option<&RigidBody> {
    let enabled = |&collider: &ColliderHandle| {
        world
            .colliders
            .get(collider)
            .is_some_and(rapier3d::prelude::Collider::is_enabled)
    };
    world
        .bodies
        .get(part)
        .filter(|body| body.is_enabled() && body.colliders().iter().all(enabled))
}

fn state_of(body: &RigidBody) -> PartState {
    PartState {
        position: body.translation().to_array(),
        rotation: body.rotation().to_array(),
        velocity: body.linvel().to_array(),
        angular_velocity: body.angvel().to_array(),
    }
}

/// The gap of one joint; `None` when one of its parts has failed.
fn joint_gap(world: &PhysicsWorld, joint: ImpulseJointHandle) -> Option<f32> {
    let joint = world.impulse_joints.get(joint)?;
    let parent = working_part(world, joint.body1())?.position();
    let child = working_part(world, joint.body2())?.position();
    let on_parent = parent.transform_point(joint.data.local_anchor1());
    let on_child = child.transform_point(joint.data.local_anchor2());
    Some((on_parent - on_child).length())
}
