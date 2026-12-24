//! The config of the stand-in, as JSON text.

use std::num::NonZeroU64;

use motion_env::EnvError;
use serde::Deserialize;

/// What the stand-in does beyond counting steps.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Config {
    /// The step in which an episode ends as terminated.
    terminate_after: Option<PerEnvironment>,
    /// The step in which an episode ends as truncated.
    truncate_after: Option<PerEnvironment>,
    /// The iterations of work per step.
    pub(crate) work: u64,
    /// Whether the environments report (synthetic) physics settings.
    physics: bool,
    /// The faults of all environments.
    faults: Vec<Fault>,
}

/// A number of steps for all environments, or one or none for each.
#[derive(Debug, Clone, Deserialize)]
#[serde(
    untagged,
    expecting = "expected a number above 0, or a list with one or null per environment"
)]
enum PerEnvironment {
    All(NonZeroU64),
    Each(Vec<Option<NonZeroU64>>),
}

/// A fault of one environment.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fault {
    /// The index of the environment.
    env: usize,
    /// The step in the episode; 0 is the reset.
    step: u64,
    /// What happens.
    kind: FaultKind,
    /// The number of resets since the environment was built, this one included; absent means
    /// every one.
    reset: Option<NonZeroU64>,
}

/// What goes wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FaultKind {
    /// The call returns an error.
    Error,
    /// The call panics.
    Panic,
    /// The observation term `step` is NaN.
    NanObservation,
    /// The reward term `effort` is NaN.
    NanReward,
}

/// The part of the config that one environment needs.
#[derive(Debug, Clone)]
pub(crate) struct Plan {
    pub(crate) terminate_after: Option<u64>,
    pub(crate) truncate_after: Option<u64>,
    pub(crate) work: u64,
    pub(crate) physics: bool,
    faults: Vec<Fault>,
}

impl Config {
    /// Reads the config from JSON text.
    pub(crate) fn parse(text: &str) -> Result<Self, EnvError> {
        let config: Self = serde_json::from_str(text)
            .map_err(|error| EnvError::new(format!("the config is not valid: {error}")))?;
        let is_reward_at_reset =
            |fault: &Fault| fault.step == 0 && fault.kind == FaultKind::NanReward;
        if config.faults.iter().any(is_reward_at_reset) {
            return Err(EnvError::new(
                "the config is not valid: a reset (step 0) has no reward that could be NaN",
            ));
        }
        Ok(config)
    }

    /// The plan of environment `index`; an error when a list has no entry for it.
    pub(crate) fn plan(&self, index: usize) -> Result<Plan, EnvError> {
        Ok(Plan {
            terminate_after: steps(self.terminate_after.as_ref(), "terminate_after", index)?,
            truncate_after: steps(self.truncate_after.as_ref(), "truncate_after", index)?,
            work: self.work,
            physics: self.physics,
            faults: self
                .faults
                .iter()
                .filter(|fault| fault.env == index)
                .cloned()
                .collect(),
        })
    }
}

fn steps(
    setting: Option<&PerEnvironment>,
    key: &str,
    index: usize,
) -> Result<Option<u64>, EnvError> {
    let steps = match setting {
        None => None,
        Some(PerEnvironment::All(steps)) => Some(*steps),
        Some(PerEnvironment::Each(list)) => *list.get(index).ok_or_else(|| {
            EnvError::new(format!(
                "`{key}` lists {} environments, there is none for environment {index}",
                list.len()
            ))
        })?,
    };
    Ok(steps.map(NonZeroU64::get))
}

impl Plan {
    /// The fault in `step` of the episode that the `resets`-th reset started, if there is one.
    pub(crate) fn fault(&self, resets: u64, step: u64) -> Option<FaultKind> {
        self.faults
            .iter()
            .find(|fault| {
                fault.step == step && fault.reset.is_none_or(|reset| reset.get() == resets)
            })
            .map(|fault| fault.kind)
    }
}
