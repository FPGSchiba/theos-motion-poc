//! `joint_angles`, `rotation_from_angles` and the target velocity against Rapier itself.
//!
//! A parent is held fixed at a turned pose. A child sits on it with locked translations, both
//! local frames turned by the joint's `frame`, and `ForceBased` motors, in a world without gravity.
//! The tests compare what Rapier does with what §5.3 of the P01 spec says it does.

#![cfg(test)]

use motion_formats::angles::{joint_angles, rotation_from_angles};
use motion_formats::body::{Axis, Joint, JointAxis as BodyAxis, Limits, Motor};
use rapier3d::prelude::*;

const STEPS_TO_REST: usize = 600;
const STEPS_TO_SETTLE: usize = 90;

/// How a motor is driven in a test.
#[derive(Clone, Copy)]
enum Drive {
    /// Hold these angles, in the order of the joint's axes.
    Angles(&'static [f32]),
    /// Turn at these velocities, in the order of the joint's axes, without a spring.
    Velocities(&'static [f32]),
}

fn joint_of(axes: &[Axis], frame: Option<[f32; 4]>) -> Joint {
    Joint {
        name: "j".to_owned(),
        parent: "a".to_owned(),
        child: "b".to_owned(),
        anchor: [0.0; 3],
        frame,
        axes: axes
            .iter()
            .map(|&axis| BodyAxis {
                axis,
                limits: Limits {
                    min: -3.0,
                    max: 3.0,
                },
                motor: Motor {
                    stiffness: 0.0,
                    damping: 0.0,
                    max_torque: 0.0,
                },
            })
            .collect(),
    }
}

fn rapier_axis(axis: Axis) -> JointAxis {
    match axis {
        Axis::X => JointAxis::AngX,
        Axis::Y => JointAxis::AngY,
        Axis::Z => JointAxis::AngZ,
    }
}

fn locked_mask(joint: &Joint) -> JointAxesMask {
    let mut mask = JointAxesMask::LOCKED_SPHERICAL_AXES;
    for (axis, bit) in [
        (Axis::X, JointAxesMask::ANG_X),
        (Axis::Y, JointAxesMask::ANG_Y),
        (Axis::Z, JointAxesMask::ANG_Z),
    ] {
        if !joint.axes.iter().any(|a| a.axis == axis) {
            mask |= bit;
        }
    }
    mask
}

fn rotation(q: [f32; 4]) -> Rotation {
    Rotation::from_xyzw(q[0], q[1], q[2], q[3])
}

fn array(q: Rotation) -> [f32; 4] {
    [q.x, q.y, q.z, q.w]
}

/// A parent held at a turned pose, a child on it, and the joint between them.
struct Rig {
    world: PhysicsWorld,
    parent_pose: Rotation,
    frame: Rotation,
    child: RigidBodyHandle,
}

impl Rig {
    fn new(joint: &Joint, drive: Drive) -> Self {
        let parent_pose = Rotation::from_axis_angle(Vector::new(1.0, 2.0, -0.5).normalize(), 0.8);
        let frame = rotation(joint.frame.unwrap_or([0.0, 0.0, 0.0, 1.0]));
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::ZERO;
        world.integration_parameters.dt = 1.0 / 60.0;
        world.integration_parameters.num_solver_iterations = 8;
        let pose = Pose::from_rotation(parent_pose);
        let parent = world.insert_body(RigidBodyBuilder::fixed().pose(pose));
        let (child, _) = world.insert(
            RigidBodyBuilder::dynamic().pose(pose).can_sleep(false),
            ColliderBuilder::ball(0.5).mass(10.0),
        );
        let mut builder = GenericJointBuilder::new(locked_mask(joint))
            .local_frame1(Pose::from_rotation(frame))
            .local_frame2(Pose::from_rotation(frame))
            .contacts_enabled(false);
        for (i, axis) in joint.axes.iter().enumerate() {
            let a = rapier_axis(axis.axis);
            builder = builder
                .motor_model(a, MotorModel::ForceBased)
                .motor_max_force(a, 1.0e4);
            builder = match drive {
                Drive::Angles(targets) => builder.motor_position(a, targets[i], 60.0, 14.0),
                Drive::Velocities(targets) => builder.motor_velocity(a, targets[i], 50.0),
            };
        }
        world.insert_impulse_joint(parent, child, builder.build());
        Self {
            world,
            parent_pose,
            frame,
            child,
        }
    }

    fn run(&mut self, steps: usize) {
        for _ in 0..steps {
            self.world.step();
        }
    }

    /// The rotation of the child relative to the parent: inverse(parent) · child.
    fn relative_rotation(&self) -> [f32; 4] {
        let child = *self.world.bodies[self.child].rotation();
        array(self.parent_pose.inverse() * child)
    }

    /// The angular velocity of the child relative to the parent, in the joint frame of the parent.
    fn velocity_in_joint_frame(&self) -> [f32; 3] {
        let world = self.world.bodies[self.child].angvel();
        (self.parent_pose * self.frame)
            .inverse()
            .mul_vec3(world)
            .to_array()
    }
}

fn same_rotation(a: [f32; 4], b: [f32; 4]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(p, q)| p * q).sum();
    // The angle between them, which does not care about the sign of a quaternion.
    2.0 * dot.abs().min(1.0).acos()
}

fn turned_frame() -> [f32; 4] {
    let (s, c) = (0.9_f32 / 2.0).sin_cos();
    let axis = Vector::new(0.3, -0.5, 0.8).normalize();
    [axis.x * s, axis.y * s, axis.z * s, c]
}

fn quarter_turn_about_z() -> [f32; 4] {
    let s = std::f32::consts::FRAC_1_SQRT_2;
    [0.0, 0.0, s, s]
}

const CASES: &[(&[Axis], &[f32], bool)] = &[
    (&[Axis::X], &[0.9], false),
    (&[Axis::X, Axis::Y], &[0.5, -0.4], false),
    (&[Axis::Z, Axis::X], &[0.6, 0.3], true),
    (&[Axis::Y, Axis::Z], &[-0.7, 0.5], true),
    (&[Axis::X, Axis::Y, Axis::Z], &[0.5, -0.4, 0.6], false),
    (&[Axis::X, Axis::Y, Axis::Z], &[-0.5, 0.6, 0.4], true),
];

// AC: MP-01.1
#[test]
fn the_angles_of_a_rapier_joint_at_rest_are_the_targets() {
    for (frame_kind, (axes, targets, framed)) in CASES.iter().enumerate() {
        let frame = framed.then(turned_frame);
        let joint = joint_of(axes, frame);
        let mut rig = Rig::new(&joint, Drive::Angles(targets));
        rig.run(STEPS_TO_REST);
        let r = rig.relative_rotation();
        let got = joint_angles(r, &joint);
        for (g, t) in got.iter().zip(targets.iter()) {
            assert!(
                (g - t).abs() < 0.01,
                "case {frame_kind}: {got:?} against {targets:?}"
            );
        }
        let expected = rotation_from_angles(targets, &joint);
        let off = same_rotation(r, expected);
        assert!(
            off < 0.01,
            "case {frame_kind}: the pose is {off} rad away from rotation_from_angles"
        );
    }
}

// AC: MP-01.1
#[test]
fn a_frame_that_turns_x_to_y_gives_the_same_result() {
    let joint = joint_of(&[Axis::X, Axis::Z], Some(quarter_turn_about_z()));
    let targets: &'static [f32] = &[0.6, -0.5];
    let mut rig = Rig::new(&joint, Drive::Angles(targets));
    rig.run(STEPS_TO_REST);
    let got = joint_angles(rig.relative_rotation(), &joint);
    for (g, t) in got.iter().zip(targets) {
        assert!((g - t).abs() < 0.01, "{got:?} against {targets:?}");
    }
}

const VELOCITY_CASES: &[(&[Axis], &[f32], bool)] = &[
    (&[Axis::X], &[0.6], false),
    (&[Axis::Y, Axis::X], &[0.5, -0.4], true),
    (&[Axis::X, Axis::Y, Axis::Z], &[0.5, -0.4, 0.3], false),
    (&[Axis::X, Axis::Y, Axis::Z], &[-0.3, 0.45, 0.6], true),
];

// AC: MP-01.1
#[test]
fn target_velocities_are_components_in_the_joint_frame_of_the_parent() {
    for (case, (axes, targets, framed)) in VELOCITY_CASES.iter().enumerate() {
        let frame = framed.then(turned_frame);
        let joint = joint_of(axes, frame);
        let mut rig = Rig::new(&joint, Drive::Velocities(targets));
        rig.run(STEPS_TO_SETTLE);
        let velocity = rig.velocity_in_joint_frame();
        for (axis, target) in joint.axes.iter().zip(targets.iter()) {
            let got = velocity[axis.axis.index()];
            assert!(
                (got - target).abs() <= 0.01 * target.abs(),
                "case {case}: {velocity:?} against {targets:?} on {axes:?}"
            );
        }
        // An axis that is not listed is locked and does not turn.
        for (index, component) in velocity.iter().enumerate() {
            if !joint.axes.iter().any(|a| a.axis.index() == index) {
                assert!(
                    component.abs() < 0.005,
                    "case {case}: a locked axis turns: {velocity:?}"
                );
            }
        }
    }
}
