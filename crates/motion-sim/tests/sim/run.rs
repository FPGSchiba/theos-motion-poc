//! Running a scene, and the percentile of what was measured.

use std::ops::ControlFlow;

use motion_formats::body::{Body, Shape};
use motion_formats::episode::{EndReason, HelperWrench, Target};
use motion_sim::bench::percentile;
use motion_sim::run::run_scene;
use motion_sim::{Controls, Push, SimError};

use crate::support::{FLAT, doll, human, in_the_air, one_part, part_index, scene, world};

const GO_ON: ControlFlow<()> = ControlFlow::Continue(());

fn ball() -> Body {
    one_part(Shape::Ball { radius: 0.1 }, 0.8)
}

#[test]
fn controller_and_on_step_take_turns() {
    let mut world = in_the_air(&ball(), true);
    let calls = std::cell::RefCell::new(Vec::new());
    for _ in 0..2 {
        let end = run_scene(
            &mut world,
            3,
            |world, _| calls.borrow_mut().push(("before", world.steps_done())),
            |step| {
                calls.borrow_mut().push(("after", step.step));
                GO_ON
            },
        );
        assert_eq!(end.expect("a run"), EndReason::Finished);
    }
    // The second run goes on where the first one ended.
    let wanted: Vec<_> = (0..6).flat_map(|n| [("before", n), ("after", n)]).collect();
    assert_eq!(calls.into_inner(), wanted);
    assert_eq!(world.steps_done(), 6);
}

#[test]
fn a_break_stops_the_run() {
    let mut world = in_the_air(&ball(), true);
    let end = run_scene(
        &mut world,
        10,
        |_, _| {},
        |step| {
            if step.step == 4 {
                ControlFlow::Break(())
            } else {
                GO_ON
            }
        },
    );
    assert_eq!(end.expect("a run"), EndReason::Stopped);
    assert_eq!(world.steps_done(), 5);
}

#[test]
fn no_steps_need_no_calls() {
    let mut world = in_the_air(&ball(), true);
    let end = run_scene(
        &mut world,
        0,
        |_, _| panic!("the controller is called"),
        |_| panic!("on_step is called"),
    );
    assert_eq!(end.expect("a run"), EndReason::Finished);
    assert_eq!(world.steps_done(), 0);
}

#[test]
fn a_push_set_once_acts_once() {
    let mut world = in_the_air(&ball(), false);
    let mut speeds = Vec::new();
    let push = Push {
        part: 0,
        force: [60.0, 0.0, 0.0],
    };
    run_scene(
        &mut world,
        5,
        |world, controls| {
            if world.steps_done() == 1 {
                controls.pushes.push(push);
            }
        },
        |step| {
            speeds.push(step.parts[0].velocity[0]);
            GO_ON
        },
    )
    .expect("a run");
    // 60 N for 1/60 s on 2 kg.
    let wanted = [0.0, 0.5, 0.5, 0.5, 0.5];
    let near = speeds.iter().zip(wanted).all(|(v, w)| (v - w).abs() < 1e-3);
    assert!(near && speeds.len() == 5, "{speeds:?}");
}

#[test]
fn the_controls_are_at_rest_before_every_call() {
    let body = doll();
    let mut world = world(&body, &scene(FLAT));
    let mut calls = 0;
    run_scene(
        &mut world,
        3,
        |_, controls| {
            assert_eq!(*controls, Controls::rest(&body));
            controls.targets[2] = Target {
                angle: 0.2,
                velocity: 0.1,
            };
            controls.helper = HelperWrench {
                force: [1.0; 3],
                torque: [1.0; 3],
            };
            controls.pushes.push(Push {
                part: 0,
                force: [1.0; 3],
            });
            calls += 1;
        },
        |_| GO_ON,
    )
    .expect("a run");
    assert_eq!(calls, 3);
}

/// The height of the pelvis of the human after 3 s in its rest pose on flat ground, with a spring
/// of `stiffness` in N/m that pulls the pelvis up to where it started.
fn pelvis_height_with_spring(stiffness: f32) -> f32 {
    let body = human();
    let pelvis = part_index(&body, "pelvis");
    let mut world = world(&body, &scene(FLAT));
    let wanted = world.start()[pelvis].position[1];
    let damping = stiffness / 10.0;
    let mut parts = Vec::new();
    let mut height = wanted;
    run_scene(
        &mut world,
        180,
        |world, controls| {
            world.states(&mut parts);
            let state = parts[pelvis];
            let pull = stiffness * (wanted - state.position[1]) - damping * state.velocity[1];
            controls.helper.force = [0.0, pull, 0.0];
        },
        |step| {
            height = step.parts[pelvis].position[1];
            GO_ON
        },
    )
    .expect("a run");
    height
}

#[test]
fn a_controller_can_hold_the_pelvis_with_a_spring() {
    let (held, fallen) = (
        pelvis_height_with_spring(2000.0),
        pelvis_height_with_spring(0.0),
    );
    assert!(
        held > fallen + 0.2,
        "the pelvis is at {held} m with the spring and at {fallen} m without"
    );
}

#[test]
fn an_error_of_the_world_ends_the_run() {
    let mut world = in_the_air(&ball(), true);
    let mut seen = 0;
    let result = run_scene(
        &mut world,
        10,
        |world, controls| {
            if world.steps_done() == 3 {
                controls.pushes.push(Push {
                    part: 1,
                    force: [1.0; 3],
                });
            }
        },
        |_| {
            seen += 1;
            GO_ON
        },
    );
    let error = result.expect_err("a push on a part that does not exist");
    assert!(
        matches!(error, SimError::PushPart { part: 1, .. }),
        "{error}"
    );
    assert_eq!((seen, world.steps_done()), (3, 3));
}

/// Compares by bits: the percentile is one of the values, not one near it.
fn assert_percentile(values: &[f64], share: f64, wanted: Option<f64>) {
    let found = percentile(&mut values.to_vec(), share);
    assert_eq!(
        found.map(f64::to_bits),
        wanted.map(f64::to_bits),
        "{found:?} instead of {wanted:?} at {share}"
    );
}

#[test]
fn a_percentile_is_the_nearest_rank() {
    let hundred: Vec<f64> = (1..=100).rev().map(f64::from).collect();
    // 0.07 * 100.0 is a little more than 7.
    for (share, wanted) in [
        (0.0, 1.0),
        (0.07, 7.0),
        (0.5, 50.0),
        (0.99, 99.0),
        (1.0, 100.0),
    ] {
        assert_percentile(&hundred, share, Some(wanted));
    }
    assert_percentile(&[3.0, 1.0, 2.0], 0.5, Some(2.0));
    assert_percentile(&[4.5], 0.01, Some(4.5));
    assert_percentile(&[4.5], 1.0, Some(4.5));
    assert_percentile(&[], 0.5, None);
}

#[test]
fn a_nan_sorts_last_whatever_its_sign() {
    for nan in [f64::NAN, -f64::NAN] {
        let values = [2.0, nan, f64::INFINITY, 1.0];
        assert_percentile(&values, 0.25, Some(1.0));
        assert_percentile(&values, 0.75, Some(f64::INFINITY));
        assert_percentile(&values, 1.0, Some(nan));
    }
}

#[test]
fn a_share_outside_0_to_1_gives_the_smallest_or_the_largest() {
    let values = [3.0, 1.0, 2.0];
    assert_percentile(&values, -0.5, Some(1.0));
    assert_percentile(&values, 1.5, Some(3.0));
    assert_percentile(&values, f64::INFINITY, Some(3.0));
    assert_percentile(&values, f64::NAN, Some(3.0));
    assert_percentile(&[], 1.5, None);
}
