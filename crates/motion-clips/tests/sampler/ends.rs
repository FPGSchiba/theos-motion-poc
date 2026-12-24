//! The ends of a clip: where there is a pose and where there is none.

use glam::DVec3;
use motion_clips::{ClipSampler, Pose};

use crate::common::{Motion, PELVIS_Y, clip, standin};

fn walking() -> (ClipSampler, f64) {
    let body = standin();
    let motion = Motion {
        position: &|t| DVec3::new(0.0, PELVIS_Y, 1.5 * t),
        ..Motion::still(30.0, 31)
    };
    let sampler = ClipSampler::new(&clip(&body, &motion), &body).expect("a fitting clip");
    let duration = sampler.duration();
    (sampler, duration)
}

fn at_rest(pose: &Pose) -> bool {
    let zero = |v: &[f32; 3]| v.iter().all(|x| x.abs() <= 0.0);
    zero(&pose.root.velocity)
        && zero(&pose.root.angular_velocity)
        && pose.joints.iter().all(|j| zero(&j.angular_velocity))
}

// AC: MP-03.3
#[test]
fn a_clip_that_is_not_cyclic_has_no_pose_past_its_end() {
    let (sampler, end) = walking();
    assert!((end - 1.0).abs() < 1e-12);
    assert!(!sampler.is_cyclic());
    assert!(sampler.sample(end).is_some());
    assert!(sampler.sample(end + 0.5e-6).is_some());
    assert!(sampler.sample(end + 2e-6).is_none());
    assert!(sampler.sample(-1e-9).is_none());
    assert!(sampler.sample(f64::NAN).is_none());
    assert!(sampler.sample(f64::INFINITY).is_none());
    assert!(sampler.sample(0.0).is_some());
}

// AC: MP-03.3
#[test]
fn within_the_tolerance_the_last_frame_is_given() {
    let (sampler, end) = walking();
    let last = sampler.sample(end).expect("the end has a pose");
    assert_eq!(sampler.sample(end + 0.5e-6), Some(last));
}

// AC: MP-03.3
#[test]
fn holding_gives_the_nearest_end_at_rest() {
    let (sampler, end) = walking();
    let last = sampler.sample_held(end + 3.0);
    assert!(at_rest(&last));
    assert!((last.root.position[2] - 1.5).abs() < 1e-5);
    assert_eq!(
        last.root.position,
        sampler.sample_held(end + 2e-6).root.position
    );
    for t in [-1.0, -1e-9, f64::NAN] {
        let first = sampler.sample_held(t);
        assert!(at_rest(&first), "t {t}");
        assert!(first.root.position[2].abs() < 1e-6, "t {t}");
    }
    let inside = sampler.sample_held(0.5);
    assert!((inside.root.velocity[2] - 1.5).abs() < 1e-5);
}

// AC: MP-03.3
#[test]
fn a_clip_of_two_frames_that_is_not_cyclic_is_a_straight_line() {
    let body = standin();
    let motion = Motion {
        position: &|t| DVec3::new(0.0, PELVIS_Y, 2.0 * t),
        ..Motion::still(10.0, 2)
    };
    let sampler = ClipSampler::new(&clip(&body, &motion), &body).expect("a fitting clip");
    assert!((sampler.duration() - 0.1).abs() < 1e-12);
    let pose = sampler.sample(0.05).expect("inside the clip");
    assert!((pose.root.position[2] - 0.1).abs() < 1e-6);
    assert!((pose.root.velocity[2] - 2.0).abs() < 1e-5);
    assert!(sampler.sample(0.1).is_some());
    assert!(sampler.sample(0.1 + 2e-6).is_none());
}

fn cyclic_walking() -> ClipSampler {
    let body = standin();
    let motion = Motion {
        cyclic: true,
        position: &|t| DVec3::new(0.0, PELVIS_Y, 1.5 * t),
        ..Motion::still(30.0, 31)
    };
    ClipSampler::new(&clip(&body, &motion), &body).expect("a fitting clip")
}

// AC: MP-03.3
#[test]
fn infinite_times_have_no_pose_in_any_clip() {
    for sampler in [walking().0, cyclic_walking()] {
        assert!(sampler.sample(f64::INFINITY).is_none());
        assert!(sampler.sample(f64::NEG_INFINITY).is_none());
    }
}

// AC: MP-03.3
#[test]
fn holding_at_infinity_gives_the_nearest_end_at_rest() {
    for sampler in [walking().0, cyclic_walking()] {
        let last = sampler.sample_held(f64::INFINITY);
        assert!(at_rest(&last));
        assert!((last.root.position[2] - 1.5).abs() < 1e-5);
        assert!(last.root.position.iter().all(|x| x.is_finite()));
        let first = sampler.sample_held(f64::NEG_INFINITY);
        assert!(at_rest(&first));
        assert!(first.root.position[2].abs() < 1e-6);
    }
}
