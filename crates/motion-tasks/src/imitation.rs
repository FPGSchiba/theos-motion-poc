//! The imitation task: the doll learns to follow the walk clip.
//!
//! [`Imitation`] is the environment (spec §5.4). It drives the doll with `motion_drive::Driver` as
//! P08 does and adds the policy's correction to the targets, so a correction of 0 gives P08's doll
//! bit for bit. The same code trains (`reset`) and is judged ([`Imitation::reset_to`]). [`factory`]
//! is what the bridge registers and [`generated`] makes the scenes of R3.
//!
//! The modules hold what is read before any episode runs (the settings, the curriculum levels and
//! the two files a run depends on) and what the doll is shown: the clip as a reference, the layout
//! and the observation, the reward and the rule that ends a lost episode.

mod correction;
mod episode;
pub mod files;
mod generated;
pub mod layout;
pub mod levels;
pub mod lost;
pub mod observe;
pub mod reference;
pub mod reward;
pub mod settings;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::Arc;

use motion_drive::{Driver, Stage};
use motion_env::{EnvError, Environment, Factory, Outcome};
use motion_formats::episode::{PartState, Step};
use motion_formats::layout::Layout;
use motion_formats::physics::PhysicsSettings;
use motion_sim::world::empty_step;
use motion_sim::{Controls, NO_HELPER};

pub use correction::corrected;
pub use episode::{Ending, Task};
pub use generated::{GENERATED, GENERATED_SEED, generated};

use crate::TaskError;
use crate::numbers::{check_length, make_finite};
use correction::correct;
use episode::Episode;
use files::Files;
use observe::{Observer, View};
use reference::{moment, targets};
use reward::{Fixed, State};
use settings::Request;

/// The error with its causes, since an [`EnvError`] is one text and a cause names what is wrong in a
/// file.
fn env_error(error: &TaskError) -> EnvError {
    let mut text = error.to_string();
    let mut cause = std::error::Error::source(error);
    while let Some(source) = cause {
        text = format!("{text}: {source}");
        cause = source.source();
    }
    EnvError::new(text)
}

fn length(what: &str, expected: usize, found: usize) -> Result<(), EnvError> {
    check_length("imitation", what, expected, found)
}

fn not_reset() -> EnvError {
    EnvError::new("the imitation task was stepped before `reset`")
}

/// The imitation environment: a new world per episode, built from a seed or from a stage.
pub struct Imitation {
    task: Arc<Task>,
    observation_size: usize,
    episode: Option<Episode>,
    ending: Option<Ending>,
    /// The last step; after a reset, the start states with nothing driven yet.
    now: Step,
    /// The step before it, which the slide of the feet needs.
    before: Step,
    controls: Controls,
    /// The last correction, before the delay, and the one before it.
    last_action: Vec<f32>,
    previous: Vec<f32>,
    #[cfg(test)]
    extra_push: Option<motion_sim::Push>,
}

impl Imitation {
    /// An environment of `task`.
    ///
    /// # Errors
    /// [`TaskError::Observe`] for a body the observation or the reward cannot be made from: it
    /// needs a pelvis, a hand and two feet.
    pub fn new(task: Arc<Task>) -> Result<Self, TaskError> {
        let body = &task.files.body;
        Fixed::new(body, &task.settings.helper, &task.physics)?;
        let axes = body.axis_count();
        Ok(Self {
            observation_size: Observer::new(body)?.size(),
            episode: None,
            ending: None,
            now: empty_step(),
            before: empty_step(),
            controls: Controls::rest(body),
            last_action: vec![0.0; axes],
            previous: vec![0.0; axes],
            #[cfg(test)]
            extra_push: None,
            task,
        })
    }

    /// Starts `stage` as it is, for an evaluation: its body and its helper, no delay, and never
    /// lost. It ends as in `motion_drive::episode::run`: by a broken state, a fall or the length of
    /// its scene.
    ///
    /// # Errors
    /// [`EnvError`] for a stage without a clip, with a body the layout is not for or that the world
    /// refuses, and for an `observation` of the wrong length.
    pub fn reset_to(&mut self, stage: Stage, observation: &mut [f32]) -> Result<(), EnvError> {
        length("observation", self.observation_size, observation.len())?;
        let episode = Episode::of_stage(&self.task, stage).map_err(|e| env_error(&e))?;
        self.begin(episode, observation);
        Ok(())
    }

    /// The scene, body and clips of the current episode, as simulated; `None` before the first
    /// reset.
    #[must_use]
    pub fn stage(&self) -> Option<&Stage> {
        self.episode.as_ref().map(|episode| &episode.stage)
    }

    /// The control delay of the current episode, in steps; `None` before the first reset.
    #[must_use]
    pub fn delay_steps(&self) -> Option<u32> {
        self.episode.as_ref().map(|episode| episode.delay_steps)
    }

    /// What the world wrote last, with the rewards; after a reset, the start states with no targets.
    #[must_use]
    pub fn last_step(&self) -> &Step {
        &self.now
    }

    /// How the episode ended; `None` while it runs.
    #[must_use]
    pub fn ending(&self) -> Option<Ending> {
        self.ending
    }

    /// The state of every part before step 0, for the header of a recording; empty before a reset.
    #[must_use]
    pub fn start(&self) -> &[PartState] {
        self.episode
            .as_ref()
            .map_or(&[], |episode| episode.world.start())
    }

    /// What drives the doll besides the policy; `None` before the first reset.
    #[must_use]
    pub fn driver(&self) -> Option<&Driver> {
        self.episode.as_ref().map(|episode| &episode.driver)
    }

    /// Makes `episode` the current one and writes its first observation. Nothing of the episode
    /// before may be left.
    fn begin(&mut self, episode: Episode, observation: &mut [f32]) {
        self.now.step = 0;
        episode.world.states(&mut self.now.parts);
        self.now.targets.clear();
        self.now.helper = NO_HELPER;
        self.now.contacts.clear();
        self.now.rewards.clear();
        self.last_action.fill(0.0);
        self.previous.fill(0.0);
        self.ending = None;
        self.observe(&episode, observation);
        make_finite(observation);
        self.episode = Some(episode);
    }

    /// Drives the step to come and judges it: steps 1 to 4 of §5.4.
    fn advance(&mut self, action: &[f32]) -> Result<Option<Ending>, EnvError> {
        let episode = self.episode.as_mut().ok_or_else(not_reset)?;
        let (driver, body) = (&episode.driver, &episode.stage.body);
        let step = episode.world.steps_done();
        driver.drive(step, &self.now.parts, &mut self.controls);
        let due = episode.delay.push(action);
        correct(&mut self.controls.targets, due, body);
        #[cfg(test)]
        self.controls.pushes.extend(self.extra_push.take());
        episode
            .world
            .step(&self.controls, &mut self.before)
            .map_err(|e| env_error(&e.into()))?;
        std::mem::swap(&mut self.now, &mut self.before);
        episode.clip = moment(driver, body, driver.end_of(step)).map_err(|e| env_error(&e))?;
        self.previous.copy_from_slice(&self.last_action);
        self.last_action.copy_from_slice(action);
        Ok(episode.rules.judge(&self.now, &episode.clip.parts))
    }

    /// Writes the observation of §5.3: the doll and the clip now, and the clip's targets for the
    /// step to come.
    fn observe(&self, episode: &Episode, out: &mut [f32]) {
        let next = episode.world.steps_done();
        let view = View {
            now: &self.now,
            last_action: &self.last_action,
            clip_now: &episode.clip.parts,
            clip_next: &targets(&episode.driver, &episode.stage.body, next),
        };
        episode.observer.write(&view, out);
    }

    /// Writes the weighted reward terms of the last step.
    fn reward(&self, episode: &Episode, terminated: bool, out: &mut [f32]) {
        let state = State {
            fixed: &episode.fixed,
            // After a reset `before` holds the start or an old episode, so the first step has none.
            before: (self.now.step > 0).then_some(&self.before),
            now: &self.now,
            clip: &episode.clip.parts,
            action: &self.last_action,
            last_action: &self.previous,
            terminated,
        };
        self.task.weights.write(&state, out);
    }
}

impl Environment for Imitation {
    fn layout(&self) -> &Layout {
        &self.task.layout
    }

    fn reward_terms(&self) -> &[String] {
        &self.task.terms
    }

    fn physics(&self) -> Option<&PhysicsSettings> {
        Some(&self.task.physics)
    }

    fn reset(&mut self, seed: u64, observation: &mut [f32]) -> Result<(), EnvError> {
        length("observation", self.observation_size, observation.len())?;
        let episode = Episode::of_seed(&self.task, seed).map_err(|e| env_error(&e))?;
        self.begin(episode, observation);
        Ok(())
    }

    fn step(
        &mut self,
        action: &[f32],
        observation: &mut [f32],
        rewards: &mut [f32],
    ) -> Result<Outcome, EnvError> {
        length("action", self.last_action.len(), action.len())?;
        length("observation", self.observation_size, observation.len())?;
        length("rewards", self.task.terms.len(), rewards.len())?;
        if self.ending.is_some() {
            return Err(EnvError::new("the episode has ended; call `reset` first"));
        }
        let mut ending = self.advance(action)?;
        let episode = self.episode.as_ref().ok_or_else(not_reset)?;
        self.observe(episode, observation);
        self.reward(episode, ending.is_some(), rewards);
        let overflow = rewards
            .iter()
            .chain(observation.iter())
            .any(|x| !x.is_finite());
        if overflow && ending.is_none() {
            // Finite states can still give numbers beyond f32: no simulation to go on with.
            ending = Some(Ending::Broken);
            self.reward(episode, true, rewards);
        }
        let last = self.now.step + 1 >= episode.stage.scene.steps;
        make_finite(observation);
        make_finite(rewards);
        // The episode step keeps its rewards, as the episode contract records them.
        self.now.rewards.clear();
        self.now.rewards.extend_from_slice(rewards);
        // An end inside the task beats the time limit.
        let outcome = match ending {
            Some(_) => Outcome::Terminated,
            None if last => Outcome::Truncated,
            None => Outcome::Running,
        };
        self.ending = ending.or(last.then_some(Ending::Survived));
        Ok(outcome)
    }
}

/// The factory the bridge registers: parses the settings JSON with its `curriculum` and reads the
/// body and the clip, relative to the working folder, once.
///
/// # Errors
/// [`EnvError`] naming the setting or file at fault.
pub fn factory(config: &str) -> Result<Factory, EnvError> {
    factory_at(config, Path::new(""))
}

/// Like [`factory`], with the files relative to `root` instead of the working folder.
///
/// # Errors
/// [`EnvError`] naming the setting or file at fault.
pub fn factory_at(config: &str, root: &Path) -> Result<Factory, EnvError> {
    let task = read_task(config, root).map_err(|e| env_error(&e))?;
    // Built once here, so that a body the task cannot use is refused before any batch.
    Imitation::new(Arc::clone(&task)).map_err(|e| env_error(&e))?;
    Ok(Box::new(move |_index| {
        let env = Imitation::new(Arc::clone(&task)).map_err(|e| env_error(&e))?;
        Ok(Box::new(env) as Box<dyn Environment>)
    }))
}

fn read_task(config: &str, root: &Path) -> Result<Arc<Task>, TaskError> {
    let request = Request::from_json(config)?;
    let files = Files::load(&request.settings, root)?;
    Task::new(request.settings, request.level, files).map(Arc::new)
}
