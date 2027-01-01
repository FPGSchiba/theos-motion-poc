//! What the environments of a level share, and one episode (spec §5.2): built from a seed or from a
//! given stage, with the rules that end it.

use motion_drive::episode::set_up;
use motion_drive::{Driver, Stage};
use motion_formats::body::Role;
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::episode::{PartState, Step};
use motion_formats::ground::Ground;
use motion_formats::layout::Layout;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::{Pose, Scene, SceneClip, Shove, Start};
use motion_metrics::{FallRule, is_broken};
use motion_sim::World;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::files::Files;
use super::layout::{LAYOUT_NAME, layout};
use super::levels::Level;
use super::settings::{CELL, LostLimits, Settings};
use crate::broken::is_out_of_bounds;
use crate::config::refuse;
use crate::delay::Delay;
use crate::numbers::narrow;
use crate::parts::first_with_role;
use crate::randomise::{self, BodyRanges};
use crate::shoves::{self, ShoveRanges};
use crate::tracking::lost::is_lost;
use crate::tracking::observe::Observer;
use crate::tracking::reference::{Moment, centred, moment, targets};
use crate::tracking::reward::{Fixed, TERMS, Weighted};
use crate::tracking::settings::path;
use crate::{Range, TaskError};

/// How an episode ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// It reached its length without a fall.
    Survived,
    /// The fall rule said the body fell.
    Fell,
    /// A state was no simulation to go on with.
    Broken,
    /// The doll was too far from the clip; only in training.
    Lost,
}

/// What every environment of a level shares.
pub struct Task {
    pub(super) settings: Settings,
    pub(super) files: Files,
    pub(super) layout: Layout,
    pub(super) terms: Vec<String>,
    pub(super) weights: Weighted,
    pub(super) physics: PhysicsSettings,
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
        let sampler = &files.clip.sampler;
        if !sampler.is_cyclic() {
            return Err(refuse(
                "clip",
                "the clip is not cyclic; an episode begins anywhere in its cycle".to_owned(),
            ));
        }
        path(settings.ground_size, sampler, steps, step_seconds(&physics))?;
        Ok(Self {
            layout: layout(&files.body),
            terms: TERMS.iter().map(|term| term.name.to_owned()).collect(),
            weights: Weighted::of(&settings.reward)?,
            settings,
            files,
            physics,
            level: row,
            steps,
        })
    }

    /// What `seed` plays: the stage and the delay in steps. Draws, from one generator: the body,
    /// the delay, the ground's height and its seed, the time in the clip, the shoves.
    fn draw(&self, seed: u64) -> Result<(Stage, u32), TaskError> {
        let (settings, sampler) = (&self.settings, &self.files.clip.sampler);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let ranges = BodyRanges {
            friction: settings.friction,
            mass_scale: settings.mass_scale,
            motor_scale: settings.motor_scale,
        };
        let drawn = randomise::body(&self.files.body, &ranges, &mut rng)?;
        let delay_steps = settings.delay_steps.draw(&mut rng);
        let height = narrow(self.level.ground_height.draw(&mut rng));
        // Drawn on flat ground too, so that the draws after it do not depend on the height.
        let ground_seed = rng.random();
        let from = narrow(Range::new(0.0, sampler.duration()).draw(&mut rng));
        let step_seconds = step_seconds(&self.physics);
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
            clips: vec![self.files.clip.clone()],
        };
        Ok((stage, delay_steps))
    }

    /// The scene of an episode that begins at the clip's time `from`.
    fn scene(&self, ground: Ground, from: f32, shoves: Vec<Shove>, seed: u64) -> Scene {
        let seconds = f64::from(self.steps) * step_seconds(&self.physics);
        Scene {
            format: FormatName::default(),
            version: FormatVersion::default(),
            name: LAYOUT_NAME.to_owned(),
            body: self.settings.body.clone(),
            ground,
            start: Start {
                position: centred(&self.files.clip.sampler, f64::from(from), seconds),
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

fn step_seconds(physics: &PhysicsSettings) -> f64 {
    1.0 / f64::from(physics.steps_per_second)
}

/// What ends an episode before its length.
pub(super) struct EndRules {
    pub(super) fall: FallRule,
    /// The place of the pelvis, in body order.
    pub(super) pelvis: usize,
    /// When the doll is lost; none in an evaluation, which ends as `motion_drive::episode::run`
    /// does: it knows neither this rule nor the 100 m of training.
    pub(super) lost: Option<LostLimits>,
}

impl EndRules {
    /// How `step` ends the episode, if it does: broken before fallen before lost. `clip` has the
    /// parts of the clip at the end of the step.
    pub(super) fn judge(&self, step: &Step, clip: &[PartState]) -> Option<Ending> {
        let broken = if self.lost.is_some() {
            is_out_of_bounds(step)
        } else {
            is_broken(step)
        };
        let lost =
            |limits: &LostLimits| is_lost(limits, &step.parts[self.pelvis], &clip[self.pelvis]);
        if broken {
            Some(Ending::Broken)
        } else if self.fall.is_fallen(step) {
            Some(Ending::Fell)
        } else if self.lost.as_ref().is_some_and(lost) {
            Some(Ending::Lost)
        } else {
            None
        }
    }
}

/// An episode being played: its stage and the parts that play and judge it.
pub(super) struct Episode {
    pub(super) stage: Stage,
    pub(super) delay_steps: u32,
    pub(super) driver: Driver,
    pub(super) world: World,
    pub(super) delay: Delay,
    pub(super) rules: EndRules,
    pub(super) observer: Observer,
    pub(super) fixed: Fixed,
    /// The clip at the end of the last step; after a reset, at the start.
    pub(super) clip: Moment,
}

impl Episode {
    /// The training episode of `seed`.
    ///
    /// # Errors
    /// [`TaskError`] when the drawn body or scene is not valid, or the world refuses them.
    pub(super) fn of_seed(task: &Task, seed: u64) -> Result<Self, TaskError> {
        let (stage, delay_steps) = task.draw(seed)?;
        Self::new(task, stage, delay_steps, Some(task.settings.lost))
    }

    /// An evaluation of `stage` as it is: no delay, and never lost.
    ///
    /// # Errors
    /// [`TaskError::Stage`] for a stage without a clip or a body the layout is not for, and
    /// those of [`Episode::of_seed`].
    pub(super) fn of_stage(task: &Task, stage: Stage) -> Result<Self, TaskError> {
        if stage.clips.is_empty() {
            return Err(unfit(&stage, "has no clip to follow"));
        }
        // The names of the axes are in the layout, so an equal count is not enough.
        if layout(&stage.body) != task.layout {
            return Err(unfit(&stage, "has a body with other axes than the layout"));
        }
        Self::new(task, stage, 0, None)
    }

    fn new(
        task: &Task,
        stage: Stage,
        delay_steps: u32,
        lost: Option<LostLimits>,
    ) -> Result<Self, TaskError> {
        let body = &stage.body;
        let (driver, world) = set_up(&stage, &task.physics).map_err(TaskError::Drive)?;
        let clip = moment(&driver, body, 0.0)?;
        // The reward and the observer do not say so when these differ.
        if clip.parts.len() != body.parts.len()
            || targets(&driver, body, 0).len() != body.axis_count()
        {
            return Err(unfit(&stage, "has a clip with other parts than its body"));
        }
        let observer = Observer::new(body)?;
        Ok(Self {
            delay: Delay::new(delay_steps, body.axis_count()),
            rules: EndRules {
                fall: FallRule::new(body, &stage.scene.ground)?,
                pelvis: first_with_role(body, Role::Pelvis, "Pelvis")?,
                lost,
            },
            // The torque is measured against level 1, whatever helper the stage has (§5.5).
            fixed: Fixed::new(body, &task.settings.helper, &task.physics)?,
            observer,
            stage,
            delay_steps,
            driver,
            world,
            clip,
        })
    }
}

fn unfit(stage: &Stage, problem: &str) -> TaskError {
    TaskError::Stage {
        scene: stage.scene.name.clone(),
        problem: problem.to_owned(),
    }
}
