//! The track of one clip: the walk as a placed clip, and a scene without clips.

use std::sync::Arc;

use motion_clips::{PlacedClip, part_states};
use motion_drive::{Stage, Track};
use motion_formats::clip::Clip;
use motion_formats::scene::{Pose as StartPose, Scene};

use crate::synthetic::{Data, PELVIS_Y, WALK_FILE, human, punch, root, walk, walk_scene};

const STEP: f64 = 1.0 / 60.0;

/// Whether two arrays of numbers agree within a tolerance.
fn close<const N: usize>(a: [f32; N], b: [f32; N]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-6)
}

fn stage_of(scene: Scene, clip: &Clip) -> Stage {
    let data = Data::holding(&[(WALK_FILE, clip)]);
    Stage::of_scene(scene, &root(), data.path()).expect("a stage")
}

fn with_placement(from: Option<f32>, yaw: f32) -> Scene {
    let mut scene = walk_scene();
    scene.start.yaw = yaw;
    scene.start.position = [1.0, -2.0];
    if let Some(clip) = scene.clips.as_mut().and_then(|c| c.first_mut()) {
        clip.from = from;
    }
    scene
}

// AC: MP-08.1
#[test]
fn the_track_of_one_clip_is_the_placed_clip() {
    for (yaw, from) in [(0.0, None), (1.1, None), (0.0, Some(0.3)), (1.1, Some(0.3))] {
        let scene = with_placement(from, yaw);
        let stage = stage_of(scene.clone(), &walk(&human()));
        let track = Track::new(&stage, STEP).expect("a track");
        let placed =
            PlacedClip::first(Arc::clone(&stage.clips[0].sampler), &scene, STEP).expect("placed");
        for t in [0.0, 0.5, 3.7, 29.9] {
            assert_eq!(
                track.pose(t),
                placed.sample(t),
                "yaw {yaw}, from {from:?}, t {t}"
            );
            assert_eq!(track.pose_held(t), placed.sample_held(t));
        }
    }
}

#[test]
fn past_the_end_the_pose_is_held_at_rest_and_there_is_no_reference_pose() {
    let body = human();
    let stage = stage_of(walk_scene(), &punch(&body));
    let track = Track::new(&stage, STEP).expect("a track");
    assert!(track.pose(0.5).is_some());
    assert!(track.pose(1.5).is_none());
    let held = track.pose_held(1.5);
    let last = track.pose_held(1.2);
    assert_eq!(held.joints.len(), body.joints.len());
    assert!(close(held.root.position, last.root.position));
    assert!(close(held.root.velocity, [0.0; 3]));
    assert!(close(held.root.angular_velocity, [0.0; 3]));
    assert!(
        held.joints
            .iter()
            .all(|j| close(j.angular_velocity, [0.0; 3]))
    );
}

#[test]
fn without_clips_the_pose_is_the_rest_pose_above_the_start() {
    let body = human();
    let mut scene = walk_scene();
    scene.clips = None;
    scene.start.pose = StartPose::Rest;
    scene.start.position = [1.0, -2.0];
    scene.start.yaw = 0.7;
    let stage = stage_of(scene, &walk(&body));
    assert!(stage.clips.is_empty());
    let track = Track::new(&stage, STEP).expect("a track");
    assert!(track.pose(0.0).is_none());
    let held = track.pose_held(5.0);
    assert!(
        held.joints
            .iter()
            .all(|j| close(j.rotation, [0.0, 0.0, 0.0, 1.0]))
    );
    assert!(
        held.joints
            .iter()
            .all(|j| close(j.angular_velocity, [0.0; 3]))
    );
    assert!(close(held.root.velocity, [0.0; 3]));
    assert!(close(held.root.angular_velocity, [0.0; 3]));
    assert!(close(held.root.position, [1.0, 0.97, -2.0]));
    let half = 0.35_f32;
    let expected = [0.0, half.sin(), 0.0, half.cos()];
    for (got, want) in held.root.rotation.iter().zip(expected) {
        assert!((got - want).abs() < 1e-6, "{:?}", held.root.rotation);
    }
    assert!(
        held.targets(&body)
            .iter()
            .all(|t| t.angle == 0.0 && t.velocity == 0.0)
    );
}

#[test]
fn the_synthetic_walk_moves_1_2_m_in_a_cycle_at_the_height_of_the_doll() {
    let stage = stage_of(walk_scene(), &walk(&human()));
    let track = Track::new(&stage, STEP).expect("a track");
    let start = track.pose(0.0).expect("a pose");
    let end = track.pose(1.0).expect("a pose");
    assert!((end.root.position[2] - start.root.position[2] - 1.2).abs() < 1e-4);
    for k in 0..60 {
        let y = track
            .pose(f64::from(k) / 60.0)
            .expect("a pose")
            .root
            .position[1];
        assert!((f64::from(y) - PELVIS_Y).abs() <= 0.02 + 1e-6);
    }
}

#[test]
fn the_synthetic_punch_has_its_tip_fastest_at_0_6_s_at_5_to_9_m_per_s() {
    let body = human();
    let stage = stage_of(walk_scene(), &punch(&body));
    let track = Track::new(&stage, STEP).expect("a track");
    let hand = body.part_index("right_hand").expect("a hand");
    let pelvis = body.pelvis().expect("a pelvis");
    let shoulder = body
        .parent_joint("right_upper_arm")
        .expect("a shoulder")
        .anchor;
    let speeds: Vec<(f64, f64, f64)> = (0..=100)
        .map(|k| {
            let t = f64::from(k) * 0.01;
            let pose = track.pose(t).expect("a pose");
            let parts = part_states(&body, &pose).expect("part states");
            let v = |i: usize| parts[i].velocity.map(f64::from);
            let relative: Vec<f64> = (0..3).map(|a| v(hand)[a] - v(pelvis)[a]).collect();
            let speed = relative.iter().map(|x| x * x).sum::<f64>().sqrt();
            let reach: Vec<f64> = (0..3)
                .map(|a| f64::from(parts[hand].position[a] - shoulder[a]))
                .collect();
            let outward = relative.iter().zip(&reach).map(|(a, b)| a * b).sum::<f64>();
            (t, speed, outward)
        })
        .collect();
    let (time, speed, outward) = speeds
        .iter()
        .copied()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("samples");
    assert!((time - 0.6).abs() <= 0.05, "fastest at {time} s");
    assert!((5.0..=9.0).contains(&speed), "peak {speed} m/s");
    assert!(outward > 0.0, "the hand moves away from the shoulder");
    let z = track.pose(0.7).expect("a pose");
    let early = track.pose(0.5).expect("a pose");
    let (z1, z0) = (
        part_states(&body, &z).expect("states")[hand].position[2],
        part_states(&body, &early).expect("states")[hand].position[2],
    );
    assert!(z1 > z0 + 0.2, "the hand moves forward: {z0} to {z1}");
}
