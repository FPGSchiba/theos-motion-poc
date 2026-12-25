//! The kinematic check of a retargeted clip.

use glam::DVec3;
use motion_clips::rotation::exp;
use motion_formats::clip::Clip;
use motion_import::play::{PlayError, Report, play};
use motion_import::shape::{Play, place};

use crate::rig::{Target, standin};
use crate::synth::{
    Gaps, INTERVALS, joint_index, num, punch_text, retargeted, run, walk_target, walk_text,
};

fn report(target: &Target) -> Report {
    play(&retargeted(target), &standin()).expect("plays")
}

fn speed_of(report: &Report, part: &str) -> f64 {
    report
        .strikers
        .iter()
        .find(|s| s.part == part)
        .expect("a striker")
        .speed
}

// AC: MP-03.5
#[test]
fn a_hand_on_a_straight_arm_spinning_at_3_rad_per_s_moves_3_r() {
    let body = standin();
    let shoulder = joint_index(&body, "left_shoulder");
    let mut target = Target::at_rest(&body, 21);
    for k in 0..21 {
        target.joints[k][shoulder] = exp(DVec3::Z * (3.0 * num(k) / 30.0));
    }
    let report = report(&target);
    let r = 0.788 - 0.19; // from the shoulder's anchor to the centre of the hand
    let speed = speed_of(&report, "left_hand");
    assert!(
        (speed - 3.0 * r).abs() < 0.01 * 3.0 * r,
        "{speed} is not {}",
        3.0 * r
    );
    assert!(speed_of(&report, "right_hand") < 1e-3);
    let names: Vec<&str> = report.strikers.iter().map(|s| s.part.as_str()).collect();
    assert_eq!(
        names,
        ["left_hand", "right_hand"],
        "in the order of the parts"
    );
}

// AC: MP-03.5
#[test]
fn an_elbow_10_degrees_beyond_its_limit_is_reported_as_10() {
    let body = standin();
    let target = Target::at_rest(&body, 5).with_joint(
        &body,
        "left_elbow",
        exp(DVec3::Y * 10.0_f64.to_radians()),
    );
    let report = report(&target);
    assert_eq!(report.beyond_limits.len(), 1, "{:?}", report.beyond_limits);
    assert_eq!(report.beyond_limits[0].joint, "left_elbow");
    assert!(
        (report.beyond_limits[0].degrees - 10.0).abs() < 1e-2,
        "{:?}",
        report.beyond_limits
    );
}

// AC: MP-03.5
#[test]
fn a_clip_inside_its_limits_reports_no_excess() {
    let body = standin();
    assert_eq!(report(&Target::at_rest(&body, 5)).beyond_limits, []);
}

/// The lowest point of the left foot when the ankle is turned by `theta` about X.
fn lowest_of_tilted_foot(theta: f64) -> f64 {
    let (c, s) = (libm::cos(theta), libm::sin(theta));
    // The foot's centre is (0, -0.045, 0.055) from the ankle's anchor, 0.08 above the ground; its
    // box has half sizes 0.045, 0.035 and 0.125.
    0.08 - 0.045 * c - 0.055 * s - (0.035 * c.abs() + 0.125 * s.abs())
}

// AC: MP-03.5
#[test]
fn the_lowest_point_of_a_tilted_foot_box() {
    let body = standin();
    let ankle = joint_index(&body, "left_ankle");
    let mut target = Target::at_rest(&body, 11);
    for k in 0..11 {
        target.joints[k][ankle] = exp(DVec3::X * (30.0_f64.to_radians() * num(k) / 10.0));
    }
    let report = report(&target);
    let low = lowest_of_tilted_foot(30.0_f64.to_radians());
    assert!(low < -0.07, "the test tilts far enough: {low}");
    assert!(
        (report.foot_low - low).abs() < 1e-4,
        "{} is not {low}",
        report.foot_low
    );
    assert!(
        report.foot_high.abs() < 1e-4,
        "{} (flat feet stand on 0)",
        report.foot_high
    );
    assert!(
        report.beyond_limits.is_empty(),
        "{:?}",
        report.beyond_limits
    );
}

fn closed(gaps: Gaps) -> Clip {
    let body = standin();
    place(&retargeted(&walk_target(&body, gaps)), &body, &Play::Cycle).expect("closes")
}

// AC: MP-03.5
#[test]
fn a_cyclic_clip_covers_three_cycles() {
    let body = standin();
    let cyclic = play(
        &closed(Gaps {
            joint: 1.0,
            root: 1.0,
            height: 0.005,
        }),
        &body,
    )
    .expect("plays");
    let once = play(&retargeted(&walk_target(&body, Gaps::NONE)), &body).expect("plays");
    // One cycle is one second: 60 steps and the one at its end.
    assert_eq!(once.steps, 61);
    assert_eq!(cyclic.steps, 181);
    assert_eq!(INTERVALS, 30);
}

// AC: MP-03.5
#[test]
fn a_value_that_is_not_finite_fails_the_play() {
    let body = standin();
    let mut clip = retargeted(&Target::at_rest(&body, 5));
    clip.root.positions[1][0] = 3.0e38;
    assert!(matches!(
        play(&clip, &body),
        Err(PlayError::NotFinite { .. })
    ));
}

// AC: MP-03.5
#[test]
fn a_clip_that_does_not_fit_the_body_fails_the_play() {
    let body = standin();
    let mut clip = retargeted(&Target::at_rest(&body, 5));
    clip.body = None;
    assert!(matches!(play(&clip, &body), Err(PlayError::Clip(_))));
}

// AC: MP-03.5
#[test]
fn a_body_without_feet_fails_the_play() {
    let body = crate::rig::footless();
    let clip = retargeted(&Target::at_rest(&standin(), 5));
    assert!(matches!(play(&clip, &body), Err(PlayError::NoFoot)));
}

// AC: MP-03.5
#[test]
fn a_synthetic_walk_goes_through_the_whole_path() {
    let body = standin();
    let clip = run(&walk_text(), crate::synth::WALK_CUT, &Play::Cycle);
    assert!(clip.cyclic);
    let way = f64::from(clip.root.positions[29][2]);
    assert!(
        way > 1.0 && f64::from(clip.root.positions[29][0]).abs() < 1e-3,
        "{way}"
    );
    let report = play(&clip, &body).expect("plays");
    // 29 intervals at 30 frames/s, three times, at 60 steps/s: 174 steps and the first.
    assert_eq!(report.steps, 175);
    assert!(report.foot_low.is_finite() && report.foot_high.is_finite());
    assert!(report.foot_low <= report.foot_high);
    assert_eq!(report.strikers.len(), 2);
}

// AC: MP-03.5
#[test]
fn a_synthetic_punch_goes_through_the_whole_path() {
    let body = standin();
    let clip = run(&punch_text(), (None, None), &Play::Once { heading: 0.0 });
    assert!(!clip.cyclic);
    let report = play(&clip, &body).expect("plays");
    assert_eq!(report.steps, 59);
    // The arm swings by (pi / 2) sin^2(pi p) with p = frame / 29: at most pi^2 / 2 per unit of p,
    // that is 30 / 29 times as much per second, and the hand is 0.598 m from the shoulder.
    let expected = std::f64::consts::PI.powi(2) / 2.0 * 30.0 / 29.0 * 0.598;
    let right = speed_of(&report, "right_hand");
    assert!(
        (right - expected).abs() < 0.05 * expected,
        "{right} is not {expected}"
    );
    assert!(speed_of(&report, "left_hand") < 1e-3);
}
