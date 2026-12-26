//! The clip as a reference: the state of every part at a time, and the motor targets of a step.
//! The clip is the synthetic walk, a formula and no motion data.

use std::sync::Arc;

use motion_clips::ClipSampler;
use motion_drive::{Driver, LoadedClip, Stage};
use motion_formats::episode::PartState;
use motion_sim::Controls;
use motion_sim::settings::standard;
use motion_tasks::imitation::reference::{moment, targets};

use crate::synthetic::{human, walk, walk_scene};

const STEP: f64 = 1.0 / 60.0;

/// The driver of the synthetic walk; `from` is where in the clip (in s) the episode begins.
pub fn driver_from(from: Option<f32>) -> Driver {
    let body = human();
    let mut scene = walk_scene();
    if let Some(clips) = scene.clips.as_mut() {
        clips[0].from = from;
    }
    let sampler = ClipSampler::new(&walk(&body), &body).expect("a clip for the body");
    let stage = Stage {
        scene,
        body,
        clips: vec![LoadedClip {
            sampler: Arc::new(sampler),
            sha256: String::new(),
        }],
    };
    Driver::new(&stage, &standard()).expect("a driver")
}

fn speed(state: &PartState) -> f64 {
    state
        .velocity
        .iter()
        .map(|v| f64::from(*v).powi(2))
        .sum::<f64>()
        .sqrt()
}

// AC: MP-10.1
#[test]
fn the_moment_at_time_zero_is_the_start_of_the_driver() {
    let driver = driver_from(None);
    let start = driver.start().expect("a start").expect("a clip start");
    let now = moment(&driver, &human(), 0.0).expect("a moment");
    assert_eq!(now.parts, start);
}

// AC: MP-10.1
#[test]
fn the_velocities_match_the_change_of_the_positions() {
    let driver = driver_from(None);
    let body = human();
    let h = 1e-3;
    for t in [0.2, 0.5, 0.77, 1.3] {
        let before = moment(&driver, &body, t - h).expect("a moment");
        let now = moment(&driver, &body, t).expect("a moment");
        let after = moment(&driver, &body, t + h).expect("a moment");
        for (part, state) in now.parts.iter().enumerate() {
            for axis in 0..3 {
                let slope =
                    f64::from(after.parts[part].position[axis] - before.parts[part].position[axis])
                        / (2.0 * h);
                let velocity = f64::from(state.velocity[axis]);
                assert!(
                    (slope - velocity).abs() < 0.02,
                    "part {part} axis {axis} at {t}: {slope} against {velocity}"
                );
            }
        }
    }
}

// AC: MP-10.1
#[test]
fn positions_never_jump_across_the_end_of_the_cycle() {
    // The walk is one cycle of 1 s; the episode begins one step before its end.
    let driver = driver_from(Some(1.0 - 1.0 / 60.0));
    let body = human();
    let moments: Vec<_> = (0..181)
        .map(|step| moment(&driver, &body, driver.end_of(step)).expect("a moment"))
        .collect();
    for part in 0..body.parts.len() {
        let fastest = moments
            .iter()
            .map(|m| speed(&m.parts[part]))
            .fold(0.0, f64::max);
        for pair in moments.windows(2) {
            let jump: f64 = (0..3)
                .map(|axis| {
                    f64::from(
                        pair[1].parts[part].position[axis] - pair[0].parts[part].position[axis],
                    )
                    .powi(2)
                })
                .sum::<f64>()
                .sqrt();
            assert!(
                jump <= fastest * STEP + 1e-3,
                "part {part} jumps by {jump} m, its speed is at most {fastest} m/s"
            );
        }
    }
}

// AC: MP-10.1
#[test]
fn the_targets_are_those_the_driver_fills() {
    let driver = driver_from(None);
    let body = human();
    let start = driver.start().expect("a start").expect("a clip start");
    for step in [0, 7, 59, 61, 125] {
        let mut controls = Controls::rest(&body);
        driver.drive(step, &start, &mut controls);
        let mine = targets(&driver, &body, step);
        assert_eq!(mine.len(), controls.targets.len());
        for (a, b) in mine.iter().zip(&controls.targets) {
            assert_eq!(a.angle.to_bits(), b.angle.to_bits(), "step {step}");
            assert_eq!(a.velocity.to_bits(), b.velocity.to_bits(), "step {step}");
        }
    }
}
