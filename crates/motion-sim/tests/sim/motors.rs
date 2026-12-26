//! What the motors of a doll do: they hold targets, give way above their torque and stay finite.
//!
//! There is no gravity, the pelvis is fixed and parts do not touch each other: a hip that turns
//! inwards would press one leg against the other, and its motor would rightly miss its target.

use motion_formats::angles::joint_angles;
use motion_formats::body::{Axis, Body, Motor};
use motion_formats::episode::Target;
use motion_sim::doll::{Doll, PairFilter, rest_states};
use rapier3d::prelude::{InteractionGroups, PhysicsWorld, RigidBodyType, Vector};

use crate::support::{
    doll, human, insert, joint_index, joint_rotation, part_index, run, states, weightless,
};

/// 3 s, long enough for every motor to settle.
const SETTLE: usize = 180;
/// How far a joint may be from its target, in rad.
const TOLERANCE: f32 = 0.02;
/// The share of the limit a motor is asked to hold.
const SHARE: f32 = 0.4;

const REST: Target = Target {
    angle: 0.0,
    velocity: 0.0,
};

/// A doll that hangs by its fixed pelvis in a world without gravity.
struct Rig {
    body: Body,
    world: PhysicsWorld,
    filter: PairFilter,
    doll: Doll,
}

impl Rig {
    fn new(body: Body) -> Self {
        let mut world = weightless();
        let mut filter = PairFilter::default();
        let doll = insert(&mut world, &mut filter, &body, &rest_states(&body));
        for collider in doll.colliders() {
            world.colliders[*collider].set_collision_groups(InteractionGroups::none());
        }
        let pelvis = body.pelvis().expect("a pelvis");
        let mut rig = Self {
            body,
            world,
            filter,
            doll,
        };
        rig.fix(pelvis);
        rig
    }

    /// Fixes a part where it is.
    fn fix(&mut self, part: usize) {
        self.world.bodies[self.doll.parts()[part]].set_body_type(RigidBodyType::Fixed, true);
    }

    fn run(&mut self, steps: usize) {
        run(&mut self.world, &self.filter, steps);
    }

    fn rotation(&self, joint: usize) -> [f32; 4] {
        joint_rotation(&self.body, &states(&self.doll, &self.world), joint)
    }

    fn angles(&self, joint: usize) -> Vec<f32> {
        joint_angles(self.rotation(joint), &self.body.joints[joint])
    }

    /// Turns the child of the joint with a constant torque about a world axis.
    fn load(&mut self, joint: usize, torque: Vector) {
        let child = part_index(&self.body, &self.body.joints[joint].child);
        self.world.bodies[self.doll.parts()[child]].add_torque(torque, true);
    }
}

/// The share of the limit nearer to 0; of the other one when that is 0 itself, as in an elbow.
fn target_of(min: f32, max: f32) -> f32 {
    let nearer = if min.abs() < max.abs() { min } else { max };
    let limit = if nearer.abs() > 0.0 {
        nearer
    } else {
        min + max
    };
    SHARE * limit
}

fn assert_every_joint_holds(body: &Body) {
    let mut first_axis = 0;
    for (index, joint) in body.joints.iter().enumerate() {
        let wanted: Vec<f32> = joint
            .axes
            .iter()
            .map(|a| target_of(a.limits.min, a.limits.max))
            .collect();
        let mut targets = vec![REST; body.axis_count()];
        for (target, &angle) in targets[first_axis..].iter_mut().zip(&wanted) {
            target.angle = angle;
        }
        first_axis += joint.axes.len();

        let mut rig = Rig::new(body.clone());
        rig.doll.set_targets(&mut rig.world, &targets);
        rig.run(SETTLE);
        let got = rig.angles(index);
        for (g, w) in got.iter().zip(&wanted) {
            assert!(
                (g - w).abs() <= TOLERANCE,
                "{} {}: {got:?} against {wanted:?}",
                body.name,
                joint.name
            );
        }
        for other in (0..body.joints.len()).filter(|&other| other != index) {
            let angles = rig.angles(other);
            assert!(
                angles.iter().all(|a| a.abs() <= TOLERANCE),
                "{}: {} moves {} to {angles:?}",
                body.name,
                joint.name,
                body.joints[other].name
            );
        }
    }
}

// AC: MP-02.1
#[test]
fn a_motor_holds_its_target() {
    // The shoulder of the doll has a frame and two axes; the copies have a frame and one.
    let one_axis = |place: usize| {
        let mut body = doll();
        let shoulder = joint_index(&body, "shoulder");
        let axis = body.joints[shoulder].axes[place].clone();
        body.joints[shoulder].axes = vec![axis];
        body
    };
    for body in [doll(), one_axis(0), one_axis(1), human()] {
        assert_every_joint_holds(&body);
    }
}

// AC: MP-02.1
#[test]
fn locked_axes_do_not_turn() {
    for axis in [Axis::X, Axis::Z] {
        let mut rig = Rig::new(human());
        let elbow = joint_index(&rig.body, "left_elbow");
        let mut torque = [0.0; 3];
        torque[axis.index()] = 5.0;
        rig.load(elbow, Vector::from_array(torque));
        for step in 0..SETTLE {
            rig.run(1);
            let angle = 2.0 * rig.rotation(elbow)[axis.index()].asin();
            assert!(
                angle.abs() < TOLERANCE,
                "{axis:?} is at {angle} rad after step {step}"
            );
        }
    }
}

// The upper arm is fixed as well. On a free arm the elbow gives way much further, 0.81 rad at
// 60 N·m with one internal PGS iteration and 0.39 with four (P02, P08): Rapier does not solve the
// chain to the end. With 100 iterations it gives the 0.2 rad of the formula there too. On a free arm the
// elbow also runs over its limit at 90 N·m.
// AC: MP-02.1
#[test]
fn a_load_above_the_torque_limit_moves_the_joint_and_one_below_does_not() {
    let settled = |torque: f32| {
        let mut rig = Rig::new(human());
        let elbow = joint_index(&rig.body, "left_elbow");
        rig.fix(part_index(&rig.body, "left_upper_arm"));
        // The elbow bends towards negative angles only.
        rig.load(elbow, Vector::new(0.0, -torque, 0.0));
        rig.run(SETTLE);
        (rig.angles(elbow)[0], rig.body.joints[elbow].axes[0].limits)
    };
    // The motor gives 70 N·m. Below that it gives way by torque / stiffness = 60 / 300 rad.
    let (held, _) = settled(60.0);
    assert!((-0.25..-0.15).contains(&held), "60 N·m: {held} rad");
    let (moved, limits) = settled(90.0);
    assert!(
        (moved - limits.min).abs() < TOLERANCE,
        "90 N·m: {moved} rad"
    );
}

// AC: MP-02.1
#[test]
fn a_motor_without_stiffness_or_torque_does_not_hold() {
    let no_gains = |motor: Motor| Motor {
        stiffness: 0.0,
        damping: 0.0,
        ..motor
    };
    let no_torque = |motor: Motor| Motor {
        max_torque: 0.0,
        ..motor
    };
    let changes: [&dyn Fn(Motor) -> Motor; 2] = [&no_gains, &no_torque];
    for (case, change) in changes.iter().enumerate() {
        let mut body = human();
        let elbow = joint_index(&body, "left_elbow");
        let axis = &mut body.joints[elbow].axes[0];
        axis.motor = change(axis.motor);
        let mut rig = Rig::new(body);
        rig.load(elbow, Vector::new(0.0, -5.0, 0.0));
        let mut furthest = 0.0_f32;
        for _ in 0..SETTLE {
            rig.run(1);
            let all = states(&rig.doll, &rig.world);
            assert!(
                all.iter().all(
                    |s| s.position.iter().chain(&s.rotation).all(|n| n.is_finite())
                        && s.velocity
                            .iter()
                            .chain(&s.angular_velocity)
                            .all(|n| n.is_finite())
                ),
                "case {case}: {all:?}"
            );
            furthest = furthest.min(rig.angles(elbow)[0]);
        }
        assert!(furthest < -1.0, "case {case}: only {furthest} rad");
    }
}
