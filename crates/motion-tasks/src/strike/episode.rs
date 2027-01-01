//! What the environments of a level share, and what a seed plays (P12 spec, §5.2 and §5.7).

use motion_drive::{Driver, LoadedClip, Stage};
use motion_formats::body::{Body, Role};
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::episode::{PartState, Step};
use motion_formats::ground::Ground;
use motion_formats::scene::{HelperSettings, Pose, Scene, SceneClip, Start};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::files::Files;
use super::layout::{LAYOUT_NAME, layout};
use super::observe;
use super::reward::{self, StrikeReward};
use super::schedule::{self, Draws, Planned, Punch, Strike, placed};
use super::settings::{Level, Settings};
use crate::numbers::narrow;
use crate::parts::first_with_role;
use crate::randomise::{self, BodyRanges};
use crate::tracking::reference::centred;
use crate::tracking::reward::TERMS;
use crate::tracking::settings::{level_of, path, scaled, step_seconds};
use crate::tracking::{Drawn, Rules, Shared};
use crate::{Range, TaskError};

/// What every environment of a level shares.
pub struct Task {
    shared: Shared,
    settings: Settings,
    walk: LoadedClip,
    punch: LoadedClip,
    level: Level,
    steps: u32,
    reward: StrikeReward,
    /// The place of the part that strikes, in body order.
    part: usize,
    /// The place of the pelvis, in body order.
    pelvis: usize,
}

impl Task {
    /// The task of `level`, from 1, with the files the settings name.
    ///
    /// # Errors
    /// [`TaskError::Settings`] for a level that is not in the list, an episode that is no whole number of
    /// steps, clips or a part that cannot be used as the settings say, or a ground the walk's path does
    /// not fit; [`TaskError::Observe`] for a body without a pelvis.
    pub fn new(settings: Settings, level: usize, files: Files) -> Result<Self, TaskError> {
        let physics = motion_sim::settings::standard();
        let steps = settings.episode_steps(physics.steps_per_second)?;
        let level = level_of(&settings.levels, level)?;
        let part = files.check(&settings.strike)?;
        let Files { body, walk, punch } = files;
        path(
            settings.ground_size,
            &walk.sampler,
            steps,
            step_seconds(&physics),
        )?;
        let pelvis = first_with_role(&body, Role::Pelvis, "Pelvis")?;
        let (weights, own) = settings.weights()?;
        let names = TERMS.iter().map(|term| term.name).chain(reward::TERMS);
        Ok(Self {
            shared: Shared {
                name: LAYOUT_NAME,
                layout: layout(&body),
                body,
                terms: names.map(str::to_owned).collect(),
                weights,
                physics,
                helper: settings.helper,
                lost: settings.lost,
            },
            settings,
            walk,
            punch,
            level,
            steps,
            reward: StrikeReward::new(own, part, pelvis),
            part,
            pelvis,
        })
    }

    /// The helper of the level: that of the settings with its three limits times the level's factor;
    /// `None` at factor 0.
    #[must_use]
    pub fn helper(&self) -> Option<HelperSettings> {
        scaled(&self.settings.helper, self.level.helper_factor)
    }

    /// The clips of an episode whose walk begins at its time `from`: the walk and the punches laid over it.
    fn clips(&self, from: f32, strikes: &[Planned]) -> Vec<SceneClip> {
        let punch = Punch {
            file: &self.settings.punch,
            hold_frame: self.settings.strike.hold_frame,
            peak_frame: self.settings.strike.peak_frame,
        };
        let mut clips = vec![SceneClip {
            file: self.settings.clip.clone(),
            start_step: 0,
            from: Some(from),
            hold: None,
        }];
        clips.extend(schedule::layers(strikes, &punch, self.steps));
        clips
    }

    /// The scene of an episode on flat ground whose walk begins at its time `from`.
    fn scene(&self, friction: f32, from: f32, strikes: &[Planned], seed: u64) -> Scene {
        let seconds = f64::from(self.steps) * step_seconds(&self.shared.physics);
        Scene {
            format: FormatName::default(),
            version: FormatVersion::default(),
            name: LAYOUT_NAME.to_owned(),
            body: self.settings.body.clone(),
            ground: Ground::Flat { friction },
            start: Start {
                position: centred(&self.walk.sampler, f64::from(from), seconds),
                yaw: 0.0,
                pose: Pose::Clip,
            },
            clips: Some(self.clips(from, strikes)),
            shoves: None,
            helper: self.helper(),
            seed,
            steps: self.steps,
        }
    }
}

/// The task asks for strikes besides following the clips.
impl Rules for Task {
    type Plan = Vec<Planned>;
    type Goal = Vec<Strike>;

    fn shared(&self) -> &Shared {
        &self.shared
    }

    /// What `seed` plays: the stage, the delay in steps and the strikes. Draws, from one generator: the
    /// body, the delay, the time in the walk, the strikes.
    fn draw(&self, seed: u64) -> Result<Drawn<Vec<Planned>>, TaskError> {
        let settings = &self.settings;
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let ranges = BodyRanges {
            friction: settings.friction,
            mass_scale: settings.mass_scale,
            motor_scale: settings.motor_scale,
        };
        let drawn = randomise::body(&self.shared.body, &ranges, &mut rng)?;
        let delay_steps = settings.delay_steps.draw(&mut rng);
        let from = narrow(Range::new(0.0, self.walk.sampler.duration()).draw(&mut rng));
        let strike_draws = Draws {
            pause: settings.strike.pause_steps,
            notice: settings.strike.notice_steps,
            r#box: settings.strike.r#box,
        };
        let plan = schedule::draw(&strike_draws, self.steps, &mut rng);
        let scene = self.scene(drawn.friction, from, &plan, seed);
        let punches = scene.clips.iter().flatten().skip(1);
        let mut clips = vec![self.walk.clone()];
        clips.extend(punches.map(|_| self.punch.clone()));
        let stage = Stage {
            scene,
            body: drawn.body,
            clips,
        };
        Ok(Drawn {
            stage,
            delay_steps,
            plan,
        })
    }

    fn goal(
        &self,
        plan: Vec<Planned>,
        driver: &Driver,
        body: &Body,
    ) -> Result<Vec<Strike>, TaskError> {
        placed(&plan, driver, body, self.part)
    }

    fn observe(&self, goal: &Vec<Strike>, parts: &[PartState], next: u32, out: &mut [f32]) {
        let step_seconds = step_seconds(&self.shared.physics);
        observe::write(goal, &parts[self.pelvis], next, step_seconds, out);
    }

    fn reward(&self, goal: &Vec<Strike>, now: &Step, out: &mut [f32]) {
        self.reward.write(goal, now, out);
    }
}
