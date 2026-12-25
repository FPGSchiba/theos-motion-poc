//! Placing the first clip of a scene: time, yaw and the sideways move. Synthetic clips on the
//! stand-in body; no network, no motion data.

#![cfg(test)]

#[path = "sampler/common.rs"]
#[expect(
    dead_code,
    reason = "the helpers are shared with the sampler tests, which use more of them"
)]
mod common;

use std::f64::consts::PI;
use std::sync::Arc;

use glam::DVec3;
use motion_clips::rotation::{about_y, angle, quat, vec3, yaw};
use motion_clips::{ClipError, ClipSampler, PlacedClip};
use motion_formats::scene::{self, Scene};

use common::{Motion, PELVIS_Y, clip, standin, wobble};

const STEP: f64 = 1.0 / 60.0;

/// A scene with `clips` (RON), starting above `position` turned by `yaw`.
fn scene_with(position: (f64, f64), yaw: f64, clips: &str) -> Scene {
    let pose = if clips.contains("file") {
        "Clip"
    } else {
        "Rest"
    };
    let text = format!(
        "(format: \"scene\", version: 2, name: \"t\", body: \"b.body.ron\", \
         ground: Flat(friction: 0.8), \
         start: (position: ({}, {}), yaw: {yaw}, pose: {pose}), {clips} seed: 1, steps: 600)",
        position.0, position.1
    );
    scene::load(&text).expect("a valid scene")
}

/// The same scene with its first clip starting at `step`, which `validate` would refuse.
fn starting_at(mut scene: Scene, step: u32) -> Scene {
    if let Some(clip) = scene.clips.as_mut().and_then(|c| c.first_mut()) {
        clip.start_step = step;
    }
    scene
}

fn one_clip(from: Option<f64>) -> String {
    let from = from.map_or(String::new(), |f| format!(", from: {f}"));
    format!("clips: [(file: \"w.clip.json\", start_step: 0{from})],")
}

/// A walk along +Z with a side wobble, a heading of 0.4 rad and a wobbling thigh; 2 s.
fn walk(cyclic: bool) -> Arc<ClipSampler> {
    let body = standin();
    let motion = Motion {
        cyclic,
        tracked: &["left_thigh"],
        position: &|t| DVec3::new(0.1 * (3.0 * t).sin(), PELVIS_Y, 1.5 * t),
        root: &|_| about_y(0.4),
        joint: &|_, t| wobble(t, [0.5, 0.2, 0.3], [PI, 2.0 * PI, PI]),
        ..Motion::still(30.0, 61)
    };
    Arc::new(ClipSampler::new(&clip(&body, &motion), &body).expect("a fitting clip"))
}

fn placed(from: Option<f64>, yaw: f64) -> PlacedClip {
    let scene = scene_with((0.5, -1.0), yaw, &one_clip(from));
    PlacedClip::first(walk(false), &scene, STEP).expect("a placed clip")
}

// AC: MP-03.3
#[test]
fn the_pelvis_starts_above_the_position() {
    let (sampler, from, yaw) = (walk(false), 0.3, 1.0);
    let unplaced = sampler.sample_exact(from).expect("a pose");
    let pose = placed(Some(from), yaw).sample(0.0).expect("a pose");
    assert!((f64::from(pose.root.position[0]) - 0.5).abs() < 1e-6);
    assert!((f64::from(pose.root.position[2]) + 1.0).abs() < 1e-6);
    assert!((f64::from(pose.root.position[1]) - unplaced.root.position.y).abs() < 1e-6);
}

// AC: MP-03.3
#[test]
fn the_path_is_turned_by_the_yaw() {
    let (sampler, from, turn) = (walk(false), 0.3, 1.0);
    let clip = placed(Some(from), turn);
    let start = vec3(clip.sample(0.0).expect("a pose").root.position);
    for t in [0.2, 0.7, 1.2] {
        let here = vec3(clip.sample(t).expect("a pose").root.position);
        let a = sampler.sample_exact(from).expect("a pose").root.position;
        let b = sampler
            .sample_exact(from + t)
            .expect("a pose")
            .root
            .position;
        let expected = about_y(turn) * (b - a);
        assert!((here - start - expected).length() < 1e-5, "t {t}");
    }
    // Walking along +Z is walking along (sin yaw, 0, cos yaw), more or less.
    let end = vec3(clip.sample(1.0).expect("a pose").root.position);
    let direction = (end - start).normalize();
    let wanted = DVec3::new(libm::sin(turn), 0.0, libm::cos(turn));
    assert!(direction.dot(wanted) > 0.98, "{direction}");
}

// AC: MP-03.3
#[test]
fn the_heading_of_the_clip_stays() {
    let pose = placed(None, 1.0).sample(0.5).expect("a pose");
    let turned = yaw(quat(pose.root.rotation));
    assert!((turned - 1.4).abs() < 1e-5, "{turned}");
}

// AC: MP-03.3
#[test]
fn velocities_are_turned_too() {
    let (sampler, from, turn) = (walk(false), 0.3, 1.0);
    let t = 0.6;
    let unplaced = sampler.sample_exact(from + t).expect("a pose");
    let pose = placed(Some(from), turn).sample(t).expect("a pose");
    let rotation = about_y(turn);
    assert!((vec3(pose.root.velocity) - rotation * unplaced.root.velocity).length() < 1e-5);
    assert!(
        (vec3(pose.root.angular_velocity) - rotation * unplaced.root.angular_velocity).length()
            < 1e-5
    );
    assert!(angle(quat(pose.root.rotation).inverse() * (rotation * unplaced.root.rotation)) < 1e-6);
    for (got, own) in pose.joints.iter().zip(&unplaced.joints) {
        assert!((vec3(got.angular_velocity) - own.angular_velocity).length() < 1e-5);
        assert!(angle(quat(got.rotation).inverse() * own.rotation) < 1e-6);
    }
}

// AC: MP-03.3
#[test]
fn without_a_turn_only_the_place_changes() {
    let clip = placed(None, 0.0);
    let unplaced = walk(false).sample_exact(0.5).expect("a pose");
    let pose = clip.sample(0.5).expect("a pose");
    let moved = vec3(pose.root.position) - unplaced.root.position;
    assert!((moved - DVec3::new(0.5, 0.0, -1.0)).length() < 1e-5);
    assert!((vec3(pose.root.velocity) - unplaced.root.velocity).length() < 1e-6);
}

// AC: MP-03.3
#[test]
fn time_follows_the_start_step() {
    let scene = starting_at(scene_with((0.0, 0.0), 0.0, &one_clip(Some(0.2))), 30);
    let clip = PlacedClip::first(walk(false), &scene, STEP).expect("a placed clip");
    let sampler = walk(false);
    assert!(
        clip.sample(0.5 - 1e-3).is_some(),
        "from is not 0, so earlier times exist"
    );
    let at = |t: f64| clip.sample(t).expect("a pose").root.position[2];
    let own = |t: f64| sampler.sample_exact(t).expect("a pose").root.position.z;
    // The clip's z at 0.5 s of the episode is its z at `from`, moved so it starts at 0.
    assert!(at(0.5).abs() < 1e-6);
    assert!((f64::from(at(1.5)) - (own(1.2) - own(0.2))).abs() < 1e-5);
}

// AC: MP-03.3
#[test]
fn before_the_clip_starts_there_is_no_pose_when_from_is_0() {
    let scene = starting_at(scene_with((0.0, 0.0), 0.0, &one_clip(None)), 30);
    let clip = PlacedClip::first(walk(false), &scene, STEP).expect("a placed clip");
    assert!(clip.sample(0.4).is_none());
    assert!(clip.sample(0.5).is_some());
    let held = clip.sample_held(0.4);
    assert!(held.root.velocity.iter().all(|v| *v == 0.0));
    assert!(held.root.position[2].abs() < 1e-6);
}

// AC: MP-03.3
#[test]
fn a_clip_that_is_not_cyclic_ends_in_the_episode() {
    let clip = placed(Some(0.5), 0.3);
    assert!(clip.sample(1.5).is_some());
    assert!(clip.sample(1.5 + 1e-3).is_none());
    let held = clip.sample_held(5.0);
    assert!(held.root.velocity.iter().all(|v| *v == 0.0));
    assert_eq!(
        held.root.position,
        clip.sample_held(1.5 + 1e-3).root.position
    );
}

// AC: MP-03.3
#[test]
fn a_cyclic_clip_plays_on_and_a_late_start_is_fine() {
    let scene = scene_with((0.0, 0.0), 0.5, &one_clip(Some(7.3)));
    let clip = PlacedClip::first(walk(true), &scene, STEP).expect("a placed clip");
    assert!(clip.sample(0.0).is_some());
    assert!(clip.sample(1000.0).is_some());
    let start = vec3(clip.sample(0.0).expect("a pose").root.position);
    assert!(start.x.abs() < 1e-5 && start.z.abs() < 1e-5);
}

// AC: MP-03.3
#[test]
fn from_at_the_end_or_past_it_is_an_error_for_a_one_shot_clip() {
    let sampler = walk(false);
    let duration = sampler.duration();
    for from in [duration, duration + 0.5, 100.0] {
        let scene = scene_with((0.0, 0.0), 0.0, &one_clip(Some(from)));
        match PlacedClip::first(Arc::clone(&sampler), &scene, STEP) {
            Err(ClipError::StartsPastEnd {
                from: f,
                duration: d,
            }) => {
                assert!((f - from).abs() < 1e-5 && (d - duration).abs() < 1e-12);
            }
            other => panic!("from {from}: {other:?}"),
        }
    }
    let scene = scene_with((0.0, 0.0), 0.0, &one_clip(Some(duration - 0.01)));
    assert!(PlacedClip::first(sampler, &scene, STEP).is_ok());
}

/// A one-shot clip of `frames` frames at `rate`, for the end-of-clip tests.
fn one_shot(rate: f32, frames: usize) -> Arc<ClipSampler> {
    let body = standin();
    let motion = Motion::still(rate, frames);
    Arc::new(ClipSampler::new(&clip(&body, &motion), &body).expect("a fitting clip"))
}

// AC: MP-03.3
#[test]
fn from_at_the_end_is_refused_also_when_its_f32_rounds_down() {
    // (rate, frames, written end): the f32 of the end is below the end of the clip in f64.
    let cases = [
        (30.0, 28, "0.9"),
        (30.0, 22, "0.7"),
        (120.0, 85, "0.7"),
        (60.0, 85, "1.4"),
        (30.0, 601, "20.0"),
    ];
    for (rate, frames, end) in cases {
        let sampler = one_shot(rate, frames);
        let scene = scene_with(
            (0.0, 0.0),
            0.0,
            &format!("clips: [(file: \"w.clip.json\", start_step: 0, from: {end})],"),
        );
        let result = PlacedClip::first(Arc::clone(&sampler), &scene, STEP);
        assert!(
            matches!(result, Err(ClipError::StartsPastEnd { .. })),
            "{rate} Hz, {frames} frames, from {end}: {result:?}"
        );
        let before = sampler.duration() - 1.0 / f64::from(rate);
        let scene = scene_with((0.0, 0.0), 0.0, &one_clip(Some(before)));
        assert!(PlacedClip::first(sampler, &scene, STEP).is_ok(), "{end}");
    }
}

// AC: MP-03.3
#[test]
fn a_scene_without_clips_is_no_clip() {
    for clips in ["", "clips: [],"] {
        let scene = scene_with((0.0, 0.0), 0.0, clips);
        assert!(matches!(
            PlacedClip::first(walk(false), &scene, STEP),
            Err(ClipError::NoClip)
        ));
    }
}

// AC: MP-03.3
#[test]
fn a_step_that_is_not_positive_and_finite_is_a_rate_error() {
    let scene = scene_with((0.0, 0.0), 0.0, &one_clip(None));
    for step in [0.0, -STEP, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            matches!(
                PlacedClip::first(walk(false), &scene, step),
                Err(ClipError::Rate)
            ),
            "step {step}"
        );
    }
}

// AC: MP-03.3
#[test]
fn nan_times_have_no_pose() {
    let clip = placed(None, 0.2);
    assert!(clip.sample(f64::NAN).is_none());
    assert!(clip.sample(f64::INFINITY).is_none());
    assert!(clip.sample(-1.0).is_none());
}

// AC: MP-08.2
#[test]
fn the_exact_pose_narrows_to_the_pose() {
    let clip = placed(Some(0.3), 1.0);
    for t in [0.0, 0.4, 1.1] {
        let exact = clip.sample_exact(t).expect("a pose");
        assert_eq!(
            Some(motion_clips::Pose::from(&exact)),
            clip.sample(t),
            "t {t}"
        );
    }
}

// AC: MP-08.2
#[test]
fn the_exact_pose_is_none_past_the_end_and_held_at_rest() {
    let clip = placed(None, 1.0);
    assert!(clip.sample_exact(50.0).is_none());
    let held = clip.sample_held_exact(50.0);
    assert!(held.root.velocity.length() < 1e-12);
    assert!(held.root.angular_velocity.length() < 1e-12);
    assert!(
        held.joints
            .iter()
            .all(|j| j.angular_velocity.length() < 1e-12)
    );
    assert_eq!(motion_clips::Pose::from(&held), clip.sample_held(50.0));
}
