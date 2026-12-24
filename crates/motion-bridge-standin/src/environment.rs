//! The stand-in environment. Synthetic: nothing here is a real task.

use std::hint::black_box;
use std::panic::resume_unwind;

use motion_env::{EnvError, Environment, Factory, Outcome};
use motion_formats::layout::{Action, Layout, Observation, Unit};
use motion_formats::physics::{JointKind, PhysicsSettings};
use motion_formats::{FormatName, FormatVersion};

use crate::config::{Config, FaultKind, Plan};

/// Where the term `step` is in the observation, after the four numbers of `seed`.
const STEP_AT: usize = 4;

/// Reads a config and returns the factory of its stand-ins.
pub(crate) fn factory(config: &str) -> Result<Factory, EnvError> {
    let config = Config::parse(config)?;
    Ok(Box::new(move |index| {
        Ok(Box::new(Standin::new(config.plan(index)?)))
    }))
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

fn layout() -> Layout {
    Layout {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: "standin".to_owned(),
        layout_version: 1,
        observations: vec![
            Observation {
                name: "seed".to_owned(),
                size: 4,
                unit: Unit::One,
                components: names(&["bits_0", "bits_16", "bits_32", "bits_48"]),
                description: "Synthetic: the 16-bit parts of the episode seed, lowest first."
                    .to_owned(),
            },
            Observation {
                name: "step".to_owned(),
                size: 1,
                unit: Unit::One,
                components: names(&["count"]),
                description: "Synthetic: the steps made in the episode.".to_owned(),
            },
            Observation {
                name: "action".to_owned(),
                size: 2,
                unit: Unit::Newton,
                components: names(&["x", "y"]),
                description: "Synthetic: the action received, 0 after a reset.".to_owned(),
            },
        ],
        actions: vec![Action {
            name: "push".to_owned(),
            size: 2,
            unit: Unit::Newton,
            components: names(&["x", "y"]),
            low: vec![-2.0, 0.0],
            high: vec![2.0, 10.0],
            description: "Synthetic: a push on nothing.".to_owned(),
        }],
    }
}

/// Fixed settings that say they are synthetic: no Rapier world ran.
fn synthetic_physics() -> PhysicsSettings {
    PhysicsSettings {
        rapier_version: "0.0.0-synthetic".to_owned(),
        features: names(&["dim3", "f32", "std"]),
        steps_per_second: 60,
        gravity: [0.0, -9.5, 0.0],
        joints: JointKind::Impulse,
        solver_iterations: 8,
        internal_pgs_iterations: 1,
        stabilization_iterations: 2,
        warmstart_joints: true,
        max_ccd_substeps: 3,
    }
}

/// An environment whose every number follows from the seed, the step and the action.
struct Standin {
    plan: Plan,
    layout: Layout,
    reward_terms: Vec<String>,
    physics: Option<PhysicsSettings>,
    /// The resets since it was built.
    resets: u64,
    seed: u64,
    step: u64,
}

impl Standin {
    fn new(plan: Plan) -> Self {
        Self {
            physics: plan.physics.then(synthetic_physics),
            plan,
            layout: layout(),
            reward_terms: names(&["alive", "effort"]),
            resets: 0,
            seed: 0,
            step: 0,
        }
    }

    /// The fault of this step, unless it is one that ends the call here.
    fn fault(&self) -> Result<Option<FaultKind>, EnvError> {
        let fault = self.plan.fault(self.resets, self.step);
        match fault {
            Some(FaultKind::Error) => Err(EnvError::new("a fault of the stand-in")),
            // The panic of a real task, without the panic hook's text on stderr.
            Some(FaultKind::Panic) => resume_unwind(Box::new("a panic of the stand-in")),
            Some(FaultKind::NanObservation | FaultKind::NanReward) | None => Ok(fault),
        }
    }

    fn observe(
        &self,
        action: [f32; 2],
        fault: Option<FaultKind>,
        observation: &mut [f32],
    ) -> Result<(), EnvError> {
        let mut numbers = [0.0; 7];
        let bytes = self.seed.to_le_bytes();
        for (number, &part) in numbers.iter_mut().zip(bytes.as_chunks::<2>().0) {
            *number = f32::from(u16::from_le_bytes(part));
        }
        #[expect(clippy::cast_precision_loss, reason = "a step below 2^24 is exact")]
        let step = self.step as f32;
        numbers[STEP_AT] = step;
        numbers[STEP_AT + 1..].copy_from_slice(&action);
        if fault == Some(FaultKind::NanObservation) {
            numbers[STEP_AT] = f32::NAN;
        }
        fill("observation", observation, &numbers)
    }
}

/// Copies `numbers` to a slice of the bridge, which must have their length.
fn fill(what: &str, target: &mut [f32], numbers: &[f32]) -> Result<(), EnvError> {
    if target.len() != numbers.len() {
        return Err(EnvError::new(format!(
            "`{what}` has {} numbers, the stand-in writes {}",
            target.len(),
            numbers.len()
        )));
    }
    target.copy_from_slice(numbers);
    Ok(())
}

/// Computes for a fixed number of iterations; the result has no use, only the time has.
fn work(iterations: u64) {
    let mut x = 0.5_f64;
    for _ in 0..iterations {
        x = black_box(x * 0.999 + 0.001);
    }
}

impl Environment for Standin {
    fn layout(&self) -> &Layout {
        &self.layout
    }

    fn reward_terms(&self) -> &[String] {
        &self.reward_terms
    }

    fn physics(&self) -> Option<&PhysicsSettings> {
        self.physics.as_ref()
    }

    fn reset(&mut self, seed: u64, observation: &mut [f32]) -> Result<(), EnvError> {
        self.resets += 1;
        self.seed = seed;
        self.step = 0;
        let fault = self.fault()?;
        self.observe([0.0, 0.0], fault, observation)
    }

    fn step(
        &mut self,
        action: &[f32],
        observation: &mut [f32],
        rewards: &mut [f32],
    ) -> Result<Outcome, EnvError> {
        let &[x, y] = action else {
            return Err(EnvError::new(format!(
                "`action` has {} numbers, the stand-in reads 2",
                action.len()
            )));
        };
        self.step += 1;
        let fault = self.fault()?;
        work(self.plan.work);
        self.observe([x, y], fault, observation)?;
        let effort = if fault == Some(FaultKind::NanReward) {
            f32::NAN
        } else {
            -0.125 * (x.abs() + y.abs())
        };
        fill("rewards", rewards, &[1.0, effort])?;
        let ended = |after: Option<u64>| after.is_some_and(|after| self.step >= after);
        Ok(if ended(self.plan.terminate_after) {
            Outcome::Terminated
        } else if ended(self.plan.truncate_after) {
            Outcome::Truncated
        } else {
            Outcome::Running
        })
    }
}
