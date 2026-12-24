//! A body file as rigid bodies, colliders and joints, and what is read back from them.

use std::f32::consts::PI;

use motion_formats::body::{Axis, Body, Shape};
use motion_formats::episode::{PartState, Target};
use motion_formats::ground::Ground;
use motion_sim::SimError;
use motion_sim::doll::{Doll, PairFilter, rest_states};
use motion_sim::{ground, settings};
use rapier3d::prelude::{
    ColliderHandle, JointAxesMask, JointAxis, MotorModel, PhysicsWorld, Pose, Rotation, Vector,
};

use crate::support::{doll, human, insert, part_index, run, states, weightless};

/// Tolerance for a value that is only copied or subtracted once.
const TOLERANCE: f32 = 1e-6;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= TOLERANCE
}

/// A world without gravity that holds the body in its rest pose.
fn at_rest(body: &Body) -> (PhysicsWorld, PairFilter, Doll) {
    let mut world = weightless();
    let mut filter = PairFilter::default();
    let doll = insert(&mut world, &mut filter, body, &rest_states(body));
    (world, filter, doll)
}

/// Half the size of a shape along each axis.
fn half_size(shape: &Shape) -> [f32; 3] {
    match shape {
        Shape::Box { half_extents } => *half_extents,
        Shape::Ball { radius } => [*radius; 3],
        Shape::Capsule {
            axis,
            half_length,
            radius,
        } => {
            let mut size = [*radius; 3];
            size[axis.index()] += half_length;
            size
        }
    }
}

fn rapier_axis(axis: Axis) -> (JointAxis, JointAxesMask) {
    match axis {
        Axis::X => (JointAxis::AngX, JointAxesMask::ANG_X),
        Axis::Y => (JointAxis::AngY, JointAxesMask::ANG_Y),
        Axis::Z => (JointAxis::AngZ, JointAxesMask::ANG_Z),
    }
}

fn is_all_nan(state: &PartState) -> bool {
    let numbers = [state.position, state.velocity, state.angular_velocity];
    numbers.iter().flatten().all(|n| n.is_nan()) && state.rotation.iter().all(|n| n.is_nan())
}

// AC: MP-02.1
#[test]
fn one_rigid_body_collider_and_joint_per_entry() {
    for body in [doll(), human()] {
        let (world, _, doll) = at_rest(&body);
        assert_eq!(world.bodies.len(), body.parts.len(), "{}", body.name);
        assert_eq!(world.colliders.len(), body.parts.len(), "{}", body.name);
        assert_eq!(
            world.impulse_joints.len(),
            body.joints.len(),
            "{}",
            body.name
        );
        assert_eq!(doll.parts().len(), body.parts.len(), "{}", body.name);
        assert_eq!(doll.colliders().len(), body.parts.len(), "{}", body.name);
        assert_eq!(doll.joints().len(), body.joints.len(), "{}", body.name);
        for (part, collider) in doll.parts().iter().zip(doll.colliders()) {
            assert!(world.bodies[*part].is_dynamic());
            assert_eq!(world.colliders[*collider].parent(), Some(*part));
        }
    }
}

// AC: MP-02.1
#[test]
fn masses_shapes_and_friction_are_those_of_the_file() {
    for body in [doll(), human()] {
        let (mut world, filter, doll) = at_rest(&body);
        run(&mut world, &filter, 1);
        for (i, part) in body.parts.iter().enumerate() {
            let rigid = &world.bodies[doll.parts()[i]];
            let collider = &world.colliders[doll.colliders()[i]];
            assert!(
                (rigid.mass() - part.mass).abs() <= 1e-4 * part.mass,
                "{}: {} kg",
                part.name,
                rigid.mass()
            );
            assert!(close(collider.friction(), part.friction), "{}", part.name);
            let aabb = collider.shape().compute_local_aabb();
            let size = aabb.half_extents().to_array();
            for (got, want) in size.iter().zip(half_size(&part.shape)) {
                assert!(close(*got, want), "{}: {size:?}", part.name);
            }
            assert!(aabb.center().length() <= TOLERANCE, "{}", part.name);
            let kind = match part.shape {
                Shape::Box { .. } => collider.shape().as_cuboid().is_some(),
                Shape::Ball { .. } => collider.shape().as_ball().is_some(),
                Shape::Capsule { .. } => collider.shape().as_capsule().is_some(),
            };
            assert!(kind, "{} has another kind of shape", part.name);
        }
    }
}

/// Compares every joint of the doll with its entry in the file.
fn assert_joints_are_those_of(body: &Body) {
    let (world, _, doll) = at_rest(body);
    for (joint, handle) in body.joints.iter().zip(doll.joints()) {
        let name = &joint.name;
        let built = world.impulse_joints.get(*handle).expect("the joint");
        let (parent, child) = (
            part_index(body, &joint.parent),
            part_index(body, &joint.child),
        );
        assert_eq!(built.body1(), doll.parts()[parent], "{name}");
        assert_eq!(built.body2(), doll.parts()[child], "{name}");

        let data = &built.data;
        let frame = Rotation::from_array(joint.frame.unwrap_or([0.0, 0.0, 0.0, 1.0]));
        for (local, part) in [(data.local_frame1, parent), (data.local_frame2, child)] {
            let anchor = Vector::from_array(body.parts[part].position) + local.translation;
            let off = (anchor - Vector::from_array(joint.anchor)).length();
            assert!(off <= TOLERANCE, "{name}: the anchor is {off} m away");
            assert!(local.rotation.abs_diff_eq(frame, TOLERANCE), "{name}");
        }
        assert!(!data.contacts_enabled(), "{name}");

        let mut locked = JointAxesMask::LIN_AXES;
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            let (rapier, bit) = rapier_axis(axis);
            let Some(entry) = joint.axes.iter().find(|a| a.axis == axis) else {
                locked |= bit;
                assert!(data.motor(rapier).is_none(), "{name} {axis:?}");
                assert!(data.limits(rapier).is_none(), "{name} {axis:?}");
                continue;
            };
            let motor = data.motor(rapier).expect("a motor");
            assert_eq!(motor.model, MotorModel::ForceBased, "{name} {axis:?}");
            assert!(close(motor.stiffness, entry.motor.stiffness), "{name}");
            assert!(close(motor.damping, entry.motor.damping), "{name}");
            assert!(close(motor.max_force, entry.motor.max_torque), "{name}");
            assert!(close(motor.target_pos, 0.0), "{name}");
            assert!(close(motor.target_vel, 0.0), "{name}");
            let free = close(entry.limits.min, -PI) && close(entry.limits.max, PI);
            let limits = data.limits(rapier).map(|l| (l.min, l.max));
            match limits {
                None => assert!(free, "{name} {axis:?} has no limit"),
                Some((min, max)) => {
                    assert!(!free, "{name} {axis:?} has a limit");
                    assert!(close(min, entry.limits.min), "{name} {axis:?}");
                    assert!(close(max, entry.limits.max), "{name} {axis:?}");
                }
            }
        }
        assert_eq!(data.locked_axes, locked, "{name}");
    }
}

// AC: MP-02.1
#[test]
fn joints_have_the_anchors_limits_gains_and_torque_limits_of_the_file() {
    assert_joints_are_those_of(&doll());
    assert_joints_are_those_of(&human());
}

// AC: MP-02.1
#[test]
fn a_joint_may_name_its_child_before_its_parent() {
    let mut body = doll();
    body.parts.reverse();
    body.joints.reverse();
    assert_joints_are_those_of(&body);
    let (mut world, filter, doll) = at_rest(&body);
    run(&mut world, &filter, 60);
    let gap = doll.max_joint_gap(&world);
    assert!(gap < 1e-4, "the gap is {gap} m");
}

#[test]
fn every_axis_gets_the_target_at_its_place() {
    let body = human();
    let (mut world, _, doll) = at_rest(&body);
    let targets: Vec<Target> = std::iter::successors(Some(0.01_f32), |angle| Some(angle + 0.01))
        .take(body.axis_count())
        .map(|angle| Target {
            angle,
            velocity: -2.0 * angle,
        })
        .collect();
    doll.set_targets(&mut world, &targets);
    let mut left = targets.iter();
    for (joint, handle) in body.joints.iter().zip(doll.joints()) {
        let data = &world.impulse_joints.get(*handle).expect("the joint").data;
        for entry in &joint.axes {
            let motor = data.motor(rapier_axis(entry.axis).0).expect("a motor");
            let target = left.next().expect("one target per axis");
            let at = format!("{} {:?}", joint.name, entry.axis);
            assert!(close(motor.target_pos, target.angle), "{at}");
            assert!(close(motor.target_vel, target.velocity), "{at}");
            assert!(close(motor.stiffness, entry.motor.stiffness), "{at}");
            assert!(close(motor.max_force, entry.motor.max_torque), "{at}");
        }
    }
}

/// The states of the doll with the head moved into the arm, `shift` further along z.
fn head_in_arm(body: &Body, shift: f32) -> Vec<PartState> {
    let mut states = rest_states(body);
    states[part_index(body, "head")].position = body.parts[part_index(body, "arm")].position;
    for state in &mut states {
        state.position[2] += shift;
    }
    states
}

fn touch(world: &PhysicsWorld, a: ColliderHandle, b: ColliderHandle) -> bool {
    world
        .contact_pair(a, b)
        .is_some_and(|pair| pair.manifolds().iter().any(|m| !m.points.is_empty()))
}

#[test]
fn parts_of_no_contact_pass_through_each_other() {
    // Pairs and the parts in them come in any order.
    let mut listed = doll();
    let pairs = [("arm", "head"), ("hand", "pelvis"), ("hand", "chest")];
    listed.no_contact = Some(pairs.map(|(a, b)| (a.to_owned(), b.to_owned())).to_vec());
    let mut unlisted = doll();
    unlisted.no_contact = None;
    let (head, arm) = (part_index(&listed, "head"), part_index(&listed, "arm"));
    for (body, touches) in [(&listed, false), (&unlisted, true)] {
        // Two dolls in one world, 10 m apart: the pairs of the first stay when the second comes.
        let mut world = weightless();
        let mut filter = PairFilter::default();
        let dolls = [0.0, 10.0]
            .map(|shift| insert(&mut world, &mut filter, body, &head_in_arm(body, shift)));
        run(&mut world, &filter, 1);
        for doll in &dolls {
            let (a, b) = (doll.colliders()[head], doll.colliders()[arm]);
            assert_eq!(touch(&world, a, b), touches);
        }
    }
}

#[test]
fn no_contact_holds_only_within_one_doll() {
    let body = doll();
    let (head, arm) = (part_index(&body, "head"), part_index(&body, "arm"));
    let mut world = weightless();
    let mut filter = PairFilter::default();
    // Both dolls at the same place: the head of one is in the arm of the other.
    let [a, b] = [(); 2].map(|()| insert(&mut world, &mut filter, &body, &head_in_arm(&body, 0.0)));
    run(&mut world, &filter, 1);
    assert!(touch(&world, a.colliders()[head], b.colliders()[arm]));
}

#[test]
fn bodies_never_sleep() {
    for body in [doll(), human()] {
        let mut world = settings::physics_world(&settings::standard()).expect("standard settings");
        ground::insert(&mut world, &Ground::Flat { friction: 0.9 }).expect("a valid ground");
        let mut filter = PairFilter::default();
        let doll = insert(&mut world, &mut filter, &body, &rest_states(&body));
        run(&mut world, &filter, 300);
        for (part, handle) in body.parts.iter().zip(doll.parts()) {
            assert!(!world.bodies[*handle].is_sleeping(), "{}", part.name);
        }
    }
}

#[test]
fn a_body_of_one_part_has_no_joint_gap() {
    let mut body = doll();
    body.parts.truncate(1);
    body.joints.clear();
    body.no_contact = None;
    let (mut world, filter, doll) = at_rest(&body);
    run(&mut world, &filter, 10);
    assert!(close(doll.max_joint_gap(&world), 0.0));
    assert_eq!(states(&doll, &world).len(), 1);
}

#[test]
fn the_joint_gap_is_the_distance_of_the_anchors() {
    let body = doll();
    let mut start = rest_states(&body);
    start[part_index(&body, "hand")].position[2] += 0.3;
    let mut world = weightless();
    let doll = insert(&mut world, &mut PairFilter::default(), &body, &start);
    let gap = doll.max_joint_gap(&world);
    assert!((gap - 0.3).abs() <= 1e-5, "the gap is {gap} m");
}

#[test]
fn the_states_are_those_given_and_replace_the_old_ones() {
    let body = doll();
    let turn = Rotation::from_axis_angle(Vector::new(1.0, 2.0, -0.5).normalize(), 0.8);
    let start: Vec<PartState> = rest_states(&body)
        .into_iter()
        .map(|state| {
            let pose = Pose::from_rotation(turn);
            PartState {
                position: pose
                    .transform_point(Vector::from_array(state.position))
                    .to_array(),
                rotation: turn.to_array(),
                velocity: [1.0, 2.0, 3.0],
                angular_velocity: [-0.1, 0.2, 0.3],
            }
        })
        .collect();
    let mut world = weightless();
    let doll = insert(&mut world, &mut PairFilter::default(), &body, &start);
    let mut out = rest_states(&body);
    doll.states(&world, &mut out);
    assert_eq!(out, start);
}

// Review focus 1 of the plan: Rapier rolls such a part back to its last finite pose and disables
// it, so its body looks healthy.
#[test]
fn a_part_that_went_non_finite_reads_nan() {
    let body = doll();
    let hand = part_index(&body, "hand");
    let (mut world, filter, doll) = at_rest(&body);
    world.bodies[doll.parts()[hand]].add_force(Vector::new(f32::MAX, 0.0, 0.0), true);
    run(&mut world, &filter, 2);
    let rolled_back = world.bodies[doll.parts()[hand]].translation();
    assert!(rolled_back.is_finite(), "Rapier shows a finite pose");
    for step in 0..=10 {
        let state = states(&doll, &world)[hand];
        assert!(is_all_nan(&state), "{step} steps later: {state:?}");
        assert!(doll.max_joint_gap(&world).is_nan(), "{step} steps later");
        run(&mut world, &filter, 1);
    }
}

#[test]
fn states_of_the_wrong_length_are_refused() {
    let body = doll();
    let mut world = weightless();
    let short = &rest_states(&body)[1..];
    let error = Doll::insert(&mut world, &mut PairFilter::default(), &body, short)
        .expect_err("too few states");
    assert!(
        matches!(
            error,
            SimError::StateCount {
                expected: 5,
                found: 4
            }
        ),
        "{error}"
    );
    assert_eq!(world.bodies.len(), 0, "nothing is left behind");
}

#[test]
fn an_invalid_body_is_refused() {
    let mut body = doll();
    body.joints[0].child = "nobody".to_owned();
    let mut world = weightless();
    let states = rest_states(&body);
    let error = Doll::insert(&mut world, &mut PairFilter::default(), &body, &states)
        .expect_err("a joint without a child");
    assert!(matches!(error, SimError::Format(_)), "{error}");
    assert_eq!(world.bodies.len(), 0, "nothing is left behind");
}
