//! Shared test code: a synthetic environment (`Counter`) that does what a script tells it, and a
//! `Rig` that owns the arrays of a batch. Nothing here is a real task.

use std::panic::resume_unwind;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use motion_env::{
    Batch, BatchError, EnvError, Environment, Factory, Outcome, StepOutput, episode_seed,
};
use motion_formats::layout::{Action, Layout, Observation, Unit};
use motion_formats::physics::PhysicsSettings;
use motion_formats::{FormatName, FormatVersion};

/// What an environment does in a step; at step 0 it is what the reset does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Run,
    Terminate,
    Truncate,
    Error,
    Panic,
    NanObservation,
    NanReward,
    NanAndTerminate,
}

impl Script {
    /// Every script: a test binary that builds only some of them still compiles all.
    pub const ALL: [Self; 8] = [
        Self::Run,
        Self::Terminate,
        Self::Truncate,
        Self::Error,
        Self::Panic,
        Self::NanObservation,
        Self::NanReward,
        Self::NanAndTerminate,
    ];
}

/// `(environment, resets since built, step)`. The resets count the current episode, so it is 1 in
/// the first episode; the step is 1 in the first step and 0 in the reset.
pub type ScriptFn = fn(usize, u64, u64) -> Script;

/// How often the factory built and the environments stepped, over all environments.
#[derive(Debug, Default)]
pub struct Probe {
    pub builds: AtomicUsize,
    pub steps: AtomicUsize,
}

impl Probe {
    pub fn builds(&self) -> usize {
        self.builds.load(Ordering::SeqCst)
    }

    pub fn steps(&self) -> usize {
        self.steps.load(Ordering::SeqCst)
    }
}

/// The layout of `Counter`: three observation numbers and one action in -1..1.
pub fn layout() -> Layout {
    Layout {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: "counter".to_owned(),
        layout_version: 1,
        observations: vec![Observation {
            name: "state".to_owned(),
            size: 3,
            unit: Unit::One,
            components: ["seed", "step", "action"].map(str::to_owned).to_vec(),
            description: "Synthetic: low 16 bits of the seed, the step, the last action."
                .to_owned(),
        }],
        actions: vec![Action {
            name: "drive".to_owned(),
            size: 1,
            unit: Unit::One,
            components: vec!["x".to_owned()],
            low: vec![-1.0],
            high: vec![1.0],
            description: "Synthetic.".to_owned(),
        }],
    }
}

/// Observation `[low 16 bits of the seed, step, action]`, terms `alive` = 1 and `effort` = -action.
pub struct Counter {
    index: usize,
    script: ScriptFn,
    layout: Layout,
    terms: Vec<String>,
    probe: Arc<Probe>,
    resets: u64,
    step: u64,
    seed: u64,
}

impl Counter {
    pub fn new(index: usize, script: ScriptFn, probe: Arc<Probe>) -> Self {
        Self {
            index,
            script,
            layout: layout(),
            terms: vec!["alive".to_owned(), "effort".to_owned()],
            probe,
            resets: 0,
            step: 0,
            seed: 0,
        }
    }

    fn write(&self, observation: &mut [f32], action: f32, script: Script) {
        #[expect(clippy::cast_precision_loss, reason = "a number below 2^24 is exact")]
        let seed = (self.seed & 0xffff) as f32;
        #[expect(clippy::cast_precision_loss, reason = "a step below 2^24 is exact")]
        let step = self.step as f32;
        observation.copy_from_slice(&[seed, step, action]);
        if matches!(script, Script::NanObservation | Script::NanAndTerminate) {
            observation[1] = f32::NAN;
        }
    }

    fn act(script: Script) -> Result<(), EnvError> {
        debug_assert!(Script::ALL.contains(&script), "an unknown script");
        match script {
            Script::Error => Err(EnvError::new("scripted error")),
            Script::Panic => resume_unwind(Box::new("scripted panic")),
            _ => Ok(()),
        }
    }
}

impl Environment for Counter {
    fn layout(&self) -> &Layout {
        &self.layout
    }

    fn reward_terms(&self) -> &[String] {
        &self.terms
    }

    fn physics(&self) -> Option<&PhysicsSettings> {
        None
    }

    fn reset(&mut self, seed: u64, observation: &mut [f32]) -> Result<(), EnvError> {
        self.resets += 1;
        self.step = 0;
        self.seed = seed;
        let script = (self.script)(self.index, self.resets, 0);
        Self::act(script)?;
        self.write(observation, 0.0, script);
        Ok(())
    }

    fn step(
        &mut self,
        action: &[f32],
        observation: &mut [f32],
        rewards: &mut [f32],
    ) -> Result<Outcome, EnvError> {
        self.step += 1;
        self.probe.steps.fetch_add(1, Ordering::SeqCst);
        let script = (self.script)(self.index, self.resets, self.step);
        Self::act(script)?;
        self.write(observation, action[0], script);
        rewards.copy_from_slice(&[1.0, -action[0]]);
        if matches!(script, Script::NanReward) {
            rewards[0] = f32::NAN;
        }
        Ok(match script {
            Script::Terminate | Script::NanAndTerminate => Outcome::Terminated,
            Script::Truncate => Outcome::Truncated,
            _ => Outcome::Running,
        })
    }
}

/// A factory of `Counter`s that counts its builds in `probe`.
pub fn probed(script: ScriptFn, probe: &Arc<Probe>) -> Factory {
    let probe = Arc::clone(probe);
    Box::new(move |index| {
        probe.builds.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(Counter::new(index, script, Arc::clone(&probe))))
    })
}

/// A batch with the arrays of its output.
pub struct Rig {
    pub batch: Batch,
    pub observations: Vec<f32>,
    pub reward_terms: Vec<f32>,
    pub rewards: Vec<f64>,
    pub terminated: Vec<bool>,
    pub truncated: Vec<bool>,
    pub finals: Vec<f32>,
}

impl Rig {
    pub fn new(batch: Batch) -> Self {
        let n = batch.num_envs();
        Self {
            batch,
            observations: vec![0.0; 3 * n],
            reward_terms: vec![0.0; 2 * n],
            rewards: vec![0.0; n],
            terminated: vec![false; n],
            truncated: vec![false; n],
            finals: vec![0.0; 3 * n],
        }
    }

    pub fn reset(&mut self, seed: Option<u64>) -> Result<(), BatchError> {
        self.batch.reset(seed, &mut self.observations)
    }

    /// One step with `actions` (one number per environment).
    pub fn step(&mut self, actions: &[f32]) -> Result<bool, BatchError> {
        self.batch.step(
            actions,
            StepOutput {
                observations: &mut self.observations,
                reward_terms: &mut self.reward_terms,
                rewards: &mut self.rewards,
                terminated: &mut self.terminated,
                truncated: &mut self.truncated,
                final_observations: &mut self.finals,
            },
        )
    }

    /// The observation row of an environment.
    pub fn row(&self, env: usize) -> &[f32] {
        &self.observations[3 * env..3 * env + 3]
    }

    /// The final row of an environment.
    pub fn final_row(&self, env: usize) -> &[f32] {
        &self.finals[3 * env..3 * env + 3]
    }
}

/// The first observation number of an episode: the low 16 bits of its seed.
pub fn seed_number(base: u64, env: usize, episode: u64) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "a number below 2^24 is exact")]
    let number = (episode_seed(base, env as u64, episode) & 0xffff) as f32;
    number
}

/// A script that never does anything.
pub fn run(_: usize, _: u64, _: u64) -> Script {
    Script::Run
}
