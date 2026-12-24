//! Part states: positions of the kinematics, velocities that follow the joints. Synthetic clips
//! on the stand-in body; no network, no motion data.

#![cfg(test)]

#[path = "sampler/common.rs"]
#[expect(
    dead_code,
    reason = "the helpers are shared with the sampler tests, which use more of them"
)]
mod common;

use glam::{DQuat, DVec3};
use motion_clips::rotation::{about_y, array, exp, log, quat, vec3};
use motion_clips::{ClipError, ClipSampler, Pose, part_states};
use motion_formats::body::Body;
use motion_formats::episode::PartState;
use motion_formats::kinematics::part_poses;

use common::{Motion, PELVIS_Y, clip, standin, wobble};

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

fn wobbly(body: &Body) -> ClipSampler {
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
        ..Motion::still(30.0, 61)
    };
    ClipSampler::new(&clip(body, &motion), body).expect("a fitting clip")
}

fn states(body: &Body, sampler: &ClipSampler, t: f64) -> Vec<PartState> {
    let pose = sampler.sample(t).expect("inside the clip");
    part_states(body, &pose).expect("a pose of the body")
}

fn with_frame(mut body: Body) -> Body {
    let hip = body
        .joints
        .iter_mut()
        .find(|j| j.name == "left_hip")
        .expect("a joint");
    hip.frame = Some(array(exp(DVec3::new(0.3, 0.4, 0.2))));
    body
}

fn child_first(mut body: Body) -> Body {
    body.joints.reverse();
    body
}

/// The velocities against the central difference of the positions 1e-4 s apart.
fn assert_derivative(body: &Body, sampler: &ClipSampler, times: &[f64]) {
    let half = 0.5e-4;
    for &t in times {
        let (now, before, after) = (
            states(body, sampler, t),
            states(body, sampler, t - half),
            states(body, sampler, t + half),
        );
        for (index, ((state, a), b)) in now.iter().zip(&before).zip(&after).enumerate() {
            let linear = (vec3(b.position) - vec3(a.position)) / (2.0 * half);
            let given = vec3(state.velocity);
            assert!(
                (linear - given).length() < 1e-2,
                "t {t}, part {index}: velocity {given} against {linear}"
            );
            let turn = quat(b.rotation) * quat(a.rotation).inverse();
            let angular = log(turn) / (2.0 * half);
            let given = vec3(state.angular_velocity);
            assert!(
                (angular - given).length() < 1e-2,
                "t {t}, part {index}: angular velocity {given} against {angular}"
            );
        }
    }
}

const TIMES: [f64; 4] = [0.1, 0.55, 1.0, 1.7];

// AC: MP-03.5
#[test]
fn positions_and_rotations_are_those_of_the_kinematics() {
    let body = standin();
    let sampler = wobbly(&body);
    let pose = sampler.sample(0.7).expect("inside the clip");
    let joints: Vec<[f32; 4]> = pose.joints.iter().map(|j| j.rotation).collect();
    let expected =
        part_poses(&body, pose.root.position, pose.root.rotation, &joints).expect("placed");
    let got = part_states(&body, &pose).expect("a pose of the body");
    assert_eq!(got.len(), body.parts.len());
    for (state, place) in got.iter().zip(&expected) {
        assert_eq!(state.position, place.position);
        assert_eq!(state.rotation, place.rotation);
    }
}

// AC: MP-03.5
#[test]
fn velocities_are_the_derivative_of_the_positions() {
    let body = standin();
    assert_derivative(&body, &wobbly(&body), &TIMES);
}

// AC: MP-03.5
#[test]
fn velocities_hold_with_the_joints_listed_child_first() {
    let body = child_first(standin());
    assert_derivative(&body, &wobbly(&body), &TIMES);
}

// AC: MP-03.5
#[test]
fn velocities_hold_with_a_joint_frame() {
    let body = with_frame(standin());
    assert_derivative(&body, &wobbly(&body), &TIMES);
    let both = child_first(with_frame(standin()));
    assert_derivative(&both, &wobbly(&both), &TIMES);
}

// AC: MP-03.5
#[test]
fn the_order_of_the_joints_changes_no_state() {
    let (plain, reversed) = (standin(), child_first(standin()));
    let (a, b) = (wobbly(&plain), wobbly(&reversed));
    for t in TIMES {
        let (x, y) = (states(&plain, &a, t), states(&reversed, &b, t));
        for (p, q) in x.iter().zip(&y) {
            assert!((vec3(p.position) - vec3(q.position)).length() < 1e-5);
            assert!((vec3(p.velocity) - vec3(q.velocity)).length() < 1e-4);
            assert!((vec3(p.angular_velocity) - vec3(q.angular_velocity)).length() < 1e-4);
        }
    }
}

// AC: MP-03.5
#[test]
fn a_spinning_root_gives_the_hand_omega_cross_r() {
    let body = standin();
    let spin = 2.0;
    let motion = Motion {
        root: &|t| about_y(spin * t),
        ..Motion::still(30.0, 31)
    };
    let sampler = ClipSampler::new(&clip(&body, &motion), &body).expect("a fitting clip");
    let omega = DVec3::new(0.0, spin, 0.0);
    let pelvis = body.pelvis().expect("a pelvis");
    for hand in ["left_hand", "right_hand", "left_foot"] {
        let index = body.part_index(hand).expect("a part");
        for t in [0.0, 0.4, 0.9] {
            let all = states(&body, &sampler, t);
            let r = vec3(all[index].position) - vec3(all[pelvis].position);
            let expected = omega.cross(r);
            let got = vec3(all[index].velocity);
            assert!((got - expected).length() < 1e-3, "{hand} at {t}: {got}");
            let turning = vec3(all[index].angular_velocity);
            assert!((turning - omega).length() < 1e-4, "{hand} at {t}");
        }
    }
}

// AC: MP-03.5
#[test]
fn a_pose_with_the_wrong_number_of_joints_is_refused() {
    let body = standin();
    let sampler = wobbly(&body);
    let pose = sampler.sample(0.5).expect("inside the clip");
    let short = Pose {
        joints: pose.joints[1..].to_vec(),
        ..pose
    };
    assert!(matches!(
        part_states(&body, &short),
        Err(ClipError::Kinematics(_))
    ));
}

// AC: MP-03.5
#[test]
fn nan_stays_visible() {
    let body = standin();
    let mut pose = wobbly(&body).sample(0.5).expect("inside the clip");
    pose.joints[0].angular_velocity = [f32::NAN; 3];
    let got = part_states(&body, &pose).expect("a pose of the body");
    assert!(got.iter().any(|s| s.velocity.iter().any(|x| x.is_nan())));
}
