//! The poses of the human (§5): the left arm holds each of them against gravity and against a push.
//!
//! The chest is fixed. The upper arm, forearm and hand start in the pose, turned about the
//! shoulder, and the motors hold it. Everything else of the human hangs from the chest.

use motion_formats::angles::joint_angles;
use motion_formats::body::Body;
use motion_formats::episode::{PartState, Target};
use motion_formats::ground::Ground;
use motion_sim::doll::{Doll, PairFilter, rest_states};
use motion_sim::settings;
use rapier3d::prelude::{PhysicsWorld, RigidBodyType, Rotation, Vector};

use crate::support::{Directions, human, insert, joint_index, part_index, run, states};

/// 1.5 s, in which the arm settles.
const SETTLE: usize = 90;
/// 2.5 s after a push.
const AFTER_PUSH: usize = 150;
/// How far the settled arm may be from its pose, in degrees.
const SETTLED_WITHIN: f32 = 15.0;
/// How far a push may move the settled arm, in degrees.
const PUSHED_WITHIN: f32 = 8.0;
const PUSHES: usize = 60;
/// The impulse on the hand, in N·s.
const IMPULSE: f32 = 8.0;
const REST: Target = Target {
    angle: 0.0,
    velocity: 0.0,
};
/// The friction of the ground the human falls on.
const FALL_FRICTION: f32 = 0.9;
/// How far the hand's speed after the impulse may be from impulse / mass, as a share.
const SPEED_WITHIN: f32 = 0.01;
const SEED: u64 = 88_172_645_463_325_252;

/// A turn about a world axis, in degrees.
fn turn(axis: Vector, degrees: f32) -> Rotation {
    Rotation::from_axis_angle(axis, degrees.to_radians())
}

fn rx(degrees: f32) -> Rotation {
    turn(Vector::X, degrees)
}

fn ry(degrees: f32) -> Rotation {
    turn(Vector::Y, degrees)
}

fn rz(degrees: f32) -> Rotation {
    turn(Vector::Z, degrees)
}

/// The arm hanging down, from the T-pose.
fn hang() -> Rotation {
    rz(-90.0)
}

/// The angle between two rotations, in degrees.
fn between(a: Rotation, b: Rotation) -> f32 {
    a.angle_between(b).to_degrees()
}

/// The human in a world with gravity, the chest fixed and the left arm in a pose.
struct Pose {
    world: PhysicsWorld,
    filter: PairFilter,
    doll: Doll,
    upper_arm: usize,
    hand: usize,
    /// The mass of the hand in the body file, in kg.
    hand_mass: f32,
}

impl Pose {
    /// The arm turned by `arm` from the T-pose about the anchor of the shoulder, with an elbow bent
    /// by `elbow` degrees, and the motors set to hold it.
    fn new(arm: Rotation, elbow: f32) -> Self {
        let body = human();
        let mut world = settings::physics_world(&settings::standard()).expect("standard settings");
        let mut filter = PairFilter::default();
        let shoulder = joint_index(&body, "left_shoulder");
        let start = turned_arm(&body, shoulder, arm);
        let doll = insert(&mut world, &mut filter, &body, &start);
        let chest = part_index(&body, "chest");
        world.bodies[doll.parts()[chest]].set_body_type(RigidBodyType::Fixed, true);
        doll.set_targets(&mut world, &targets(&body, shoulder, arm, elbow));
        let mut pose = Self {
            world,
            filter,
            doll,
            upper_arm: part_index(&body, "left_upper_arm"),
            hand: part_index(&body, "left_hand"),
            hand_mass: body.parts[part_index(&body, "left_hand")].mass,
        };
        run(&mut pose.world, &pose.filter, SETTLE);
        pose
    }

    fn upper_arm_rotation(&self) -> Rotation {
        Rotation::from_array(states(&self.doll, &self.world)[self.upper_arm].rotation)
    }

    /// Hits the hand with an impulse and lets the arm answer. The hand must move at once with
    /// the speed the impulse gives it, so that a push that did not arrive cannot pass.
    fn push(&mut self, direction: Vector) {
        let hand = &mut self.world.bodies[self.doll.parts()[self.hand]];
        let before = hand.linvel();
        hand.apply_impulse(direction * IMPULSE, true);
        let gained = (hand.linvel() - before).length();
        let wanted = IMPULSE / self.hand_mass;
        assert!(
            (gained - wanted).abs() <= SPEED_WITHIN * wanted,
            "the hand gains {gained} m/s, not {wanted} m/s"
        );
        run(&mut self.world, &self.filter, AFTER_PUSH);
    }
}

/// The rest pose with the upper arm, the forearm and the hand turned by `arm` about the shoulder.
fn turned_arm(body: &Body, shoulder: usize, arm: Rotation) -> Vec<PartState> {
    let anchor = Vector::from_array(body.joints[shoulder].anchor);
    let mut states = rest_states(body);
    for name in ["left_upper_arm", "left_forearm", "left_hand"] {
        let state = &mut states[part_index(body, name)];
        let at = Vector::from_array(state.position);
        state.position = (anchor + arm * (at - anchor)).to_array();
        state.rotation = arm.to_array();
    }
    states
}

/// The targets of every axis: the shoulder at the angles of `arm`, the elbow bent, the rest at 0.
fn targets(body: &Body, shoulder: usize, arm: Rotation, elbow: f32) -> Vec<Target> {
    let mut targets = vec![REST; body.axis_count()];
    let first = |joint: usize| -> usize { body.joints[..joint].iter().map(|j| j.axes.len()).sum() };
    let angles = joint_angles(arm.to_array(), &body.joints[shoulder]);
    for (place, angle) in angles.into_iter().enumerate() {
        targets[first(shoulder) + place].angle = angle;
    }
    targets[first(joint_index(body, "left_elbow"))].angle = -elbow.to_radians();
    targets
}

/// The arm holds the pose: after settling it is within 15° of it, and 60 random pushes of the hand
/// never move it more than 8° from where it settled.
fn holds(arm: Rotation, elbow: f32) {
    let settled = Pose::new(arm, elbow).upper_arm_rotation();
    let off = between(settled, arm);
    assert!(off <= SETTLED_WITHIN, "settles {off}° from its pose");
    let mut directions = Directions::new(SEED);
    for push in 0..PUSHES {
        let mut pose = Pose::new(arm, elbow);
        pose.push(directions.next_unit());
        let moved = between(pose.upper_arm_rotation(), settled);
        assert!(
            moved <= PUSHED_WITHIN,
            "push {push} leaves it {moved}° away"
        );
    }
}

fn raised(world_shift: f32) -> Vec<PartState> {
    let body = human();
    let mut states = rest_states(&body);
    for state in &mut states {
        state.position[1] += world_shift;
    }
    states
}

/// How many pairs of colliders touch after one step of the rest pose raised by `raise` m, with
/// or without a ground.
fn touching(raise: f32, ground: bool) -> usize {
    let body = human();
    let mut world = settings::physics_world(&settings::standard()).expect("standard settings");
    let mut filter = PairFilter::default();
    insert(&mut world, &mut filter, &body, &raised(raise));
    if ground {
        let flat = Ground::Flat {
            friction: FALL_FRICTION,
        };
        motion_sim::ground::insert(&mut world, &flat).expect("a ground");
    }
    run(&mut world, &filter, 1);
    world
        .narrow_phase
        .contact_pairs()
        .filter(|pair| {
            pair.manifolds()
                .iter()
                .any(|m| m.points.iter().any(|p| p.dist <= 0.0))
        })
        .count()
}

// AC: MP-02.2
#[test]
fn the_rest_pose_in_the_air_has_no_contacts() {
    // The way of looking sees a contact: the same body 1 cm deep in the ground has some.
    assert!(
        touching(-0.01, true) > 0,
        "the look finds no contact on the ground"
    );
    assert_eq!(
        touching(1.0, false),
        0,
        "parts of the rest pose touch each other"
    );
}

#[test]
fn the_human_falls_when_it_only_holds_its_rest_pose() {
    let body = human();
    let mut world = settings::physics_world(&settings::standard()).expect("standard settings");
    let mut filter = PairFilter::default();
    let doll = insert(&mut world, &mut filter, &body, &rest_states(&body));
    motion_sim::ground::insert(
        &mut world,
        &Ground::Flat {
            friction: FALL_FRICTION,
        },
    )
    .expect("a ground");
    let pelvis = part_index(&body, "pelvis");
    let mut lowest = f32::MAX;
    for _ in 0..300 {
        run(&mut world, &filter, 1);
        lowest = lowest.min(states(&doll, &world)[pelvis].position[1]);
    }
    assert!(lowest < 0.6, "the pelvis stays above {lowest} m");
}

// AC: MP-02.2
#[test]
fn holds_the_arm_hanging() {
    holds(hang(), 15.0);
}

// AC: MP-02.2
#[test]
fn holds_a_swing_forward() {
    holds(rx(-30.0) * hang(), 25.0);
}

// AC: MP-02.2
#[test]
fn holds_a_swing_back() {
    holds(rx(45.0) * hang(), 15.0);
}

// AC: MP-02.2
#[test]
fn holds_a_guard() {
    holds(ry(-20.0) * rx(-45.0) * hang(), 125.0);
}

// AC: MP-02.2
#[test]
fn holds_a_punch() {
    holds(ry(-90.0), 5.0);
}

// AC: MP-02.2
#[test]
fn holds_a_punch_with_the_thumb_up() {
    holds(rx(-90.0) * hang(), 5.0);
}

// AC: MP-02.2
#[test]
fn holds_a_punch_across() {
    holds(ry(-25.0) * rx(-90.0) * hang(), 5.0);
}

// AC: MP-02.2
#[test]
fn holds_the_arm_to_the_side() {
    holds(Rotation::IDENTITY, 5.0);
}

// AC: MP-02.2
#[test]
fn holds_the_arm_overhead_from_the_side() {
    holds(rz(80.0), 10.0);
}

// AC: MP-02.2
#[test]
fn holds_a_chop_wind_up() {
    holds(rx(-150.0) * hang(), 90.0);
}
