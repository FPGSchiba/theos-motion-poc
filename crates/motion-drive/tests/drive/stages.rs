//! Stages built in memory, for the tests of clips over each other: any body, any clips.

use std::sync::Arc;

use glam::DQuat;
use motion_clips::ClipSampler;
use motion_clips::rotation::{array, quat};
use motion_drive::{LoadedClip, Stage, Track};
use motion_formats::body::Body;
use motion_formats::clip::Clip;
use motion_formats::scene::{Hold, SceneClip};

use crate::synthetic::{punch, walk, walk_scene};

/// The length of a physics step, in s.
pub const STEP: f64 = 1.0 / 60.0;
/// The step the punch starts at, unless a test says otherwise: 2.0 s.
pub const PUNCH_AT: u32 = 120;

/// The time of the targets of `step`: its end.
pub fn time(step: u32) -> f64 {
    f64::from(step + 1) * STEP
}

/// A clip and when it plays, as a scene writes it.
pub struct Played {
    pub clip: Clip,
    pub file: String,
    pub start_step: u32,
    pub from: Option<f32>,
    pub hold: Option<Hold>,
}

/// `clip` from its start, from `start_step` on.
pub fn played(clip: &Clip, start_step: u32) -> Played {
    Played {
        clip: clip.clone(),
        file: "clips/synthetic.clip.json".to_owned(),
        start_step,
        from: None,
        hold: None,
    }
}

/// The sampler of `clip` for `body`.
pub fn sampler(body: &Body, clip: &Clip) -> ClipSampler {
    ClipSampler::new(clip, body).expect("a clip for the body")
}

/// The scene of the synthetic walk with other clips, turned by `yaw`, on any `body`.
pub fn stage_of(body: &Body, yaw: f32, clips: &[Played]) -> Stage {
    let mut scene = walk_scene();
    scene.start.yaw = yaw;
    scene.clips = Some(
        clips
            .iter()
            .map(|c| SceneClip {
                file: c.file.clone(),
                start_step: c.start_step,
                from: c.from,
                hold: c.hold,
            })
            .collect(),
    );
    Stage {
        scene,
        body: body.clone(),
        clips: clips
            .iter()
            .map(|c| LoadedClip {
                sampler: Arc::new(sampler(body, &c.clip)),
                sha256: String::new(),
            })
            .collect(),
    }
}

/// The track of `stage` at 60 steps/s.
pub fn track_of(stage: &Stage) -> Track {
    Track::new(stage, STEP).expect("a track")
}

/// The synthetic punch over the synthetic walk, from `PUNCH_AT` on.
pub fn punch_over_walk(body: &Body, yaw: f32) -> Track {
    let clips = [played(&walk(body), 0), played(&punch(body), PUNCH_AT)];
    track_of(&stage_of(body, yaw, &clips))
}

/// `clip` with its pelvis turned by `turn` in the world, on the same path.
pub fn rotated(clip: &Clip, turn: DQuat) -> Clip {
    let mut clip = clip.clone();
    for q in &mut clip.root.rotations {
        *q = array(turn * quat(*q));
    }
    clip
}

/// `clip` cut to its first `frames` frames.
pub fn cut(clip: &Clip, frames: usize) -> Clip {
    let mut clip = clip.clone();
    clip.root.positions.truncate(frames);
    clip.root.rotations.truncate(frames);
    for track in &mut clip.joints {
        track.rotations.truncate(frames);
    }
    clip
}

/// The place of the joint above `part` in `body.joints`.
pub fn joint(body: &Body, part: &str) -> usize {
    body.joints
        .iter()
        .position(|joint| joint.child == part)
        .expect("a joint")
}
