//! Placing the first clip of a scene: the time it plays at, the turn by `yaw` and the move that
//! puts the pelvis above the start (`docs/contracts/scene.md`, "The start").

use std::sync::Arc;

use glam::{DQuat, DVec3};
use motion_formats::scene::Scene;

use crate::error::ClipError;
use crate::pose::{ExactPose, ExactRoot, Pose};
use crate::rotation::{about_y, narrow};
use crate::sampler::{ClipSampler, END_TOLERANCE};

/// The first clip of a scene, laid in the scene: turned by the start's `yaw`, moved so that the
/// pelvis at `from` is above the start `position`, and played from `from` at its `start_step`.
/// The clip keeps this placement for the whole episode; its own heading is not removed.
#[derive(Debug, Clone)]
pub struct PlacedClip {
    sampler: Arc<ClipSampler>,
    /// Where in the clip it starts, in s.
    from: f64,
    /// The episode time it starts at, in s.
    start: f64,
    turn: DQuat,
    shift: DVec3,
}

impl PlacedClip {
    /// Places the first clip of `scene`; `step_seconds` is the length of a physics step.
    ///
    /// # Errors
    /// [`ClipError::NoClip`] for a scene without clips, [`ClipError::Rate`] for a step that is not
    /// a positive, finite number, and [`ClipError::StartsPastEnd`] for a `from` at or past the end
    /// of a clip that is not cyclic.
    pub fn first(
        sampler: Arc<ClipSampler>,
        scene: &Scene,
        step_seconds: f64,
    ) -> Result<Self, ClipError> {
        let clip = scene
            .clips
            .as_ref()
            .and_then(|clips| clips.first())
            .ok_or(ClipError::NoClip)?;
        if !(step_seconds.is_finite() && step_seconds > 0.0) {
            return Err(ClipError::Rate);
        }
        let from = clip.from.map_or(0.0, f64::from);
        let duration = sampler.duration();
        // `from` is an `f32` in the scene: at the end as an `f32`, or within the sampler's
        // tolerance of it, the clip has no pose to start from.
        let at_end =
            clip.from.is_some_and(|f| f >= narrow(duration)) || from >= duration - END_TOLERANCE;
        if !sampler.is_cyclic() && at_end {
            return Err(ClipError::StartsPastEnd { from, duration });
        }
        let turn = about_y(f64::from(scene.start.yaw));
        let pelvis = turn * sampler.sample_held_exact(from).root.position;
        let shift = DVec3::new(
            f64::from(scene.start.position[0]) - pelvis.x,
            0.0,
            f64::from(scene.start.position[1]) - pelvis.z,
        );
        Ok(Self {
            sampler,
            from,
            start: f64::from(clip.start_step) * step_seconds,
            turn,
            shift,
        })
    }

    /// The pose at the episode time `seconds`, `None` where the clip has none (see
    /// [`ClipSampler::sample`]).
    #[must_use]
    pub fn sample(&self, seconds: f64) -> Option<Pose> {
        self.sample_exact(seconds).map(|pose| Pose::from(&pose))
    }

    /// The pose at `seconds`, held at rest where [`PlacedClip::sample`] gives none.
    #[must_use]
    pub fn sample_held(&self, seconds: f64) -> Pose {
        Pose::from(&self.sample_held_exact(seconds))
    }

    /// [`PlacedClip::sample`] in `f64`.
    #[must_use]
    pub fn sample_exact(&self, seconds: f64) -> Option<ExactPose> {
        let pose = self.sampler.sample_exact(self.clip_time(seconds))?;
        Some(self.place(&pose))
    }

    /// [`PlacedClip::sample_held`] in `f64`: every velocity is 0 where the clip has no pose.
    #[must_use]
    pub fn sample_held_exact(&self, seconds: f64) -> ExactPose {
        let pose = self.sampler.sample_held_exact(self.clip_time(seconds));
        self.place(&pose)
    }

    fn clip_time(&self, seconds: f64) -> f64 {
        self.from + (seconds - self.start)
    }

    /// The root turned and moved; the joints are relative to their parents and stay.
    fn place(&self, pose: &ExactPose) -> ExactPose {
        let root = pose.root;
        ExactPose {
            root: ExactRoot {
                position: self.turn * root.position + self.shift,
                rotation: (self.turn * root.rotation).normalize(),
                velocity: self.turn * root.velocity,
                angular_velocity: self.turn * root.angular_velocity,
            },
            joints: pose.joints.clone(),
        }
    }
}
