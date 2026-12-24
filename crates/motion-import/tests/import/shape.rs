//! Cutting a clip, closing it to a loop and turning it to its heading.

use glam::{DQuat, DVec3};
use motion_clips::ClipSampler;
use motion_clips::rotation::{about_y, exp, log, quat, vec3};
use motion_formats::angles::reachable_rotation;
use motion_formats::clip::{Clip, check_with_body, validate};
use motion_import::shape::{Play, ShapeError, place};

use crate::rig::{Rig, Target, difference, standin};
use crate::synth::{Gaps, INTERVALS, joint_index, num, retargeted, walk_target};

fn track<'a>(clip: &'a Clip, part: &str) -> &'a [[f32; 4]] {
    &clip
        .joints
        .iter()
        .find(|t| t.joint == part)
        .expect("a track")
        .rotations
}

fn walk(gaps: Gaps) -> Clip {
    retargeted(&walk_target(&standin(), gaps))
}

const SMALL: Gaps = Gaps {
    joint: 3.0,
    root: 5.0,
    height: 0.01,
};

// AC: MP-03.5
#[test]
fn a_nearly_closed_walk_becomes_a_valid_cycle_along_z() {
    let body = standin();
    let clip = walk(SMALL);
    assert!(!clip.cyclic);
    let placed = place(&clip, &body, &Play::Cycle).expect("closes");
    validate(&placed).expect("valid as a cyclic clip");
    check_with_body(&placed, &body).expect("fits the body");
    assert!(placed.cyclic);
    let (first, last) = (
        vec3(placed.root.positions[0]),
        vec3(placed.root.positions[INTERVALS]),
    );
    assert!(
        first.x.abs() < 1e-6 && first.z.abs() < 1e-6,
        "starts above the origin: {first:?}"
    );
    assert!(
        (first.y - f64::from(clip.root.positions[0][1])).abs() < 1e-6,
        "the height stays"
    );
    assert!(last.x.abs() < 1e-3, "straight along +Z: {last:?}");
    let way = (0.4_f64 * 0.4 + 1.1 * 1.1).sqrt();
    assert!((last.z - way).abs() < 1e-4, "{} is not {way}", last.z);
    assert!((last.y - first.y).abs() < 1e-6);
    let (q0, qn) = (
        quat(placed.root.rotations[0]),
        quat(placed.root.rotations[INTERVALS]),
    );
    assert!(
        difference(q0, qn) < 1e-6,
        "the closing frame has the first rotation"
    );
}

// AC: MP-03.5
#[test]
fn closing_spreads_the_gap_and_keeps_the_rest() {
    let body = standin();
    let clip = walk(SMALL);
    let placed = place(&clip, &body, &Play::Cycle).expect("closes");
    let (before, after) = (
        track(&clip, "left_upper_arm"),
        track(&placed, "left_upper_arm"),
    );
    assert_eq!(after[INTERVALS], after[0], "the closing frame is frame 0");
    let half = INTERVALS / 2;
    let (q0, qn) = (quat(before[0]), quat(before[INTERVALS]));
    let by_hand = quat(before[half]) * exp(log(qn.inverse() * q0) * (num(half) / num(INTERVALS)));
    assert!(
        difference(quat(after[half]), by_hand) < 1e-5,
        "the gap is spread evenly"
    );
    // A joint with no gap stays as it was.
    for k in 0..=INTERVALS {
        let (a, b) = (
            quat(track(&clip, "left_thigh")[k]),
            quat(track(&placed, "left_thigh")[k]),
        );
        assert!(difference(a, b) < 1e-5, "frame {k}");
    }
    // The heading and the height drift are gone along the way.
    let top = |c: &Clip, k: usize| f64::from(c.root.positions[k][1]);
    let (y0, yn) = (top(&clip, 0), top(&clip, INTERVALS));
    let mid = top(&placed, half);
    assert!((mid - (top(&clip, half) + (y0 - yn) * 0.5)).abs() < 1e-5);
}

// AC: MP-03.5
#[test]
fn the_roots_rotation_gap_is_spread_over_every_frame() {
    let body = standin();
    let mut target = walk_target(&body, Gaps::NONE);
    for k in 0..=INTERVALS {
        let s = num(k) / num(INTERVALS);
        // The root drifts in heading and in tilt, 4 degrees in all.
        target.rotations[k] = exp(DVec3::new(0.03 * s, 0.05 * s, 0.02 * s))
            * exp(DVec3::X * (0.05 * libm::sin(std::f64::consts::TAU * s)));
    }
    let clip = retargeted(&target);
    let placed = place(&clip, &body, &Play::Cycle).expect("closes");
    let roots = |c: &Clip| -> Vec<DQuat> { c.root.rotations.iter().map(|q| quat(*q)).collect() };
    let (before, after) = (roots(&clip), roots(&placed));
    let drift = log(before[0] * before[INTERVALS].inverse());
    assert!(
        drift.x.abs() > 0.01 && drift.z.abs() > 0.01,
        "the drift tilts: {drift:?}"
    );
    let turn = after[0] * before[0].inverse();
    for k in 0..=INTERVALS {
        let want = turn * exp(drift * (num(k) / num(INTERVALS))) * before[k];
        assert!(
            difference(after[k], want) < 1e-5,
            "frame {k}: {:?} is not {want:?}",
            after[k]
        );
    }
}

// AC: MP-03.5
#[test]
fn every_joint_of_a_closed_walk_is_reachable() {
    let body = standin();
    let placed = place(&walk(SMALL), &body, &Play::Cycle).expect("closes");
    for joint in &body.joints {
        for (k, r) in track(&placed, &joint.child).iter().enumerate() {
            let again = reachable_rotation(*r, joint);
            assert!(
                difference(quat(*r), quat(again)) < 1e-5,
                "{} in frame {k}",
                joint.name
            );
        }
    }
}

// AC: MP-03.5
#[test]
fn a_two_axis_wrist_stays_on_its_axes() {
    let body = standin();
    let wrist = joint_index(&body, "left_wrist");
    let gap = 4.0_f64.to_radians();
    let at = |k: usize| {
        let s = num(k) / num(INTERVALS);
        exp(DVec3::new(
            0.0,
            0.5 * libm::sin(std::f64::consts::TAU * s) + gap * s,
            0.4 * libm::cos(std::f64::consts::TAU * s),
        ))
    };
    let mut target = walk_target(&body, Gaps::NONE);
    for k in 0..=INTERVALS {
        target.joints[k][wrist] = at(k);
    }
    let clip = retargeted(&target);
    let half = INTERVALS / 2;
    // Closing by the plain product would leave the axes: the test would prove nothing otherwise.
    let (q0, qn) = (at(0), at(INTERVALS));
    let plain = at(half) * exp(log(qn.inverse() * q0) * 0.5);
    assert!(
        plain.x.abs() > 1e-4,
        "the plain product has a part about X: {}",
        plain.x
    );
    let placed = place(&clip, &body, &Play::Cycle).expect("closes");
    for (k, r) in track(&placed, "left_hand").iter().enumerate() {
        assert!(
            f64::from(r[0]).abs() < 1e-6,
            "frame {k} has {} about X",
            r[0]
        );
    }
}

// AC: MP-03.5
#[test]
fn gaps_over_the_limits_are_refused_by_name() {
    let body = standin();
    let error = place(
        &walk(Gaps {
            joint: 7.0,
            ..Gaps::NONE
        }),
        &body,
        &Play::Cycle,
    )
    .expect_err("refused");
    match error {
        ShapeError::JointGap { joint, degrees } => {
            assert_eq!(joint, "left_shoulder");
            assert!((degrees - 7.0).abs() < 1e-3, "{degrees}");
        }
        other => panic!("{other}"),
    }
    let error = place(
        &walk(Gaps {
            root: 7.0,
            ..Gaps::NONE
        }),
        &body,
        &Play::Cycle,
    )
    .expect_err("refused");
    match error {
        ShapeError::JointGap { joint, degrees } => {
            assert_eq!(joint, "pelvis");
            assert!((degrees - 7.0).abs() < 1e-3, "{degrees}");
        }
        other => panic!("{other}"),
    }
    let error = place(
        &walk(Gaps {
            height: 0.04,
            ..Gaps::NONE
        }),
        &body,
        &Play::Cycle,
    )
    .expect_err("refused");
    match error {
        ShapeError::HeightGap { metres } => assert!((metres - 0.04).abs() < 1e-5, "{metres}"),
        other => panic!("{other}"),
    }
}

// AC: MP-03.5
#[test]
fn gaps_just_under_the_limits_pass() {
    let gaps = Gaps {
        joint: 5.9,
        root: 5.9,
        height: 0.029,
    };
    place(&walk(gaps), &standin(), &Play::Cycle).expect("closes");
}

// AC: MP-03.5
#[test]
fn a_cycle_that_goes_nowhere_has_no_way() {
    let body = standin();
    let clip = retargeted(&Target::at_rest(&body, 10));
    assert!(matches!(
        place(&clip, &body, &Play::Cycle),
        Err(ShapeError::NoWay)
    ));
}

// AC: MP-03.5
#[test]
fn a_clip_that_does_not_fit_the_body_is_refused_by_place() {
    let body = standin();
    let clip = Rig::new(standin()).clip(&Target::moving(&body, 10)); // a raw clip has no body
    assert!(matches!(
        place(&clip, &body, &Play::Cycle),
        Err(ShapeError::Format(_))
    ));
}

/// A target that walks along +X, faces +X and rolls about its own X axis at 0.3 rad/s.
fn sideways() -> Target {
    let body = standin();
    let mut target = Target::at_rest(&body, 31);
    for k in 0..31 {
        target.positions[k] = DVec3::new(0.04 * num(k), 0.97, 0.0);
        target.rotations[k] =
            about_y(std::f64::consts::FRAC_PI_2) * exp(DVec3::X * (0.3 * num(k) / 30.0));
    }
    target
}

// AC: MP-03.5
#[test]
fn once_turns_the_heading_to_z_velocities_included() {
    let body = standin();
    let clip = retargeted(&sideways());
    let placed = place(&clip, &body, &Play::Once { heading: 90.0 }).expect("turns");
    assert!(!placed.cyclic);
    validate(&placed).expect("valid");
    check_with_body(&placed, &body).expect("fits");
    let end = vec3(placed.root.positions[30]);
    assert!(end.x.abs() < 1e-5 && (end.z - 1.2).abs() < 1e-5, "{end:?}");
    assert!(
        vec3(placed.root.positions[0]).length() > 0.9,
        "the height stays"
    );
    for (k, joints) in placed.joints.iter().zip(&clip.joints) {
        assert_eq!(k.rotations, joints.rotations, "joints do not turn");
    }
    let (before, after) = (
        ClipSampler::new(&clip, &body)
            .expect("samples")
            .sample(0.5)
            .expect("in range")
            .root,
        ClipSampler::new(&placed, &body)
            .expect("samples")
            .sample(0.5)
            .expect("in range")
            .root,
    );
    let near = |got: [f32; 3], want: [f64; 3]| {
        got.iter()
            .zip(want)
            .all(|(g, w)| (f64::from(*g) - w).abs() < 1e-3)
    };
    assert!(
        near(before.velocity, [1.2, 0.0, 0.0]),
        "{:?}",
        before.velocity
    );
    assert!(
        near(after.velocity, [0.0, 0.0, 1.2]),
        "{:?}",
        after.velocity
    );
    assert!(
        near(before.angular_velocity, [0.0, 0.0, -0.3]),
        "{:?}",
        before.angular_velocity
    );
    assert!(
        near(after.angular_velocity, [0.3, 0.0, 0.0]),
        "{:?}",
        after.angular_velocity
    );
    let facing = quat(placed.root.rotations[0]);
    assert!(difference(facing, DQuat::IDENTITY) < 1e-5, "{facing:?}");
}

// AC: MP-03.5
#[test]
fn once_starts_the_pelvis_above_the_origin_at_any_heading() {
    let body = standin();
    let mut target = Target::at_rest(&body, 6);
    for k in 0..6 {
        target.positions[k] = DVec3::new(3.0 + 0.1 * num(k), 0.97, -2.0 + 0.1 * num(k));
    }
    let placed = place(&retargeted(&target), &body, &Play::Once { heading: 45.0 }).expect("turns");
    let first = vec3(placed.root.positions[0]);
    assert!(first.x.abs() < 1e-6 && first.z.abs() < 1e-6, "{first:?}");
    let last = vec3(placed.root.positions[5]);
    assert!(
        last.x.abs() < 1e-5 && last.z > 0.1,
        "heading 45 is the direction of both: {last:?}"
    );
}

// AC: MP-03.5
#[test]
fn a_heading_that_is_no_number_is_refused() {
    let body = standin();
    let clip = retargeted(&sideways());
    let error = place(&clip, &body, &Play::Once { heading: f64::NAN }).expect_err("refused");
    assert!(matches!(error, ShapeError::Heading { .. }), "{error}");
}

fn read(text: &str) -> Result<Play, ron::error::SpannedError> {
    ron::from_str(text)
}

// AC: MP-03.5
#[test]
fn play_reads_from_ron_and_refuses_unknown_keys() {
    assert_eq!(read("Cycle").expect("reads"), Play::Cycle);
    assert_eq!(
        read("Once(heading: 90.0)").expect("reads"),
        Play::Once { heading: 90.0 }
    );
    assert!(read("Once(heading: 90.0, speed: 1.0)").is_err());
    assert!(read("Once(angle: 90.0)").is_err());
    assert!(read("Once()").is_err());
    assert!(read("Loop").is_err());
}
