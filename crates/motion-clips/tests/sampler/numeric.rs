//! The angular velocity is the derivative of the rotation, and nothing jumps.

use glam::{DQuat, DVec3};
use motion_clips::rotation::{angle, array, exp, log, quat};
use motion_clips::{ClipSampler, ExactPose};
use motion_formats::body::Body;

use crate::common::{Motion, PELVIS_Y, clip, standin, wobble};

const TRACKED: [&str; 5] = [
    "left_thigh",
    "left_upper_arm",
    "chest",
    "left_forearm",
    "right_shin",
];

fn wobbly_joint(name: &str, t: f64) -> DQuat {
    match name {
        "left_thigh" => wobble(t, [0.6, 0.5, 0.4], [3.0, 4.0, 5.0]),
        "left_upper_arm" => wobble(t, [0.9, 0.7, 0.8], [2.0, 5.5, 3.0]),
        "chest" => wobble(t, [0.2, 0.3, 0.1], [2.0, 6.0, 3.5]),
        "left_forearm" => wobble(t, [0.0, 1.0, 0.0], [4.0, 1.0, 1.0]),
        _ => wobble(t, [0.6, 0.1, 0.1], [4.5, 1.0, 2.0]),
    }
}

/// The stand-in body with a frame on the left hip.
fn body_with_frame() -> Body {
    let mut body = standin();
    let hip = body
        .joints
        .iter_mut()
        .find(|j| j.name == "left_hip")
        .expect("a joint");
    hip.frame = Some(array(exp(DVec3::new(0.3, 0.4, 0.2))));
    body
}

fn wobbly(body: &Body, flip_odd: bool) -> ClipSampler {
    let motion = Motion {
        frames: 61,
        tracked: &TRACKED,
        position: &|t| {
            DVec3::new(
                0.2 * (2.0 * t).sin(),
                PELVIS_Y + 0.05 * (3.0 * t).cos(),
                1.5 * t,
            )
        },
        root: &|t| wobble(t, [0.3, 0.5, 0.2], [2.5, 3.0, 1.5]),
        joint: &wobbly_joint,
        flip_odd,
        ..Motion::still(30.0, 61)
    };
    ClipSampler::new(&clip(body, &motion), body).expect("a fitting clip")
}

fn exact(sampler: &ClipSampler, t: f64) -> ExactPose {
    sampler.sample_exact(t).expect("inside the clip")
}

/// The angular velocity of a rotation track at `t` from a central difference, in the parent's axes.
fn numeric(a: DQuat, b: DQuat, step: f64) -> DVec3 {
    log(b * a.inverse()) / (2.0 * step)
}

// AC: MP-03.3
#[test]
fn velocities_are_the_derivative_of_the_curve() {
    let body = body_with_frame();
    let sampler = wobbly(&body, false);
    let step = 1e-5;
    let frames: Vec<f64> = (1..60).map(|k| f64::from(k) / 30.0).collect();
    let mut times: Vec<f64> = frames.clone();
    times.extend(
        frames
            .iter()
            .flat_map(|t| [t - 3e-6, t + 3e-6, t + 0.5 / 30.0]),
    );
    times.extend([0.0123, 0.4567, 1.2345, 1.9]);
    for t in times {
        let (before, now, after) = (
            exact(&sampler, t - step),
            exact(&sampler, t),
            exact(&sampler, t + step),
        );
        let v = (after.root.position - before.root.position) / (2.0 * step);
        assert!(
            (v - now.root.velocity).length() < 1e-3,
            "t {t}: root velocity"
        );
        let w = numeric(before.root.rotation, after.root.rotation, step);
        assert!(
            (w - now.root.angular_velocity).length() < 1e-3,
            "t {t}: root angular velocity"
        );
        for (i, joint) in body.joints.iter().enumerate() {
            let frame = joint.frame.map_or(DQuat::IDENTITY, quat);
            let w = frame.inverse()
                * numeric(before.joints[i].rotation, after.joints[i].rotation, step);
            let error = (w - now.joints[i].angular_velocity).length();
            assert!(error < 1e-3, "t {t}: {} off by {error}", joint.name);
        }
    }
}

// AC: MP-03.3
#[test]
fn velocity_is_continuous_across_every_frame() {
    let body = body_with_frame();
    let sampler = wobbly(&body, false);
    for k in 1..60 {
        let t = f64::from(k) / 30.0;
        let (a, b) = (exact(&sampler, t - 1e-7), exact(&sampler, t + 1e-7));
        assert!(
            (a.root.velocity - b.root.velocity).length() < 1e-3,
            "frame {k}"
        );
        assert!(
            (a.root.angular_velocity - b.root.angular_velocity).length() < 1e-3,
            "frame {k}"
        );
        for (x, y) in a.joints.iter().zip(&b.joints) {
            assert!(
                (x.angular_velocity - y.angular_velocity).length() < 1e-3,
                "frame {k}"
            );
            assert!(angle(x.rotation.inverse() * y.rotation) < 1e-5, "frame {k}");
        }
    }
}

// AC: MP-03.3
#[test]
fn quaternion_signs_do_not_matter() {
    let body = body_with_frame();
    let (plain, flipped) = (wobbly(&body, false), wobbly(&body, true));
    for k in 0..120 {
        let t = f64::from(k) * 0.0167;
        let (a, b) = (exact(&plain, t), exact(&flipped, t));
        assert!(
            angle(a.root.rotation.inverse() * b.root.rotation) < 1e-9,
            "t {t}"
        );
        assert!(
            (a.root.angular_velocity - b.root.angular_velocity).length() < 1e-9,
            "t {t}"
        );
        for (x, y) in a.joints.iter().zip(&b.joints) {
            assert!(angle(x.rotation.inverse() * y.rotation) < 1e-9, "t {t}");
            assert!(
                (x.angular_velocity - y.angular_velocity).length() < 1e-9,
                "t {t}"
            );
        }
    }
}

// AC: MP-03.3
#[test]
fn a_track_that_passes_half_a_turn_has_no_jump() {
    let body = standin();
    let motion = Motion {
        frames: 61,
        tracked: &["left_forearm"],
        joint: &|_, t| exp(DVec3::X * 4.0 * t),
        ..Motion::still(60.0, 61)
    };
    let sampler = ClipSampler::new(&clip(&body, &motion), &body).expect("a fitting clip");
    let elbow = body
        .joints
        .iter()
        .position(|j| j.name == "left_elbow")
        .expect("a joint");
    let mut previous = exact(&sampler, 0.0).joints[elbow].rotation;
    for k in 1..=1000 {
        let t = f64::from(k) * 1e-3;
        let pose = exact(&sampler, t);
        let now = pose.joints[elbow];
        assert!(angle(previous.inverse() * now.rotation) < 4.1e-3, "t {t}");
        assert!(
            angle(now.rotation.inverse() * exp(DVec3::X * 4.0 * t)) < 1e-6,
            "t {t}"
        );
        assert!(
            (now.angular_velocity - DVec3::X * 4.0).length() < 1e-4,
            "t {t}"
        );
        previous = now.rotation;
    }
}
