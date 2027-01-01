//! The stage of an episode on flat ground: the walk with the punches laid over it. Training and the
//! strikes of R4 build theirs here.

use motion_drive::{LoadedClip, Stage};
use motion_formats::body::Body;
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::ground::Ground;
use motion_formats::scene::{HelperSettings, Pose, Scene, SceneClip, Start};
use rand_chacha::ChaCha8Rng;

use super::schedule::{self, Planned, Punch};
use super::settings::Settings;
use crate::Range;
use crate::numbers::narrow;
use crate::tracking::reference::centred;

/// The clips of a run and what its settings say of them.
#[derive(Clone, Copy)]
pub(super) struct Clips<'a> {
    pub(super) settings: &'a Settings,
    pub(super) walk: &'a LoadedClip,
    pub(super) punch: &'a LoadedClip,
}

/// What differs from episode to episode, besides the body.
pub(super) struct Plan<'a> {
    pub(super) name: String,
    pub(super) friction: f32,
    /// The time in the walk at which the episode begins, in s.
    pub(super) from: f32,
    pub(super) strikes: &'a [Planned],
    pub(super) helper: Option<HelperSettings>,
    pub(super) seed: u64,
    pub(super) steps: u32,
}

impl Clips<'_> {
    /// Draws the time in the walk at which an episode begins, in s.
    pub(super) fn draw_from(&self, rng: &mut ChaCha8Rng) -> f32 {
        narrow(Range::new(0.0, self.walk.sampler.duration()).draw(rng))
    }

    /// The stage of `plan` with `body`. The middle of the path walked is above the origin.
    pub(super) fn stage(&self, body: Body, plan: Plan<'_>, step_seconds: f64) -> Stage {
        let entries = self.entries(&plan);
        let mut clips = vec![self.walk.clone()];
        clips.resize(entries.len(), self.punch.clone());
        let seconds = f64::from(plan.steps) * step_seconds;
        let scene = Scene {
            format: FormatName::default(),
            version: FormatVersion::default(),
            name: plan.name,
            body: self.settings.body.clone(),
            ground: Ground::Flat {
                friction: plan.friction,
            },
            start: Start {
                position: centred(&self.walk.sampler, f64::from(plan.from), seconds),
                yaw: 0.0,
                pose: Pose::Clip,
            },
            clips: Some(entries),
            shoves: None,
            helper: plan.helper,
            seed: plan.seed,
            steps: plan.steps,
        };
        Stage { scene, body, clips }
    }

    /// The walk and the punches laid over it.
    fn entries(&self, plan: &Plan<'_>) -> Vec<SceneClip> {
        let punch = Punch {
            file: &self.settings.punch,
            hold_frame: self.settings.strike.hold_frame,
            peak_frame: self.settings.strike.peak_frame,
        };
        let mut entries = vec![SceneClip {
            file: self.settings.clip.clone(),
            start_step: 0,
            from: Some(plan.from),
            hold: None,
        }];
        entries.extend(schedule::layers(plan.strikes, &punch, plan.steps));
        entries
    }
}
