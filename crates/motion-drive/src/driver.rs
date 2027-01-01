//! What drives the doll in a step: the motor targets, the helper and the shoves together.

use motion_clips::part_states;
use motion_formats::body::Body;
use motion_formats::episode::{HelperWrench, PartState};
use motion_formats::ground::Ground;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::{Pose as StartPose, Scene};
use motion_sim::{Controls, NO_HELPER};

use crate::error::DriveError;
use crate::helper;
use crate::shoves::Shoves;
use crate::stage::Stage;
use crate::track::Track;

/// Drives the body of a stage step by step. It holds no state of the run, so the controls of a step
/// depend on nothing but its number and the states at its start.
#[derive(Debug, Clone)]
pub struct Driver {
    scene: Scene,
    body: Body,
    track: Track,
    shoves: Shoves,
    /// The index of the pelvis, in body order.
    pelvis: usize,
    /// The length of a step, in s.
    step_seconds: f64,
}

impl Driver {
    /// The driver of `stage` in a world that runs with `settings`.
    ///
    /// # Errors
    /// [`DriveError::Simulation`] for settings that break a rule, and those of [`Track::new`] and
    /// [`Shoves::new`].
    pub fn new(stage: &Stage, settings: &PhysicsSettings) -> Result<Self, DriveError> {
        settings
            .validate()
            .map_err(|source| DriveError::Simulation {
                scene: stage.scene.name.clone(),
                source: source.into(),
            })?;
        let step_seconds = 1.0 / f64::from(settings.steps_per_second);
        let pelvis = stage.body.pelvis().ok_or_else(|| DriveError::NoPelvis {
            body: stage.body.name.clone(),
        })?;
        Ok(Self {
            scene: stage.scene.clone(),
            body: stage.body.clone(),
            track: Track::new(stage, step_seconds)?,
            shoves: Shoves::new(&stage.scene, &stage.body)?,
            pelvis,
            step_seconds,
        })
    }

    /// The scene the driver plays.
    #[must_use]
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// What the doll should be doing at any time.
    #[must_use]
    pub fn track(&self) -> &Track {
        &self.track
    }

    /// The episode time at the end of `step`, in s: that of its targets and of the pose it is
    /// compared with.
    #[must_use]
    pub fn end_of(&self, step: u32) -> f64 {
        (f64::from(step) + 1.0) * self.step_seconds
    }

    /// The states the world starts with: with the pose `Clip` those of the track at time 0, raised
    /// by the `height` of a bumpy ground. `None` with the pose `Rest`, which the world makes
    /// itself.
    ///
    /// Only the start is raised; the track stays level.
    ///
    /// # Errors
    /// [`DriveError::Track`] for a body that is not one tree below its pelvis.
    pub fn start(&self) -> Result<Option<Vec<PartState>>, DriveError> {
        if self.scene.start.pose == StartPose::Rest {
            return Ok(None);
        }
        let raise = match self.scene.ground {
            Ground::Flat { .. } => 0.0,
            Ground::Bumpy { height, .. } => height,
        };
        let states = part_states(&self.body, &self.track.pose_held(0.0)).map_err(|source| {
            DriveError::Track {
                scene: self.scene.name.clone(),
                source,
            }
        })?;
        let raised = states.into_iter().map(|state| {
            let [x, y, z] = state.position;
            PartState {
                position: [x, y + raise, z],
                ..state
            }
        });
        Ok(Some(raised.collect()))
    }

    /// Fills `controls` for `step` from `states`, those of every part at its start. Whatever
    /// `controls` held before is dropped.
    ///
    /// The targets are the track at the end of the step; the helper answers to the track at its
    /// start. Without a helper in the scene, or without a state of the pelvis, the wrench is zero.
    pub fn drive(&self, step: u32, states: &[PartState], controls: &mut Controls) {
        controls.targets = self.track.pose_held(self.end_of(step)).targets(&self.body);
        controls.helper = self.wrench(step, states);
        controls.pushes.clear();
        controls.pushes.extend(self.shoves.in_step(step));
    }

    fn wrench(&self, step: u32, states: &[PartState]) -> HelperWrench {
        let (Some(settings), Some(pelvis)) = (&self.scene.helper, states.get(self.pelvis)) else {
            return NO_HELPER;
        };
        let start = f64::from(step) * self.step_seconds;
        helper::wrench(settings, &self.track.pose_held(start).root, pelvis)
    }
}
