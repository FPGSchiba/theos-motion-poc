//! The doll under the driver: how well it follows a clip, what a shove does to it and how calm the
//! helper is. Every clip and scene is synthetic.

use std::f64::consts::TAU;

use glam::DVec3;
use motion_clips::part_states;
use motion_clips::rotation::{array, exp, quat, vec3};
use motion_drive::{Driver, Stage};
use motion_formats::angles::joint_angles;
use motion_formats::body::Body;
use motion_formats::clip::{Clip, JointTrack};
use motion_formats::episode::{PartState, Step};
use motion_formats::ground::Ground;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::{HelperSettings, Pose as StartPose, Shove};
use motion_metrics::FallRule;
use motion_sim::settings::standard;
use motion_sim::world::empty_step;
use motion_sim::{Controls, World};

use crate::stages::{played, stage_of, track_of};
use crate::synthetic::{human, walk};

/// How far above the ground the doll in the air is, in m.
const HEIGHT: f32 = 5.0;
/// The steps of the first half second, in which the doll settles.
const SETTLING: usize = 30;

fn weightless() -> PhysicsSettings {
    PhysicsSettings {
        gravity: [0.0; 3],
        ..standard()
    }
}

/// Runs `steps` steps in a `world` that `driver` drives; `change` may alter the controls of each.
fn play(
    world: &mut World,
    driver: &Driver,
    steps: u32,
    change: impl Fn(&mut Controls),
) -> Vec<Step> {
    let mut states = Vec::new();
    let mut controls = Controls::rest(world.body());
    (0..steps)
        .map(|n| {
            world.states(&mut states);
            driver.drive(n, &states, &mut controls);
            change(&mut controls);
            let mut step = empty_step();
            world.step(&controls, &mut step).expect("a step");
            step
        })
        .collect()
}

/// A synthetic clip of 4 s: the root stands 5 m up, and every joint swings by ±0.3 rad at 0.5 Hz
/// about its first axis, around 0 or the nearest angle at which the swing keeps within the limits.
fn swing(body: &Body) -> Clip {
    let mut clip = walk(body);
    "synthetic swing".clone_into(&mut clip.name);
    clip.cyclic = false;
    clip.root.positions = vec![[0.0, HEIGHT, 0.0]; 241];
    clip.root.rotations = vec![[0.0, 0.0, 0.0, 1.0]; 241];
    clip.joints = body
        .joints
        .iter()
        .map(|joint| {
            let axis = &joint.axes[0];
            let (min, max) = (f64::from(axis.limits.min), f64::from(axis.limits.max));
            let middle = 0.0_f64.clamp(min + 0.35, max - 0.35);
            let rotation = |k: u32| {
                let angle = middle + 0.3 * (TAU * 0.5 * f64::from(k) / 60.0).sin();
                let mut vector = DVec3::ZERO;
                vector[axis.axis.index()] = angle;
                array(exp(vector))
            };
            JointTrack {
                joint: joint.child.clone(),
                rotations: (0..241).map(rotation).collect(),
            }
        })
        .collect();
    clip
}

/// The angle of every axis of the body in `parts`, in the order of the axis list.
fn angles(body: &Body, parts: &[PartState]) -> Vec<f32> {
    body.joints
        .iter()
        .flat_map(|joint| {
            let turn = |name: &str| quat(parts[body.part_index(name).expect("a part")].rotation);
            let relative = turn(&joint.parent).inverse() * turn(&joint.child);
            joint_angles(array(relative), joint)
        })
        .collect()
}

/// The mean over steps and axes of |angle − target of the step|, from 0.5 s on, in rad.
fn tracking_error(body: &Body, steps: &[Step]) -> f64 {
    let errors: Vec<f64> = steps[SETTLING..]
        .iter()
        .flat_map(|step| {
            let own = angles(body, &step.parts);
            assert_eq!(own.len(), step.targets.len());
            own.into_iter()
                .zip(&step.targets)
                .map(|(angle, target)| f64::from((angle - target.angle).abs()))
                .collect::<Vec<_>>()
        })
        .collect();
    let count = u32::try_from(errors.len()).expect("a small count");
    errors.iter().sum::<f64>() / f64::from(count)
}

// AC: MP-08.1
#[test]
fn a_doll_in_the_air_follows_a_slow_clip() {
    let body = human();
    let mut stage = stage_of(&body, 0.0, &[played(&swing(&body), 0)]);
    stage.scene.helper = Some(HelperSettings {
        hip_height: HEIGHT,
        stiffness: 10000.0,
        damping: 1000.0,
        side_stiffness: 10000.0,
        side_damping: 1000.0,
        upright_stiffness: 1000.0,
        upright_damping: 20.0,
        max_up_force: 1e6,
        max_side_force: 1e6,
        max_upright_torque: 1e6,
    });
    let settings = weightless();
    let driver = Driver::new(&stage, &settings).expect("a driver");
    let start = driver.start().expect("a start");
    let error = |change: fn(&mut Controls)| {
        let mut world =
            World::new(&body, &stage.scene, &settings, start.as_deref()).expect("a world");
        tracking_error(&body, &play(&mut world, &driver, 240, change))
    };
    let with = error(|_| ());
    let without = error(|controls| {
        for target in &mut controls.targets {
            target.velocity = 0.0;
        }
    });
    assert!(with < 0.02, "{with} rad");
    assert!(without >= 2.0 * with, "{without} rad against {with} rad");
}

/// The momentum of the whole body, in N·s.
fn momentum(body: &Body, parts: &[PartState]) -> DVec3 {
    body.parts
        .iter()
        .zip(parts)
        .map(|(part, state)| f64::from(part.mass) * vec3(state.velocity))
        .sum()
}

// AC: MP-08.3
#[test]
fn a_shove_changes_the_momentum_by_force_times_time() {
    let body = human();
    // The world gets the rest pose 5 m up, which only the start of a clip allows; the driver has
    // neither clips nor a helper.
    let in_the_air = stage_of(&body, 0.0, &[played(&walk(&body), 0)]).scene;
    let mut stage: Stage = stage_of(&body, 0.0, &[]);
    stage.scene.clips = None;
    stage.scene.start.pose = StartPose::Rest;
    stage.scene.helper = None;
    stage.scene.shoves = Some(vec![Shove {
        part: "chest".to_owned(),
        start_step: 10,
        steps: 6,
        force: [300.0, 0.0, -120.0],
    }]);
    let mut pose = track_of(&stage).pose_held(0.0);
    pose.root.position[1] = HEIGHT;
    let start = part_states(&body, &pose).expect("states");
    let settings = weightless();
    let driver = Driver::new(&stage, &settings).expect("a driver");
    let mut world = World::new(&body, &in_the_air, &settings, Some(&start)).expect("a world");
    let steps = play(&mut world, &driver, 30, |_| ());
    let at = |step: usize| momentum(&body, &steps[step].parts);
    let expected = DVec3::new(30.0, 0.0, -12.0);
    let near = |got: DVec3, want: DVec3| (got - want).length() <= 0.01 * expected.length();
    assert!(near(at(9), DVec3::ZERO), "before: {:?}", at(9));
    assert!(near(at(10), expected / 6.0), "one step: {:?}", at(10));
    assert!(near(at(15), expected), "after: {:?}", at(15));
    assert!(near(at(29), expected), "later: {:?}", at(29));
}

#[test]
fn the_springs_of_our_scenes_do_not_chatter() {
    let body = human();
    let mut stage = stage_of(&body, 0.0, &[played(&walk(&body), 0)]);
    stage.scene.ground = Ground::Bumpy {
        friction: 0.8,
        height: 0.05,
        cell: 0.25,
        size: 80.0,
        seed: 1,
    };
    let settings = standard();
    let driver = Driver::new(&stage, &settings).expect("a driver");
    let start = driver.start().expect("a start");
    let mut world = World::new(&body, &stage.scene, &settings, start.as_deref()).expect("a world");
    let steps = play(&mut world, &driver, 300, |_| ());
    let rule = FallRule::new(&body, &stage.scene.ground).expect("a rule");
    let fall = steps.iter().position(|step| rule.is_fallen(step));
    assert_eq!(fall, None, "the doll walks");
    let torques: Vec<DVec3> = steps[SETTLING..]
        .iter()
        .map(|step| vec3(step.helper.torque))
        .collect();
    let largest = torques
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).length())
        .fold(0.0, f64::max);
    // A torque that stays at its limit would be calm whatever the springs do.
    let limit = stage.scene.helper.as_ref().map(|h| h.max_upright_torque);
    let limit = f64::from(limit.expect("a helper"));
    let strongest = torques.iter().map(|t| t.length()).fold(0.0, f64::max);
    assert!(strongest > 0.0 && strongest < limit, "{strongest} N·m");
    assert!(largest < 100.0, "{largest} N·m");
}
