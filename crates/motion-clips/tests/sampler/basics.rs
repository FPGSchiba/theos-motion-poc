//! The stand-in body, the frames, constant motion and the errors.

use glam::{DQuat, DVec3};
use motion_clips::rotation::about_y;
use motion_clips::{ClipError, ClipSampler};
use motion_formats::clip;

use crate::common::{
    Motion, PELVIS_Y, clip as make_clip, first_axis, float, same_rotation, standin, wobble,
};

#[test]
fn the_stand_in_body_loads() {
    let body = standin();
    assert_eq!(body.parts.len(), 15);
    assert_eq!(body.joints.len(), 14);
    assert_eq!(body.axis_count(), 32);
    assert_eq!(body.name, "human");
}

#[test]
fn right_limits_are_mirrored_for_y_and_z_only() {
    let body = standin();
    let limits = |joint: &str| {
        body.joints
            .iter()
            .find(|j| j.name == joint)
            .expect("a joint")
            .axes
            .iter()
            .map(|a| (a.limits.min, a.limits.max))
            .collect::<Vec<_>>()
    };
    let (left, right) = (limits("left_shoulder"), limits("right_shoulder"));
    assert_eq!(left[0], right[0]);
    assert_eq!((left[1].0, left[1].1), (-right[1].1, -right[1].0));
    assert_eq!((left[2].0, left[2].1), (-right[2].1, -right[2].0));
    let (left, right) = (limits("left_elbow"), limits("right_elbow"));
    assert_eq!((left[0].0, left[0].1), (-right[0].1, -right[0].0));
    assert_eq!(limits("left_knee"), limits("right_knee"));
}

const TRACKED: [&str; 4] = ["left_forearm", "left_thigh", "chest", "right_shin"];

fn wobbly_joint(name: &str, t: f64) -> DQuat {
    match name {
        "left_forearm" => about_y(-1.0 + 0.5 * (3.0 * t).sin()),
        "left_thigh" => wobble(t, [0.5, 0.3, 0.4], [3.0, 4.0, 5.0]),
        "chest" => wobble(t, [0.2, 0.3, 0.1], [2.0, 6.0, 3.5]),
        _ => wobble(t, [0.6, 0.0, 0.0], [4.5, 1.0, 1.0]),
    }
}

// AC: MP-03.3
#[test]
fn every_frame_gives_the_frames_own_values() {
    let body = standin();
    let motion = Motion {
        frames: 31,
        tracked: &TRACKED,
        position: &|t| DVec3::new(0.2 * (2.0 * t).sin(), PELVIS_Y + 0.05 * t, 1.5 * t),
        root: &|t| wobble(t, [0.3, 0.5, 0.2], [2.5, 3.0, 1.5]),
        joint: &wobbly_joint,
        ..Motion::still(30.0, 31)
    };
    let clip = make_clip(&body, &motion);
    let sampler = ClipSampler::new(&clip, &body).expect("a fitting clip");
    for k in 0..clip.frames() {
        let pose = sampler.sample(float(k) / 30.0).expect("inside the clip");
        for (got, want) in pose.root.position.iter().zip(clip.root.positions[k]) {
            assert!((got - want).abs() < 1e-6, "frame {k}: position");
        }
        assert!(
            same_rotation(pose.root.rotation, clip.root.rotations[k], 1e-6),
            "frame {k}"
        );
        for track in &clip.joints {
            let index = body
                .joints
                .iter()
                .position(|j| j.child == track.joint)
                .expect("a joint");
            assert!(
                same_rotation(pose.joints[index].rotation, track.rotations[k], 1e-6),
                "frame {k}: {}",
                track.joint
            );
        }
        assert_eq!(pose.joints.len(), 14);
    }
}

// AC: MP-03.3
#[test]
fn constant_motion_gives_constant_targets() {
    let body = standin();
    let motion = Motion {
        frames: 31,
        tracked: &["left_forearm"],
        position: &|t| DVec3::new(0.0, PELVIS_Y, 1.5 * t),
        joint: &|_, t| about_y(2.0 * t),
        ..Motion::still(30.0, 31)
    };
    let sampler = ClipSampler::new(&make_clip(&body, &motion), &body).expect("a fitting clip");
    let elbow = first_axis(&body, "left_elbow");
    for t in [0.0, 0.013, 0.2, 0.5 + 1e-3, 0.77, 0.999, 1.0] {
        let pose = sampler.sample(t).expect("inside the clip");
        let targets = pose.targets(&body);
        assert_eq!(targets.len(), 32);
        for (i, target) in targets.iter().enumerate() {
            let (angle, velocity) = if i == elbow {
                (2.0 * t, 2.0)
            } else {
                (0.0, 0.0)
            };
            assert!(
                (f64::from(target.angle) - angle).abs() < 1e-5,
                "t {t}, axis {i}: angle"
            );
            assert!(
                (f64::from(target.velocity) - velocity).abs() < 1e-5,
                "t {t}, axis {i}: velocity"
            );
        }
        assert!(
            (f64::from(pose.root.position[2]) - 1.5 * t).abs() < 1e-5,
            "t {t}"
        );
        assert!((pose.root.velocity[2] - 1.5).abs() < 1e-5, "t {t}");
        assert!(pose.root.velocity[0].abs() < 1e-6 && pose.root.velocity[1].abs() < 1e-6);
    }
}

// AC: MP-03.3
#[test]
fn a_clip_for_another_body_is_refused() {
    let body = standin();
    let clip = make_clip(&body, &Motion::still(30.0, 4));
    let mut other = body.clone();
    other.name = "other".to_owned();
    assert!(matches!(
        ClipSampler::new(&clip, &other),
        Err(ClipError::Format(_))
    ));
}

// AC: MP-03.3
#[test]
fn an_invalid_clip_is_refused() {
    let body = standin();
    let mut clip = make_clip(&body, &Motion::still(30.0, 4));
    clip.rate = 0.0;
    assert!(clip::validate(&clip).is_err());
    assert!(matches!(
        ClipSampler::new(&clip, &body),
        Err(ClipError::Format(_))
    ));
}

// AC: MP-03.3
#[test]
fn a_raw_clip_is_refused() {
    let body = standin();
    let mut clip = make_clip(&body, &Motion::still(30.0, 4));
    clip.body = None;
    assert!(matches!(
        ClipSampler::new(&clip, &body),
        Err(ClipError::Format(_))
    ));
}

// AC: MP-03.3
#[test]
fn the_sampler_can_be_shared() {
    fn shareable<T: Send + Sync>() {}
    shareable::<ClipSampler>();
}
