//! Building a doll: the rigid bodies, colliders and joints of a body file.

use std::f32::consts::PI;

use motion_formats::body::{self, Axis, Body, Joint, Limits, Motor, Part, Shape};
use motion_formats::episode::PartState;
use rapier3d::prelude::{
    ActiveHooks, ColliderBuilder, ColliderHandle, GenericJoint, GenericJointBuilder, JointAxesMask,
    JointAxis, MotorModel, PhysicsWorld, Pose, RigidBodyBuilder, RigidBodyHandle, Rotation,
};

use super::{Doll, PairFilter, invalid, pelvis_index};
use crate::convert::{rotation, vector};
use crate::error::SimError;

/// Two places in the list of parts.
type PartPair = (usize, usize);

/// See [`Doll::insert`].
pub(super) fn insert(
    world: &mut PhysicsWorld,
    filter: &mut PairFilter,
    body: &Body,
    states: &[PartState],
) -> Result<Doll, SimError> {
    body::validate(body)?;
    if states.len() != body.parts.len() {
        return Err(SimError::StateCount {
            expected: body.parts.len(),
            found: states.len(),
        });
    }
    // All names are looked up before the world changes.
    let joined = joined_parts(body)?;
    let no_contact = no_contact_parts(body)?;
    let pelvis = pelvis_index(body)?;

    let (parts, colliders) = insert_parts(world, body, states, &no_contact);
    filter.extend(
        no_contact
            .iter()
            .map(|&(a, b)| (colliders[a], colliders[b])),
    );
    let mut joints = Vec::with_capacity(body.joints.len());
    let mut axes = Vec::with_capacity(body.axis_count());
    for (joint, &(parent, child)) in body.joints.iter().zip(&joined) {
        let data = joint_data(joint, &body.parts[parent], &body.parts[child]);
        let handle = world.insert_impulse_joint(parts[parent], parts[child], data);
        joints.push(handle);
        axes.extend(joint.axes.iter().map(|a| (handle, joint_axis(a.axis))));
    }
    Ok(Doll {
        pelvis: parts[pelvis],
        parts,
        colliders,
        joints,
        axes,
    })
}

/// The parent and the child of every joint.
fn joined_parts(body: &Body) -> Result<Vec<PartPair>, SimError> {
    let pair = |(i, joint): (usize, &Joint)| {
        Ok((
            find_part(body, &joint.parent, || format!("joints[{i}].parent"))?,
            find_part(body, &joint.child, || format!("joints[{i}].child"))?,
        ))
    };
    body.joints.iter().enumerate().map(pair).collect()
}

/// The two parts of every pair that never touches.
fn no_contact_parts(body: &Body) -> Result<Vec<PartPair>, SimError> {
    let pair = |(i, (a, b)): (usize, &(String, String))| {
        Ok((
            find_part(body, a, || format!("no_contact[{i}].0"))?,
            find_part(body, b, || format!("no_contact[{i}].1"))?,
        ))
    };
    let pairs = body.no_contact.iter().flatten();
    pairs.enumerate().map(pair).collect()
}

fn find_part(body: &Body, name: &str, path: impl Fn() -> String) -> Result<usize, SimError> {
    body.part_index(name)
        .ok_or_else(|| invalid(path(), "must name a part"))
}

/// Adds a rigid body and a collider for every part, in body order.
fn insert_parts(
    world: &mut PhysicsWorld,
    body: &Body,
    states: &[PartState],
    no_contact: &[PartPair],
) -> (Vec<RigidBodyHandle>, Vec<ColliderHandle>) {
    let parts = body.parts.iter().zip(states).enumerate();
    parts
        .map(|(i, (part, state))| {
            let hooks = if no_contact.iter().any(|&(a, b)| a == i || b == i) {
                ActiveHooks::FILTER_CONTACT_PAIRS
            } else {
                ActiveHooks::empty()
            };
            world.insert(rigid_body(state), collider(part).active_hooks(hooks))
        })
        .unzip()
}

fn rigid_body(state: &PartState) -> RigidBodyBuilder {
    let pose = Pose::from_parts(vector(state.position), rotation(state.rotation));
    // A sleeping doll would ignore new targets.
    RigidBodyBuilder::dynamic()
        .pose(pose)
        .linvel(vector(state.velocity))
        .angvel(vector(state.angular_velocity))
        .can_sleep(false)
}

fn collider(part: &Part) -> ColliderBuilder {
    let shape = match &part.shape {
        Shape::Capsule {
            axis,
            half_length,
            radius,
        } => {
            let mut end = [0.0; 3];
            end[axis.index()] = *half_length;
            let end = vector(end);
            ColliderBuilder::capsule_from_endpoints(-end, end, *radius)
        }
        Shape::Box {
            half_extents: [x, y, z],
        } => ColliderBuilder::cuboid(*x, *y, *z),
        Shape::Ball { radius } => ColliderBuilder::ball(*radius),
    };
    shape.mass(part.mass).friction(part.friction)
}

/// The joint with its frames, locked axes, limits and motors. The motors hold the rest pose.
fn joint_data(joint: &Joint, parent: &Part, child: &Part) -> GenericJoint {
    let turn = joint.frame.map_or(Rotation::IDENTITY, rotation);
    let frame_in =
        |part: &Part| Pose::from_parts(vector(joint.anchor) - vector(part.position), turn);
    let builder = GenericJointBuilder::new(locked_axes(joint))
        .local_frame1(frame_in(parent))
        .local_frame2(frame_in(child))
        .contacts_enabled(false);
    let builder = joint.axes.iter().fold(builder, |builder, entry| {
        let axis = joint_axis(entry.axis);
        let motor = &entry.motor;
        let builder = builder
            .motor_model(axis, MotorModel::ForceBased)
            .set_motor(axis, 0.0, 0.0, motor.stiffness, motor.damping)
            .motor_max_force(axis, max_torque(motor));
        if is_full_turn(entry.limits) {
            builder
        } else {
            builder.limits(axis, [entry.limits.min, entry.limits.max])
        }
    });
    builder.build()
}

/// The torque the motor may give: none without stiffness and damping. Rapier turns zero gains into
/// a rigid velocity constraint up to the limit, not into no force, so the limit is what keeps such
/// a motor free.
fn max_torque(motor: &Motor) -> f32 {
    if motor.stiffness <= 0.0 && motor.damping <= 0.0 {
        0.0
    } else {
        motor.max_torque
    }
}

/// Limits of exactly ±π mean no limit. A valid body has none beyond ±π.
fn is_full_turn(limits: Limits) -> bool {
    limits.min <= -PI && limits.max >= PI
}

/// The translations and every axis the joint does not list.
fn locked_axes(joint: &Joint) -> JointAxesMask {
    let free = joint
        .axes
        .iter()
        .fold(JointAxesMask::empty(), |free, entry| {
            free | JointAxesMask::from(joint_axis(entry.axis))
        });
    JointAxesMask::all() - free
}

fn joint_axis(axis: Axis) -> JointAxis {
    match axis {
        Axis::X => JointAxis::AngX,
        Axis::Y => JointAxis::AngY,
        Axis::Z => JointAxis::AngZ,
    }
}
