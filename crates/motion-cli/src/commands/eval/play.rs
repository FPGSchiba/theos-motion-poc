//! The play loop of every task (P12 spec, §5.1): a trained policy drives the environment it was trained in
//! until the episode ends. What an episode is made from and what is kept of it is the task's.

use motion_env::{Environment, Outcome, scale_action};
use motion_formats::episode::Step;
use motion_policy::Policy;
use motion_tasks::standing::Standing;
use motion_tasks::tracking::{Rules, Tracker};

/// An environment whose last step can be read, for a recording or a measurement.
pub trait Recorded: Environment {
    /// What the world wrote last, with the rewards.
    fn last_step(&self) -> &Step;
}

// Each calls the task's own method, which comes before the one of the trait.

impl Recorded for Standing {
    fn last_step(&self) -> &Step {
        Standing::last_step(self)
    }
}

impl<R: Rules> Recorded for Tracker<R> {
    fn last_step(&self) -> &Step {
        Tracker::last_step(self)
    }
}

/// The parts of a recording's header that come from the run, not from the episode.
#[derive(Debug, Clone)]
pub struct HeaderParts {
    /// What drove the motors: `policy <run>/<checkpoint>`.
    pub controller: String,
    /// The full git commit of the code that runs.
    pub commit: String,
}

/// Drives `env` with `policy`, whose output is scaled, until its episode ends; `each` gets every step.
/// `env` has just been reset and `observation` is what the reset wrote. It gives the number of steps,
/// the last one included.
///
/// # Errors
/// What the policy, the environment or `each` reports.
pub fn drive<E: Recorded>(
    policy: &Policy,
    env: &mut E,
    observation: &mut [f32],
    mut each: impl FnMut(&Step) -> anyhow::Result<()>,
) -> anyhow::Result<u32> {
    let layout = env.layout().clone();
    let mut action = vec![0.0; layout.action_size()];
    let mut rewards = vec![0.0; env.reward_terms().len()];
    let mut steps = 0;
    loop {
        let output = policy.act(observation)?;
        scale_action(&layout, &output, &mut action)?;
        let outcome = env.step(&action, observation, &mut rewards)?;
        steps += 1;
        each(env.last_step())?;
        if outcome != Outcome::Running {
            return Ok(steps);
        }
    }
}
