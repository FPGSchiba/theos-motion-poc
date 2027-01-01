//! What the environments of a level share, and what a seed plays (spec §5.2).

use motion_drive::{Driver, LoadedClip, Stage};
use motion_formats::body::Body;
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::episode::{PartState, Step};
use motion_formats::ground::Ground;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::{Pose, Scene, SceneClip, Shove, Start};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::files::Files;
use super::layout::{LAYOUT_NAME, layout};
use super::levels::Level;
use super::settings::{CELL, Settings};
use crate::config::refuse;
use crate::numbers::narrow;
use crate::randomise::{self, BodyRanges};
use crate::shoves::{self, ShoveRanges};
use crate::tracking::reference::centred;
use crate::tracking::reward::{TERMS, Weighted};
use crate::tracking::settings::path;
use crate::tracking::{Drawn, Rules, Shared};
use crate::{Range, TaskError};

#[cfg(test)]
pub(super) use crate::tracking::EndRules;

/// What every environment of a level shares.
pub struct Task {
    shared: Shared,
    settings: Settings,
    clip: LoadedClip,
    level: Level,
    steps: u32,
}

impl Task {
    /// The task of `level`, from 1, with the files the settings name.
    ///
    /// # Errors
    /// [`TaskError::Settings`] for a level that is not in the list, an episode that is no whole
    /// number of steps, a clip that is not cyclic, or a ground the clip's path does not fit.
    pub fn new(settings: Settings, level: usize, files: Files) -> Result<Self, TaskError> {
        let physics = motion_sim::settings::standard();
        let steps = settings.episode_steps(physics.steps_per_second)?;
        let row = level.checked_sub(1).and_then(|at| settings.levels.get(at));
        let row = *row.ok_or_else(|| {
            let count = settings.levels.len();
            refuse(
                "curriculum.level",
                format!("{level} is not a level from 1 to {count}"),
            )
        })?;
        let Files { body, clip } = files;
        let sampler = &clip.sampler;
        if !sampler.is_cyclic() {
            return Err(refuse(
                "clip",
                "the clip is not cyclic; an episode begins anywhere in its cycle".to_owned(),
            ));
        }
        path(settings.ground_size, sampler, steps, step_seconds(&physics))?;
        Ok(Self {
            shared: Shared {
                name: LAYOUT_NAME,
                layout: layout(&body),
                body,
                terms: TERMS.iter().map(|term| term.name.to_owned()).collect(),
                weights: Weighted::of(&settings.reward)?,
                physics,
                helper: settings.helper,
                lost: settings.lost,
            },
            settings,
            clip,
            level: row,
            steps,
        })
    }

    /// The scene of an episode that begins at the clip's time `from`.
    fn scene(&self, ground: Ground, from: f32, shoves: Vec<Shove>, seed: u64) -> Scene {
        let seconds = f64::from(self.steps) * step_seconds(&self.shared.physics);
        Scene {
            format: FormatName::default(),
            version: FormatVersion::default(),
            name: LAYOUT_NAME.to_owned(),
            body: self.settings.body.clone(),
            ground,
            start: Start {
                position: centred(&self.clip.sampler, f64::from(from), seconds),
                yaw: 0.0,
                pose: Pose::Clip,
            },
            clips: Some(vec![SceneClip {
                file: self.settings.clip.clone(),
                start_step: 0,
                from: Some(from),
                hold: None,
            }]),
            shoves: (!shoves.is_empty()).then_some(shoves),
            helper: self.level.helper(&self.settings.helper),
            seed,
            steps: self.steps,
        }
    }
}

/// The task asks nothing besides following the clip.
impl Rules for Task {
    type Plan = ();
    type Goal = ();

    fn shared(&self) -> &Shared {
        &self.shared
    }

    /// What `seed` plays: the stage and the delay in steps. Draws, from one generator: the body,
    /// the delay, the ground's height and its seed, the time in the clip, the shoves.
    fn draw(&self, seed: u64) -> Result<Drawn<()>, TaskError> {
        let (settings, sampler) = (&self.settings, &self.clip.sampler);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let ranges = BodyRanges {
            friction: settings.friction,
            mass_scale: settings.mass_scale,
            motor_scale: settings.motor_scale,
        };
        let drawn = randomise::body(&self.shared.body, &ranges, &mut rng)?;
        let delay_steps = settings.delay_steps.draw(&mut rng);
        let height = narrow(self.level.ground_height.draw(&mut rng));
        // Drawn on flat ground too, so that the draws after it do not depend on the height.
        let ground_seed = rng.random();
        let from = narrow(Range::new(0.0, sampler.duration()).draw(&mut rng));
        let step_seconds = step_seconds(&self.shared.physics);
        let shoves = self.level.shove_speed.map(|speed| {
            let ranges = ShoveRanges {
                speed,
                interval: settings.shove_interval,
            };
            shoves::schedule(&ranges, &drawn.body, self.steps, step_seconds, &mut rng)
        });
        let ground = if height > 0.0 {
            Ground::Bumpy {
                friction: drawn.friction,
                height,
                cell: CELL,
                size: narrow(settings.ground_size),
                seed: ground_seed,
            }
        } else {
            Ground::Flat {
                friction: drawn.friction,
            }
        };
        let stage = Stage {
            scene: self.scene(ground, from, shoves.unwrap_or_default(), seed),
            body: drawn.body,
            clips: vec![self.clip.clone()],
        };
        Ok(Drawn {
            stage,
            delay_steps,
            plan: (),
        })
    }

    fn goal(&self, (): (), _driver: &Driver, _body: &Body) -> Result<(), TaskError> {
        Ok(())
    }

    fn observe(&self, (): &(), _parts: &[PartState], _next: u32, _out: &mut [f32]) {}

    fn reward(&self, (): &(), _now: &Step, _out: &mut [f32]) {}
}

fn step_seconds(physics: &PhysicsSettings) -> f64 {
    1.0 / f64::from(physics.steps_per_second)
}
