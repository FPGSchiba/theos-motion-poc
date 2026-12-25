//! The later clips of a scene, laid over the base (`docs/contracts/scene.md`, "A clip over
//! another").

use std::collections::HashSet;
use std::iter::successors;
use std::sync::Arc;

use glam::DQuat;
use motion_clips::rotation::about_y;
use motion_clips::{ClipSampler, ExactPose};
use motion_formats::body::{Body, Joint, Role};
use motion_formats::scene::SceneClip;

use super::blend::{BLEND_SECONDS, slerp, weight, within_limits};
use crate::clips::LoadedClip;
use crate::error::DriveError;
use crate::stage::Stage;

/// The shortest time a later clip may play, in s: its two blends.
const SHORTEST: f64 = 2.0 * BLEND_SECONDS;

/// How far past an end a time still counts, in s, as in the sampler: a sum of steps is not exactly
/// the end of a clip, and `from` is an `f32` in the scene. The attempts of a sweep use it too.
pub(crate) const TOLERANCE: f64 = 1e-6;

/// When a later clip plays, in episode time (s); it has its full weight from `full_from` to
/// `full_to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerTimes {
    /// When the clip starts to play.
    pub start: f64,
    /// When it has reached its full weight.
    pub full_from: f64,
    /// When it starts to give its weight back.
    pub full_to: f64,
    /// When it ends.
    pub end: f64,
}

/// What a later clip does with a joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JointRule {
    /// A leg joint: it stays with the base.
    Leg,
    /// A joint from the pelvis to the upper body: it is aimed as in the clip.
    Aimed,
    /// Any other joint: it takes the clip's rotation.
    Free,
}

/// A later clip and when it plays.
#[derive(Debug, Clone)]
struct Layer {
    sampler: Arc<ClipSampler>,
    /// Where in the clip it starts, in s.
    from: f64,
    /// The episode time it starts at, in s.
    start: f64,
    /// How long it plays, in s.
    length: f64,
}

/// The later clips of a scene and the joints they move.
#[derive(Debug, Clone)]
pub(super) struct Layers {
    clips: Vec<Layer>,
    /// The joints of the body, each with what a later clip does with it.
    joints: Vec<(Joint, JointRule)>,
    /// The turn by the scene's `yaw`.
    turn: DQuat,
}

impl Layers {
    /// The later clips of `stage`; `step_seconds` is the length of a physics step.
    ///
    /// # Errors
    /// [`DriveError::LayerCyclic`] and [`DriveError::LayerShort`] for a clip that cannot be laid
    /// over another.
    pub(super) fn new(stage: &Stage, step_seconds: f64) -> Result<Self, DriveError> {
        let clips = stage
            .scene
            .clips
            .iter()
            .flatten()
            .zip(&stage.clips)
            .skip(1)
            .map(|(entry, clip)| Layer::new(entry, clip, step_seconds))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            clips,
            joints: classified_joints(&stage.body),
            turn: about_y(f64::from(stage.scene.start.yaw)),
        })
    }

    /// When each later clip plays, in the order of the scene.
    pub(super) fn times(&self) -> Vec<LayerTimes> {
        self.clips.iter().map(Layer::times).collect()
    }

    /// Whether a later clip plays at the episode time `seconds`.
    pub(super) fn play_at(&self, seconds: f64) -> bool {
        self.clips
            .iter()
            .any(|layer| layer.elapsed(seconds).is_some())
    }

    /// The joints a later clip moves, by their place in `body.joints`.
    pub(super) fn moved_joints(&self) -> impl Iterator<Item = (usize, &Joint)> {
        self.joints
            .iter()
            .enumerate()
            .filter(|(_, (_, rule))| *rule != JointRule::Leg)
            .map(|(index, (joint, _))| (index, joint))
    }

    /// The joint rotations at `seconds`: those of `base`, the base at that time, with every clip
    /// that plays laid over them in turn.
    pub(super) fn rotations_over(&self, base: &ExactPose, seconds: f64) -> Vec<DQuat> {
        let under = base.joints.iter().map(|joint| joint.rotation).collect();
        self.clips
            .iter()
            .fold(under, |under, layer| match layer.elapsed(seconds) {
                Some(elapsed) => self.lay(layer, elapsed, base, &under),
                None => under,
            })
    }

    /// The rotations `under` with `layer`, `elapsed` s after its start, laid over them.
    fn lay(&self, layer: &Layer, elapsed: f64, base: &ExactPose, under: &[DQuat]) -> Vec<DQuat> {
        let clip = layer.sampler.sample_held_exact(layer.from + elapsed);
        let w = weight(elapsed, layer.length);
        // From the base's pelvis to that of the clip, turned by the scene's yaw.
        let aim = base.root.rotation.inverse() * self.turn * clip.root.rotation;
        self.joints
            .iter()
            .zip(under.iter().zip(&clip.joints))
            .map(|((joint, rule), (&under, over))| match rule {
                JointRule::Leg => under,
                JointRule::Aimed => slerp(under, within_limits(aim * over.rotation, joint), w),
                JointRule::Free => slerp(under, over.rotation, w),
            })
            .collect()
    }
}

impl Layer {
    fn new(entry: &SceneClip, clip: &LoadedClip, step_seconds: f64) -> Result<Self, DriveError> {
        if clip.sampler.is_cyclic() {
            return Err(DriveError::LayerCyclic {
                file: entry.file.clone(),
            });
        }
        let from = entry.from.map_or(0.0, f64::from);
        let length = clip.sampler.duration() - from;
        if length < SHORTEST - TOLERANCE {
            return Err(DriveError::LayerShort {
                file: entry.file.clone(),
                from,
                duration: clip.sampler.duration(),
                shortest: SHORTEST,
            });
        }
        Ok(Self {
            sampler: Arc::clone(&clip.sampler),
            from,
            start: f64::from(entry.start_step) * step_seconds,
            length,
        })
    }

    /// The time since the start of the clip, in s; `None` while it does not play.
    fn elapsed(&self, seconds: f64) -> Option<f64> {
        let elapsed = seconds - self.start;
        (-TOLERANCE..=self.length + TOLERANCE)
            .contains(&elapsed)
            .then(|| elapsed.clamp(0.0, self.length))
    }

    fn times(&self) -> LayerTimes {
        let end = self.start + self.length;
        LayerTimes {
            start: self.start,
            full_from: self.start + BLEND_SECONDS,
            full_to: end - BLEND_SECONDS,
            end,
        }
    }
}

/// The joints of `body` with what a later clip does with them. A leg joint is one on the way from
/// a part with the role `Foot` up to the pelvis.
fn classified_joints(body: &Body) -> Vec<(Joint, JointRule)> {
    let is_foot = |roles: &Option<Vec<Role>>| roles.iter().flatten().any(|r| *r == Role::Foot);
    let legs: HashSet<&str> = body
        .parts
        .iter()
        .filter(|part| is_foot(&part.roles))
        .flat_map(|foot| {
            successors(body.parent_joint(&foot.name), |joint| {
                body.parent_joint(&joint.parent)
            })
        })
        .map(|joint| joint.child.as_str())
        .collect();
    let pelvis = body.pelvis().map(|index| body.parts[index].name.as_str());
    body.joints
        .iter()
        .map(|joint| {
            let rule = if legs.contains(joint.child.as_str()) {
                JointRule::Leg
            } else if pelvis == Some(joint.parent.as_str()) {
                JointRule::Aimed
            } else {
                JointRule::Free
            };
            (joint.clone(), rule)
        })
        .collect()
}
