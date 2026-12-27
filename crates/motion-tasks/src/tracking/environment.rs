//! The environment of every task that follows clips (P10 spec, §5.4): it drives the doll with
//! `motion_drive::Driver` as P08 does, adds the policy's correction to the targets, and writes the
//! shared numbers and terms. What is a task's own is asked of its [`Rules`].

use std::sync::Arc;

use motion_drive::{Driver, Stage};
use motion_env::{EnvError, Environment, Factory, Outcome};
use motion_formats::episode::{PartState, Step};
use motion_formats::layout::Layout;
use motion_formats::physics::PhysicsSettings;
use motion_sim::world::empty_step;
use motion_sim::{Controls, NO_HELPER};

use super::correction::correct;
use super::episode::{Ending, Episode, Rules};
use super::observe::{Observer, View};
use super::reference::{moment, targets};
use super::reward::{Fixed, State, TERMS};
use crate::TaskError;
use crate::numbers::{check_length, make_finite};

/// The error with its causes, since an [`EnvError`] is one text and a cause names what is wrong in a
/// file.
pub(crate) fn env_error(error: &TaskError) -> EnvError {
    let mut text = error.to_string();
    let mut cause = std::error::Error::source(error);
    while let Some(source) = cause {
        text = format!("{text}: {source}");
        cause = source.source();
    }
    EnvError::new(text)
}

fn not_reset(task: &str) -> EnvError {
    EnvError::new(format!("the {task} task was stepped before `reset`"))
}

/// The environment of a task that follows clips: a new world per episode, built from a seed or from a
/// stage.
pub struct Tracker<R: Rules> {
    task: Arc<R>,
    observation_size: usize,
    episode: Option<Episode<R::Goal>>,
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
    pub(crate) extra_push: Option<motion_sim::Push>,
}

impl<R: Rules> Tracker<R> {
    /// An environment of `task`.
    ///
    /// # Errors
    /// [`TaskError::Observe`] for a body the observation or the reward cannot be made from: it
    /// needs a pelvis, a hand and two feet. [`TaskError::Rules`] for a task whose layout or reward
    /// terms do not begin with the shared ones, or whose action is not the shared one.
    pub fn new(task: Arc<R>) -> Result<Self, TaskError> {
        // The episodes build these again for their own bodies; here they only refuse.
        let shared = task.shared();
        let body = &shared.body;
        Fixed::new(body, &shared.helper, &shared.physics)?;
        Observer::new(body)?;
        shared.check()?;
        let axes = body.axis_count();
        Ok(Self {
            observation_size: shared.layout.observation_size(),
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

    /// Starts `stage` and `plan` as they are, for an evaluation: the stage's body and helper, no
    /// delay, and never lost. It ends as in `motion_drive::episode::run`: by a broken state, a fall or
    /// the length of its scene.
    ///
    /// # Errors
    /// [`EnvError`] for a stage without a clip, with a body the layout is not for or that the world
    /// refuses, for a plan that does not fit it, and for an `observation` of the wrong length.
    pub fn reset_to_plan(
        &mut self,
        stage: Stage,
        plan: R::Plan,
        observation: &mut [f32],
    ) -> Result<(), EnvError> {
        self.length("observation", self.observation_size, observation.len())?;
        let episode = Episode::of_stage(&*self.task, stage, plan).map_err(|e| env_error(&e))?;
        self.begin(episode, observation);
        Ok(())
    }

    /// The scene, body and clips of the current episode, as simulated; `None` before the first
    /// reset.
    #[must_use]
    pub fn stage(&self) -> Option<&Stage> {
        self.episode.as_ref().map(|episode| &episode.stage)
    }

    /// What the current episode asks besides following the clips; `None` before the first reset.
    #[must_use]
    pub fn goal(&self) -> Option<&R::Goal> {
        self.episode.as_ref().map(|episode| &episode.goal)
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

    fn length(&self, what: &str, expected: usize, found: usize) -> Result<(), EnvError> {
        check_length(self.task.shared().name, what, expected, found)
    }

    /// Makes `episode` the current one and writes its first observation. Nothing of the episode
    /// before may be left.
    fn begin(&mut self, episode: Episode<R::Goal>, observation: &mut [f32]) {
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

    /// Drives the step to come and judges it: steps 1 to 4 of §5.4 of P10's spec.
    fn advance(&mut self, action: &[f32]) -> Result<Option<Ending>, EnvError> {
        let name = self.task.shared().name;
        let episode = self.episode.as_mut().ok_or_else(|| not_reset(name))?;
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

    /// Writes the observation: the doll and the clip now and the clip's targets for the step to come,
    /// then the numbers of the task.
    fn observe(&self, episode: &Episode<R::Goal>, out: &mut [f32]) {
        let next = episode.world.steps_done();
        let view = View {
            now: &self.now,
            last_action: &self.last_action,
            clip_now: &episode.clip.parts,
            clip_next: &targets(&episode.driver, &episode.stage.body, next),
        };
        let (shared, own) = out.split_at_mut(episode.observer.size());
        episode.observer.write(&view, shared);
        self.task.observe(&episode.goal, &self.now.parts, next, own);
    }

    /// Writes the weighted reward terms of the last step, the shared ones and then those of the task.
    fn reward(&self, episode: &Episode<R::Goal>, terminated: bool, out: &mut [f32]) {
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
        let (shared, own) = out.split_at_mut(TERMS.len());
        self.task.shared().weights.write(&state, shared);
        self.task.reward(&episode.goal, &self.now, own);
    }
}

impl<R: Rules<Plan = ()>> Tracker<R> {
    /// [`reset_to_plan`](Self::reset_to_plan) for a task whose episodes ask nothing besides their
    /// stage.
    ///
    /// # Errors
    /// Those of [`reset_to_plan`](Self::reset_to_plan).
    pub fn reset_to(&mut self, stage: Stage, observation: &mut [f32]) -> Result<(), EnvError> {
        self.reset_to_plan(stage, (), observation)
    }
}

impl<R: Rules> Environment for Tracker<R> {
    fn layout(&self) -> &Layout {
        &self.task.shared().layout
    }

    fn reward_terms(&self) -> &[String] {
        &self.task.shared().terms
    }

    fn physics(&self) -> Option<&PhysicsSettings> {
        Some(&self.task.shared().physics)
    }

    fn reset(&mut self, seed: u64, observation: &mut [f32]) -> Result<(), EnvError> {
        self.length("observation", self.observation_size, observation.len())?;
        let episode = Episode::of_seed(&*self.task, seed).map_err(|e| env_error(&e))?;
        self.begin(episode, observation);
        Ok(())
    }

    fn step(
        &mut self,
        action: &[f32],
        observation: &mut [f32],
        rewards: &mut [f32],
    ) -> Result<Outcome, EnvError> {
        self.length("action", self.last_action.len(), action.len())?;
        self.length("observation", self.observation_size, observation.len())?;
        self.length("rewards", self.reward_terms().len(), rewards.len())?;
        if self.ending.is_some() {
            return Err(EnvError::new("the episode has ended; call `reset` first"));
        }
        let mut ending = self.advance(action)?;
        let episode = self
            .episode
            .as_ref()
            .ok_or_else(|| not_reset(self.task.shared().name))?;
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

/// The factory of `task`. One environment is built here, so that a body the task cannot use is refused
/// before any batch.
///
/// # Errors
/// Those of [`Tracker::new`].
pub(crate) fn factory_of<R: Rules>(task: Arc<R>) -> Result<Factory, TaskError> {
    Tracker::new(Arc::clone(&task))?;
    Ok(Box::new(move |_index| {
        let env = Tracker::new(Arc::clone(&task)).map_err(|e| env_error(&e))?;
        Ok(Box::new(env) as Box<dyn Environment>)
    }))
}
