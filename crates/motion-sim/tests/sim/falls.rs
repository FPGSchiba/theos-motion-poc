//! Falling on bumps: the numbers stay finite and the joints stay together.

use std::ops::ControlFlow;

use motion_formats::episode::EndReason;
use motion_formats::ground::Ground;
use motion_sim::Push;
use motion_sim::bench::percentile;
use motion_sim::run::run_scene;

use crate::support::{floats, human, part_index, scene, world};

/// 10 s.
const STEPS: u32 = 600;
const DIRECTIONS: u8 = 10;
/// 40 N·s within the one step of 1/60 s, in N.
const PUSH: f32 = 2400.0;
/// The chest starts at about twice this height, in m.
const FALLEN: f32 = 0.6;
/// The limit of MP-02.5, in m.
const MAX_GAP: f64 = 0.010;

/// Pushes the human over in one direction. Returns the largest joint gap after every step, in m.
fn fall(seed: u64, direction: u8) -> Vec<f64> {
    let body = human();
    let chest = part_index(&body, "chest");
    let angle = (36.0 * f32::from(direction)).to_radians();
    let push = Push {
        part: chest,
        force: [PUSH * angle.cos(), 0.0, PUSH * angle.sin()],
    };
    let mut world = world(
        &body,
        &scene(Ground::Bumpy {
            friction: 0.9,
            height: 0.05,
            cell: 0.25,
            size: 20.0,
            seed,
        }),
    );
    let mut gaps = Vec::new();
    let mut chest_height = f32::NAN;
    let end = run_scene(
        &mut world,
        STEPS,
        // The gap after a step is read before the next one, since `on_step` has no world.
        |world, controls| match world.steps_done() {
            0 => controls.pushes.push(push),
            _ => gaps.push(f64::from(world.max_joint_gap())),
        },
        |step| {
            let finite = floats(step).iter().all(|n| n.is_finite());
            assert!(finite, "direction {direction}: {step:?}");
            chest_height = step.parts[chest].position[1];
            ControlFlow::Continue(())
        },
    );
    assert_eq!(end.expect("a run"), EndReason::Finished);
    gaps.push(f64::from(world.max_joint_gap()));
    assert!(
        chest_height < FALLEN,
        "direction {direction}: the chest is at {chest_height} m"
    );
    gaps
}

/// Falls in every direction on the ground with this seed.
fn assert_falls_hold_together(seed: u64) {
    let mut gaps: Vec<f64> = (0..DIRECTIONS).flat_map(|k| fall(seed, k)).collect();
    assert_eq!(gaps.len(), 6000);
    let p99 = percentile(&mut gaps, 0.99).expect("gaps");
    let max = percentile(&mut gaps, 1.0).expect("gaps");
    println!(
        "ground {seed}: joint gap p99 {:.2} mm, largest {:.2} mm",
        1000.0 * p99,
        1000.0 * max
    );
    assert!(max.is_finite(), "the largest gap is {max} m");
    assert!(p99 < MAX_GAP, "the 99th percentile is {p99} m");
}

// AC: MP-02.5
#[test]
fn falls_on_ground_1_hold_together() {
    assert_falls_hold_together(1);
}

// AC: MP-02.5
#[test]
fn falls_on_ground_2_hold_together() {
    assert_falls_hold_together(2);
}

// AC: MP-02.5
#[test]
fn falls_on_ground_3_hold_together() {
    assert_falls_hold_together(3);
}
