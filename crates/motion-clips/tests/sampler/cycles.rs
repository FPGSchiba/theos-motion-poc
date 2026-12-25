//! Cyclic clips: each cycle adds the way and the turn of the first, and the curve runs through
//! the seam.

use std::f64::consts::TAU;

use glam::{DQuat, DVec3};
use motion_clips::rotation::{about_y, angle, quat, vec3, yaw};
use motion_clips::{ClipSampler, ExactPose};
use motion_formats::clip::Clip;

use crate::common::{Motion, PELVIS_Y, clip, standin, wobble};

const TURN_PER_SECOND: f64 = 0.2;

fn cyclic_clip() -> Clip {
    let motion = Motion {
        frames: 31,
        cyclic: true,
        tracked: &["left_forearm", "left_thigh", "right_shin"],
        position: &|t| {
            DVec3::new(
                0.3 * (TAU * t).sin(),
                PELVIS_Y + 0.02 * (1.0 - (2.0 * TAU * t).cos()),
                t,
            )
        },
        root: &|t| {
            about_y(TURN_PER_SECOND * t)
                * exp_tilt(0.05 * (TAU * t).sin(), 0.04 * (2.0 * TAU * t).sin())
        },
        joint: &|_, t| wobble(t, [0.5, 0.4, 0.3], [TAU, 2.0 * TAU, TAU]),
        ..Motion::still(30.0, 31)
    };
    clip(&standin(), &motion)
}

fn exp_tilt(x: f64, z: f64) -> DQuat {
    motion_clips::rotation::exp(DVec3::new(x, 0.0, z))
}

fn sampler() -> (ClipSampler, Clip) {
    let clip = cyclic_clip();
    (
        ClipSampler::new(&clip, &standin()).expect("a fitting clip"),
        clip,
    )
}

/// The turn and the move of one cycle, from the clip's first and last frame.
fn one_cycle(clip: &Clip) -> (f64, DVec3) {
    let last = clip.frames() - 1;
    let theta = yaw(quat(clip.root.rotations[last]) * quat(clip.root.rotations[0]).inverse());
    let mut shift = vec3(clip.root.positions[last]) - about_y(theta) * vec3(clip.root.positions[0]);
    shift.y = 0.0;
    (theta, shift)
}

/// A pose one cycle on: turned about Y by `theta` and moved by `shift`.
fn next_cycle(pose: &ExactPose, theta: f64, shift: DVec3) -> ExactPose {
    let turn = about_y(theta);
    let mut next = pose.clone();
    next.root.position = turn * pose.root.position + shift;
    next.root.rotation = turn * pose.root.rotation;
    next.root.velocity = turn * pose.root.velocity;
    next.root.angular_velocity = turn * pose.root.angular_velocity;
    next
}

fn assert_same(a: &ExactPose, b: &ExactPose, tolerance: f64, what: &str) {
    assert!(
        (a.root.position - b.root.position).length() < tolerance,
        "{what}: position"
    );
    assert!(
        angle(a.root.rotation.inverse() * b.root.rotation) < tolerance,
        "{what}: rotation"
    );
    assert!(
        (a.root.velocity - b.root.velocity).length() < tolerance,
        "{what}: velocity"
    );
    assert!(
        (a.root.angular_velocity - b.root.angular_velocity).length() < tolerance,
        "{what}: angular velocity"
    );
    for (x, y) in a.joints.iter().zip(&b.joints) {
        assert!(
            angle(x.rotation.inverse() * y.rotation) < tolerance,
            "{what}: joint"
        );
        assert!(
            (x.angular_velocity - y.angular_velocity).length() < tolerance,
            "{what}: joint velocity"
        );
    }
}

// AC: MP-03.3
#[test]
fn a_cyclic_clip_never_ends() {
    let (sampler, _) = sampler();
    assert!(sampler.is_cyclic());
    assert!(sampler.sample(1e6 + 0.3).is_some());
    assert!(sampler.sample(-1e-9).is_none());
    assert!(sampler.sample(f64::NAN).is_none());
}

// AC: MP-03.3
#[test]
fn one_cycle_later_the_pose_is_moved_and_turned() {
    let (sampler, clip) = sampler();
    let (theta, shift) = one_cycle(&clip);
    assert!((theta - TURN_PER_SECOND).abs() < 1e-6);
    let duration = sampler.duration();
    for t in [0.0, 0.013, 0.5, 0.97, 0.999] {
        let first = sampler.sample_exact(t).expect("a pose");
        let second = sampler.sample_exact(t + duration).expect("a pose");
        assert_same(
            &second,
            &next_cycle(&first, theta, shift),
            1e-9,
            &format!("t {t}"),
        );
    }
}

// AC: MP-03.3
#[test]
fn a_thousand_cycles_equal_the_step_applied_a_thousand_times() {
    let (sampler, clip) = sampler();
    let (theta, shift) = one_cycle(&clip);
    let duration = sampler.duration();
    for within in [0.0, 0.37, 0.9] {
        let mut pose = sampler.sample_exact(within).expect("a pose");
        for _ in 0..1000 {
            pose = next_cycle(&pose, theta, shift);
        }
        let got = sampler
            .sample_exact(1000.0 * duration + within)
            .expect("a pose");
        assert!(
            (got.root.position - pose.root.position).length() < 1e-3,
            "within {within}"
        );
        assert!(
            angle(got.root.rotation.inverse() * pose.root.rotation) < 1e-6,
            "within {within}"
        );
        assert!(
            (got.root.velocity - pose.root.velocity).length() < 1e-6,
            "within {within}"
        );
    }
}

// AC: MP-03.3
#[test]
fn nothing_jumps_at_the_seam() {
    let (sampler, _) = sampler();
    let duration = sampler.duration();
    for n in 1..5 {
        let t = f64::from(n) * duration;
        let (a, b) = (
            sampler.sample_exact(t - 1e-7).expect("a pose"),
            sampler.sample_exact(t + 1e-7).expect("a pose"),
        );
        assert!(
            (a.root.position - b.root.position).length() < 1e-6,
            "seam {n}"
        );
        assert!(
            (a.root.velocity - b.root.velocity).length() < 1e-3,
            "seam {n}"
        );
        assert!(
            (a.root.angular_velocity - b.root.angular_velocity).length() < 1e-3,
            "seam {n}"
        );
        assert!(
            angle(a.root.rotation.inverse() * b.root.rotation) < 1e-6,
            "seam {n}"
        );
        for (x, y) in a.joints.iter().zip(&b.joints) {
            assert!(
                (x.angular_velocity - y.angular_velocity).length() < 1e-3,
                "seam {n}"
            );
            assert!(angle(x.rotation.inverse() * y.rotation) < 1e-6, "seam {n}");
        }
    }
}

// AC: MP-03.3
#[test]
fn a_loop_that_is_not_quite_closed_has_no_jump_at_the_seam() {
    let mut clip = cyclic_clip();
    let last = clip.frames() - 1;
    // The last root frame is 0.9 mm too high, the last frame of one joint is turned by 0.0018 rad:
    // both are within what the contract accepts for a closed loop.
    clip.root.positions[last][1] += 0.0009;
    let track = clip
        .joints
        .iter_mut()
        .find(|track| track.joint == "left_thigh")
        .expect("a tracked joint");
    let turned =
        motion_clips::rotation::exp(DVec3::new(0.0018, 0.0, 0.0)) * quat(track.rotations[last]);
    track.rotations[last] = motion_clips::rotation::array(turned);
    let sampler = ClipSampler::new(&clip, &standin()).expect("a fitting clip");
    let duration = sampler.duration();
    for n in 1..4 {
        let t = f64::from(n) * duration;
        let (a, b) = (
            sampler.sample_exact(t - 1e-7).expect("a pose"),
            sampler.sample_exact(t + 1e-7).expect("a pose"),
        );
        assert!(
            (a.root.position - b.root.position).length() < 1e-5,
            "seam {n}: position"
        );
        assert!(
            angle(a.root.rotation.inverse() * b.root.rotation) < 1e-5,
            "seam {n}: root"
        );
        for (x, y) in a.joints.iter().zip(&b.joints) {
            assert!(
                angle(x.rotation.inverse() * y.rotation) < 1e-5,
                "seam {n}: joint"
            );
        }
    }
}

// AC: MP-03.3
#[test]
fn a_cyclic_clip_of_two_frames_turns_and_moves_on() {
    let body = standin();
    let motion = Motion {
        cyclic: true,
        position: &|t| DVec3::new(0.0, PELVIS_Y, 0.5 * t),
        root: &|t| about_y(3.0 * t),
        ..Motion::still(10.0, 2)
    };
    let sampler = ClipSampler::new(&clip(&body, &motion), &body).expect("a fitting clip");
    assert!((sampler.duration() - 0.1).abs() < 1e-12);
    let end = sampler.sample_exact(0.1).expect("a pose");
    assert!((end.root.position - DVec3::new(0.0, PELVIS_Y, 0.05)).length() < 1e-6);
    assert!(angle(end.root.rotation.inverse() * about_y(0.3)) < 1e-6);
    let later = sampler.sample_exact(0.25).expect("a pose");
    let early = sampler.sample_exact(0.05).expect("a pose");
    assert!(later.root.position.is_finite() && early.root.position.is_finite());
    let (before, after) = (
        sampler.sample_exact(0.1 - 1e-7).expect("a pose"),
        sampler.sample_exact(0.1 + 1e-7).expect("a pose"),
    );
    assert!((before.root.angular_velocity - after.root.angular_velocity).length() < 1e-3);
    assert!((before.root.velocity - after.root.velocity).length() < 1e-3);
    assert!((after.root.angular_velocity.y - 3.0).abs() < 1e-6);
}

// AC: MP-03.3
#[test]
fn a_cyclic_clip_that_does_not_turn_moves_n_times_the_cycle() {
    let body = standin();
    let motion = Motion {
        cyclic: true,
        position: &|t| DVec3::new(0.1 * t, PELVIS_Y, 1.2 * t),
        ..Motion::still(30.0, 31)
    };
    let sampler = ClipSampler::new(&clip(&body, &motion), &body).expect("a fitting clip");
    let (theta, shift) = one_cycle(&clip(&body, &motion));
    assert!(theta.abs() < 1e-9);
    let duration = sampler.duration();
    for n in [1.0, 2.0, 7.0, 100.0] {
        for within in [0.0, 0.4] {
            let first = sampler.sample_exact(within).expect("a pose");
            let later = sampler.sample_exact(n * duration + within).expect("a pose");
            assert!(
                (later.root.position - first.root.position - n * shift).length() < 1e-6,
                "n {n}, within {within}"
            );
            assert!(angle(later.root.rotation.inverse() * first.root.rotation) < 1e-9);
        }
    }
}
