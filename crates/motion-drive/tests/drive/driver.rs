//! What the driver puts into the controls of a step: targets, helper and pushes. Everything is
//! synthetic.

use std::error::Error;

use motion_clips::part_states;
use motion_clips::rotation::{array, exp, quat, vec3};
use motion_drive::episode::{self, Setup};
use motion_drive::{DriveError, Driver, Shoves, Stage, Track, helper};
use motion_formats::body::Body;
use motion_formats::episode::{HelperWrench, PartState};
use motion_formats::ground::Ground;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::{HelperSettings, Pose as StartPose, Shove};
use motion_sim::settings::standard;
use motion_sim::{Controls, Push};

use crate::stages::{PUNCH_AT, STEP, played, stage_of, time, track_of};
use crate::synthetic::{human, punch, walk};

/// The synthetic punch over the synthetic walk, turned by 0.4 rad. The clips are made for the human
/// body as it is in its file, since `body` may list its parts in another order.
fn stage(body: &Body) -> Stage {
    let human = human();
    let clips = [played(&walk(&human), 0), played(&punch(&human), PUNCH_AT)];
    stage_of(body, 0.4, &clips)
}

fn driver(stage: &Stage) -> Driver {
    Driver::new(stage, &standard()).expect("a driver")
}

/// The body of the walk at the start of `step`, sunk, shifted and tilted so far that every part of
/// the helper is at its limit.
fn far_off(stage: &Stage, step: u32) -> Vec<PartState> {
    let pose = track_of(stage).pose_held(f64::from(step) * STEP);
    let tilt = exp(glam::DVec3::new(0.7, 0.2, -0.6));
    part_states(&stage.body, &pose)
        .expect("states")
        .into_iter()
        .map(|state| PartState {
            position: [
                state.position[0] + 0.8,
                state.position[1] - 0.3,
                state.position[2] - 0.5,
            ],
            rotation: array(tilt * quat(state.rotation)),
            ..state
        })
        .collect()
}

/// The controls of `step` for a body in `states`.
fn driven(stage: &Stage, step: u32, states: &[PartState]) -> Controls {
    let mut controls = Controls::rest(&stage.body);
    driver(stage).drive(step, states, &mut controls);
    controls
}

fn with_helper(stage: &Stage, change: impl Fn(&mut HelperSettings)) -> Stage {
    let mut stage = stage.clone();
    change(stage.scene.helper.as_mut().expect("a helper"));
    stage
}

fn settings_of(stage: &Stage) -> &HelperSettings {
    stage.scene.helper.as_ref().expect("a helper")
}

// AC: MP-08.1
#[test]
fn the_targets_of_a_step_are_the_clip_at_its_end() {
    let body = human();
    let stage = stage(&body);
    let (driver, track) = (driver(&stage), track_of(&stage));
    // The same controls every time: what they held before is dropped.
    let mut controls = Controls::rest(&body);
    for step in [0, 1, 121, 200] {
        driver.drive(step, &far_off(&stage, step), &mut controls);
        let expected = track.pose_held(time(step)).targets(&body);
        assert_eq!(controls.targets, expected, "step {step}");
        let at_start = track.pose_held(f64::from(step) * STEP).targets(&body);
        assert_ne!(controls.targets, at_start, "step {step}");
        assert_eq!(
            driver.track().pose_held(time(step)).targets(&body),
            expected
        );
    }
}

// AC: MP-08.2
#[test]
fn the_wrench_is_that_of_the_states_and_the_track_at_the_start_of_the_step() {
    let stage = stage(&human());
    let track = track_of(&stage);
    let pelvis = stage.body.pelvis().expect("a pelvis");
    // Limits that are not reached, so that the wrench follows the time of the goal.
    let free = with_helper(&stage, |helper| {
        helper.max_up_force = 1e6;
        helper.max_side_force = 1e6;
        helper.max_upright_torque = 1e6;
    });
    for step in [0, 1, 121, 200] {
        let states = far_off(&stage, step);
        let goal = track.pose_held(f64::from(step) * STEP).root;
        let expected = helper::wrench(settings_of(&free), &goal, &states[pelvis]);
        assert_eq!(driven(&free, step, &states).helper, expected, "step {step}");
        let late = track.pose_held(time(step)).root;
        let wrong = helper::wrench(settings_of(&free), &late, &states[pelvis]);
        assert_ne!(expected, wrong, "step {step}");
    }
}

// AC: MP-08.1, MP-08.2
#[test]
fn the_times_of_a_step_follow_the_steps_per_second() {
    let stage = with_helper(&stage(&human()), |helper| {
        helper.max_up_force = 1e6;
        helper.max_side_force = 1e6;
        helper.max_upright_torque = 1e6;
    });
    let settings = PhysicsSettings {
        steps_per_second: 120,
        ..standard()
    };
    let dt = 1.0 / 120.0;
    let track = Track::new(&stage, dt).expect("a track");
    let driver = Driver::new(&stage, &settings).expect("a driver");
    let pelvis = stage.body.pelvis().expect("a pelvis");
    let mut controls = Controls::rest(&stage.body);
    for step in [1, 121, 200] {
        let states = far_off(&stage, step);
        driver.drive(step, &states, &mut controls);
        let end = track.pose_held(f64::from(step + 1) * dt);
        assert_eq!(controls.targets, end.targets(&stage.body), "step {step}");
        let goal = track.pose_held(f64::from(step) * dt).root;
        let wrench = helper::wrench(settings_of(&stage), &goal, &states[pelvis]);
        assert_eq!(controls.helper, wrench, "step {step}");
    }
}

// AC: MP-08.2
#[test]
fn each_limit_of_the_scene_changes_its_part_of_the_wrench_only() {
    let stage = stage(&human());
    let states = far_off(&stage, 30);
    let parts = |w: HelperWrench| {
        (
            f64::from(w.force[1]),
            f64::from(w.force[0]).hypot(f64::from(w.force[2])),
            vec3(w.torque).length(),
        )
    };
    let near = |got: (f64, f64, f64), want: (f64, f64, f64)| {
        (got.0 - want.0).abs() < 1e-3
            && (got.1 - want.1).abs() < 1e-3
            && (got.2 - want.2).abs() < 1e-3
    };
    let wrench = |stage: &Stage| parts(driven(stage, 30, &states).helper);
    let all = wrench(&stage);
    assert!(near(all, (500.0, 400.0, 400.0)), "{all:?}");
    let up = wrench(&with_helper(&stage, |h| h.max_up_force = 123.0));
    assert!(near(up, (123.0, 400.0, 400.0)), "{up:?}");
    let side = wrench(&with_helper(&stage, |h| h.max_side_force = 123.0));
    assert!(near(side, (500.0, 123.0, 400.0)), "{side:?}");
    let upright = wrench(&with_helper(&stage, |h| h.max_upright_torque = 123.0));
    assert!(near(upright, (500.0, 400.0, 123.0)), "{upright:?}");
}

// AC: MP-08.2
#[test]
fn a_scene_without_a_helper_has_no_wrench() {
    let mut stage = stage(&human());
    let states = far_off(&stage, 30);
    let mut controls = driven(&stage, 30, &states);
    assert_ne!(controls.helper.force, [0.0; 3]);
    stage.scene.helper = None;
    // The controls still hold the wrench of the step before.
    driver(&stage).drive(31, &states, &mut controls);
    assert_eq!(controls.helper.force, [0.0; 3]);
    assert_eq!(controls.helper.torque, [0.0; 3]);
}

// AC: MP-08.3
#[test]
fn the_pushes_are_those_of_the_shoves_in_the_step() {
    let shove = |part: &str, start_step, force| Shove {
        part: part.to_owned(),
        start_step,
        steps: 3,
        force,
    };
    let mut stage = stage(&human());
    stage.scene.shoves = Some(vec![
        shove("chest", 10, [300.0, 0.0, -120.0]),
        shove("head", 12, [0.0, 5.0, 0.0]),
    ]);
    let shoves = Shoves::new(&stage.scene, &stage.body).expect("shoves");
    let driver = driver(&stage);
    let mut controls = Controls::rest(&stage.body);
    let mut counts = Vec::new();
    for step in 9..=15 {
        driver.drive(step, &far_off(&stage, step), &mut controls);
        let expected: Vec<Push> = shoves.in_step(step).collect();
        assert_eq!(controls.pushes, expected, "step {step}");
        counts.push(controls.pushes.len());
    }
    assert_eq!(counts, [0, 1, 1, 2, 1, 1, 0]);
}

// AC: MP-08.2
#[test]
fn a_body_whose_pelvis_is_not_the_first_part_is_held_at_its_pelvis() {
    let first = human();
    let mut last = human();
    last.parts.rotate_left(1);
    let pelvis = last.pelvis().expect("a pelvis");
    assert_ne!(pelvis, 0);
    let (first, last) = (stage(&first), stage(&last));
    let (a, b) = (far_off(&first, 30), far_off(&last, 30));
    assert_eq!(a[0], b[pelvis]);
    let free = |stage: &Stage| {
        with_helper(stage, |helper| {
            helper.max_up_force = 1e6;
            helper.max_side_force = 1e6;
            helper.max_upright_torque = 1e6;
        })
    };
    assert_eq!(
        driven(&free(&last), 30, &b).helper,
        driven(&free(&first), 30, &a).helper
    );
}

#[test]
fn the_start_is_the_track_at_time_0_and_none_in_the_rest_pose() {
    let mut stage = stage(&human());
    stage.scene.start.position = [1.0, -2.0];
    let pose = track_of(&stage).pose_held(0.0);
    let level = part_states(&stage.body, &pose).expect("states");
    let start = |stage: &Stage| driver(stage).start().expect("a start");
    assert_eq!(start(&stage), Some(level.clone()));

    stage.scene.ground = Ground::Bumpy {
        friction: 0.8,
        height: 0.05,
        cell: 0.25,
        size: 20.0,
        seed: 1,
    };
    let raised: Vec<PartState> = level
        .into_iter()
        .map(|state| PartState {
            position: [
                state.position[0],
                state.position[1] + 0.05,
                state.position[2],
            ],
            ..state
        })
        .collect();
    assert_eq!(start(&stage), Some(raised));
    // Only the start is raised, not the track.
    assert_eq!(driver(&stage).track().pose_held(0.0), pose);

    stage.scene.start.pose = StartPose::Rest;
    assert_eq!(start(&stage), None);
}

#[test]
fn a_step_of_no_length_is_refused_by_the_name_of_the_setting() {
    let stage = stage(&human());
    let settings = PhysicsSettings {
        steps_per_second: 0,
        ..standard()
    };
    let setup = Setup {
        settings: &settings,
        commit: "",
        conditions: None,
    };
    let run = episode::run(&stage, &setup, None).expect_err("an error");
    let driver = Driver::new(&stage, &settings).expect_err("an error");
    for error in [run, driver] {
        assert!(matches!(error, DriveError::Simulation { .. }), "{error}");
        let cause = error.source().expect("a cause").to_string();
        assert!(cause.contains("steps_per_second"), "{cause}");
    }
}
