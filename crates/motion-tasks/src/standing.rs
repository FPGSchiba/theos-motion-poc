//! The standing task: the doll keeps upright under shoves.
//!
//! [`Standing`] is the environment (spec §5.2–§5.4); [`factory`] is what the bridge registers.

mod episode;
pub mod layout;
pub mod reward;
pub mod settings;
#[cfg(test)]
mod tests;

use std::path::Path;

use motion_env::{EnvError, Environment, Factory, Outcome};
use motion_formats::body::{self, Body, Role};
use motion_formats::episode::{PartState, Step, Target};
use motion_formats::layout::Layout;
use motion_formats::physics::PhysicsSettings;
use motion_sim::world::empty_step;
use motion_sim::{Controls, NO_HELPER};

pub use episode::{Ending, EpisodeInfo, MAX_DISTANCE, SCENE_NAME, judge};

use crate::TaskError;
use crate::observe::BodyFrame;
use episode::Episode;
use reward::{State, TERMS};
use settings::Settings;

/// The length of the observation of layout version 1 for `axes` motor axes.
fn observation_size(axes: usize) -> usize {
    10 + 3 * axes
}

fn env_error(error: &TaskError) -> EnvError {
    EnvError::new(error.to_string())
}

fn length(what: &str, expected: usize, found: usize) -> Result<(), EnvError> {
    if expected == found {
        Ok(())
    } else {
        Err(EnvError::new(format!(
            "`{what}` has {found} numbers; the standing task needs {expected}"
        )))
    }
}

/// Replaces every number that is not finite by 0; true when there was one.
fn make_finite(numbers: &mut [f32]) -> bool {
    let mut found = false;
    for x in numbers.iter_mut().filter(|x| !x.is_finite()) {
        *x = 0.0;
        found = true;
    }
    found
}

/// The place of the first part with `role`.
fn role_index(body: &Body, role: Role, name: &str) -> Result<usize, TaskError> {
    body.parts
        .iter()
        .position(|part| {
            part.roles
                .as_ref()
                .is_some_and(|roles| roles.contains(&role))
        })
        .ok_or_else(|| TaskError::Observe {
            part: String::new(),
            message: format!("the body has no part with the role {name}"),
        })
}

/// What stays the same for every episode of an environment.
struct Fixed {
    settings: Settings,
    base: Body,
    layout: Layout,
    terms: Vec<String>,
    physics: PhysicsSettings,
    steps: u32,
    weights: [f64; 7],
    frame: BodyFrame,
    pelvis: usize,
    chest: usize,
    rest_height: f32,
    axes: usize,
}

/// The standing environment: a new world per episode, built from the seed alone.
pub struct Standing {
    fixed: Fixed,
    episode: Option<Episode>,
    ending: Option<Ending>,
    step: Step,
    controls: Controls,
    angles: Vec<f32>,
    last_action: Vec<f32>,
    previous: Vec<f32>,
    #[cfg(test)]
    extra_push: Option<motion_sim::Push>,
}

impl Standing {
    /// The environment of `settings`. `base` is the body file's body; the factory reads it once.
    ///
    /// # Errors
    /// [`TaskError`] when the episode length is not a whole number of steps, or the body has no
    /// pelvis or chest, or a joint names a part it lacks.
    pub fn new(settings: Settings, base: Body) -> Result<Self, TaskError> {
        let physics = motion_sim::settings::standard();
        let steps = settings.episode_steps(physics.steps_per_second)?;
        let frame = BodyFrame::new(&base)?;
        let pelvis = role_index(&base, Role::Pelvis, "Pelvis")?;
        let chest = role_index(&base, Role::Chest, "Chest")?;
        let axes = base.axis_count();
        let fixed = Fixed {
            layout: layout::layout(&base),
            terms: TERMS.iter().map(|(name, _)| (*name).to_owned()).collect(),
            weights: reward::weights(&settings.reward),
            rest_height: base.parts[pelvis].position[1],
            settings,
            physics,
            steps,
            frame,
            pelvis,
            chest,
            axes,
            base,
        };
        Ok(Self {
            controls: Controls::rest(&fixed.base),
            angles: vec![0.0; axes],
            last_action: vec![0.0; axes],
            previous: vec![0.0; axes],
            fixed,
            episode: None,
            ending: None,
            step: empty_step(),
            #[cfg(test)]
            extra_push: None,
        })
    }

    /// What the current episode was built from; `None` before the first `reset`.
    #[must_use]
    pub fn episode(&self) -> Option<&EpisodeInfo> {
        self.episode.as_ref().map(|episode| &episode.info)
    }

    /// What the world wrote last; after `reset`, the start states with no targets.
    #[must_use]
    pub fn last_step(&self) -> &Step {
        &self.step
    }

    /// How the episode ended; `None` while it runs.
    #[must_use]
    pub fn ending(&self) -> Option<Ending> {
        self.ending
    }

    /// The state of every part before step 0, for the header of a recording; empty before `reset`.
    #[must_use]
    pub fn start(&self) -> &[PartState] {
        self.episode
            .as_ref()
            .map_or(&[], |episode| episode.world.start())
    }

    /// Writes the observation of §5.3, in layout order, from the last step.
    fn observe(&mut self, out: &mut [f32]) {
        let (frame, parts, axes) = (&self.fixed.frame, &self.step.parts, self.fixed.axes);
        frame.gravity(parts, &mut out[0..3]);
        frame.pelvis_angular_velocity(parts, &mut out[3..6]);
        frame.pelvis_velocity(parts, &mut out[6..9]);
        out[9] = frame.pelvis_height(parts);
        out[10..10 + axes].copy_from_slice(&self.angles);
        frame.joint_velocities(parts, &mut out[10 + axes..10 + 2 * axes]);
        out[10 + 2 * axes..].copy_from_slice(&self.last_action);
    }

    /// Writes the weighted reward terms of the last step; `previous` holds the targets of the step
    /// before.
    fn reward(&self, action: &[f32], terminated: bool, out: &mut [f32]) {
        let state = State {
            parts: &self.step.parts,
            pelvis: self.fixed.pelvis,
            chest: self.fixed.chest,
            angles: &self.angles,
            action,
            last_action: &self.previous,
            terminated,
            rest_height: self.fixed.rest_height,
        };
        reward::write(&state, &self.fixed.weights, out);
    }

    /// The outcome of the last step and the episode's ending: an ending inside the task is
    /// `Terminated` and beats the time limit, which is `Truncated` and `Survived`.
    fn conclude(&mut self, ending: Option<Ending>) -> Outcome {
        let (outcome, ending) = match ending {
            Some(ending) => (Outcome::Terminated, Some(ending)),
            None if self.step.step + 1 >= self.fixed.steps => {
                (Outcome::Truncated, Some(Ending::Survived))
            }
            None => (Outcome::Running, None),
        };
        self.ending = ending;
        outcome
    }

    /// Sets the controls of the next step: the due targets, no helper and the step's pushes.
    fn drive(&mut self, action: &[f32]) -> Result<(), EnvError> {
        let episode = self
            .episode
            .as_mut()
            .ok_or_else(|| EnvError::new("the standing task was stepped before `reset`"))?;
        let index = episode.world.steps_done();
        let due = episode.delay.push(action);
        self.controls.targets.clear();
        self.controls
            .targets
            .extend(due.iter().map(|&angle| Target {
                angle,
                velocity: 0.0,
            }));
        self.controls.helper = NO_HELPER;
        self.controls.pushes.clear();
        self.controls.pushes.extend(episode.shoves.in_step(index));
        #[cfg(test)]
        self.controls.pushes.extend(self.extra_push.take());
        episode
            .world
            .step(&self.controls, &mut self.step)
            .map_err(|e| env_error(&e.into()))
    }
}

impl Environment for Standing {
    fn layout(&self) -> &Layout {
        &self.fixed.layout
    }

    fn reward_terms(&self) -> &[String] {
        &self.fixed.terms
    }

    fn physics(&self) -> Option<&PhysicsSettings> {
        Some(&self.fixed.physics)
    }

    fn reset(&mut self, seed: u64, observation: &mut [f32]) -> Result<(), EnvError> {
        length(
            "observation",
            observation_size(self.fixed.axes),
            observation.len(),
        )?;
        let f = &self.fixed;
        let episode = episode::build(&f.settings, &f.base, f.steps, &f.physics, seed)
            .map_err(|e| env_error(&e))?;
        // The one buffer of the environment: the start states, nothing driven yet.
        self.step.step = 0;
        episode.world.states(&mut self.step.parts);
        self.step.targets.clear();
        self.step.helper = NO_HELPER;
        self.step.contacts.clear();
        self.step.rewards.clear();
        self.episode = Some(episode);
        self.ending = None;
        self.last_action.fill(0.0);
        self.fixed
            .frame
            .joint_angles(&self.step.parts, &mut self.angles);
        self.observe(observation);
        make_finite(observation);
        Ok(())
    }

    fn step(
        &mut self,
        action: &[f32],
        observation: &mut [f32],
        rewards: &mut [f32],
    ) -> Result<Outcome, EnvError> {
        length("action", self.fixed.axes, action.len())?;
        length(
            "observation",
            observation_size(self.fixed.axes),
            observation.len(),
        )?;
        length("rewards", TERMS.len(), rewards.len())?;
        if self.ending.is_some() {
            return Err(EnvError::new("the episode has ended; call `reset` first"));
        }
        self.drive(action)?;
        let mut ending = self
            .episode
            .as_ref()
            .and_then(|episode| judge(&self.step, &episode.rule));
        self.fixed
            .frame
            .joint_angles(&self.step.parts, &mut self.angles);
        self.previous.copy_from_slice(&self.last_action);
        self.last_action.copy_from_slice(action);
        self.observe(observation);
        self.reward(action, ending.is_some(), rewards);
        let overflow = rewards
            .iter()
            .chain(observation.iter())
            .any(|x| !x.is_finite());
        if overflow && ending.is_none() {
            // Finite states can still give numbers beyond f32: no simulation to train on.
            ending = Some(Ending::Broken);
            self.reward(action, true, rewards);
        }
        make_finite(observation);
        make_finite(rewards);
        // The episode step keeps its rewards, as the episode contract records them.
        self.step.rewards.clear();
        self.step.rewards.extend_from_slice(rewards);
        let outcome = self.conclude(ending);
        Ok(outcome)
    }
}

/// Reads the body file named by `settings`, relative to `root`.
fn read_body(settings: &Settings, root: &Path) -> Result<Body, TaskError> {
    let path = root.join(&settings.body);
    let text = std::fs::read_to_string(&path).map_err(|source| TaskError::Read {
        path: path.clone(),
        source,
    })?;
    body::load(&text).map_err(|source| TaskError::Body { path, source })
}

/// The factory the bridge registers: parses the settings JSON and reads `settings.body`, relative
/// to the working folder, once.
///
/// # Errors
/// [`EnvError`] naming the setting or file at fault.
pub fn factory(config: &str) -> Result<Factory, EnvError> {
    factory_at(config, Path::new(""))
}

/// Like [`factory`], with the body file relative to `root` instead of the working folder.
///
/// # Errors
/// [`EnvError`] naming the setting or file at fault.
pub fn factory_at(config: &str, root: &Path) -> Result<Factory, EnvError> {
    let settings = Settings::from_json(config).map_err(|e| env_error(&e))?;
    let base = read_body(&settings, root).map_err(|e| env_error(&e))?;
    // Built once here, so that a body the task cannot use is refused before any batch.
    Standing::new(settings.clone(), base.clone()).map_err(|e| env_error(&e))?;
    Ok(Box::new(move |_index| {
        let env = Standing::new(settings.clone(), base.clone()).map_err(|e| env_error(&e))?;
        Ok(Box::new(env) as Box<dyn Environment>)
    }))
}
