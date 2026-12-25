//! What can go wrong in a batch, with texts that name environment, episode, step and number.

use motion_formats::FormatError;

use crate::EnvError;

/// Why an environment failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Cause {
    /// The environment returned an error.
    #[error("{0}")]
    Error(EnvError),
    /// The environment panicked; the text is the panic's message.
    #[error("panicked: {0}")]
    Panic(String),
    /// A number of the observation is not finite.
    #[error("the observation is not finite in term `{term}`, component `{component}`")]
    Observation {
        /// The observation term.
        term: String,
        /// The component of the term.
        component: String,
    },
    /// A reward term is not finite.
    #[error("the reward is not finite in term `{term}`")]
    Reward {
        /// The reward term.
        term: String,
    },
}

/// A failed environment: which one, in which episode and step, and why.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("environment {env}, episode seed {seed}, step {step}: {cause}")]
pub struct Failure {
    /// The index of the environment.
    pub env: usize,
    /// The seed of the episode that failed.
    pub seed: u64,
    /// The step in the episode, counted from 1; 0 is the reset.
    pub step: u64,
    /// What went wrong.
    pub cause: Cause,
}

/// Why a batch could not be built, reset or stepped.
#[derive(Debug, thiserror::Error)]
pub enum BatchError {
    /// The batch has no environment.
    #[error("a batch needs at least one environment")]
    NoEnvironments,
    /// The batch has no thread.
    #[error("a batch needs at least one thread")]
    NoThreads,
    /// The arrays of the batch would be larger than memory can address.
    #[error("the batch is too large: its arrays do not fit in memory")]
    TooLarge,
    /// The pool of threads could not be built.
    #[error("the thread pool could not be built: {0}")]
    Pool(rayon::ThreadPoolBuildError),
    /// The layout is invalid.
    #[error("the layout is invalid: {0}")]
    Layout(FormatError),
    /// The physics settings are invalid.
    #[error("the physics settings are invalid: {0}")]
    Physics(FormatError),
    /// The environments have no reward term.
    #[error("the environments have no reward terms")]
    NoRewardTerms,
    /// A reward term has an empty name or a name that is listed twice.
    #[error("reward term {index} has an empty or a double name")]
    RewardTermName {
        /// The index of the term.
        index: usize,
    },
    /// An environment differs from the first one.
    #[error("environment {env} differs from environment 0 in its {what}")]
    Mismatch {
        /// The index of the environment.
        env: usize,
        /// `"layout"`, `"reward terms"` or `"physics settings"`.
        what: &'static str,
    },
    /// The factory failed or panicked.
    #[error("environment {env} could not be built: {cause}")]
    Build {
        /// The index of the environment.
        env: usize,
        /// What went wrong.
        cause: Cause,
    },
    /// An array has the wrong length.
    #[error("{what} has {found} numbers, {expected} are needed")]
    Size {
        /// Which array.
        what: &'static str,
        /// The length it needs.
        expected: usize,
        /// The length it has.
        found: usize,
    },
    /// An action is not finite.
    #[error(
        "the action of environment {env} is not finite in term `{term}`, component `{component}`"
    )]
    Action {
        /// The index of the environment.
        env: usize,
        /// The action term.
        term: String,
        /// The component of the term.
        component: String,
    },
    /// `step` was called before `reset`.
    #[error("the batch has not been reset")]
    NotReset,
    /// `reset` without a seed was called before any seed was given.
    #[error("the batch has no seed yet: the first reset needs one")]
    NoSeed,
    /// An environment failed in this call.
    #[error("{0}")]
    Failed(Failure),
    /// An environment failed in an earlier call; the batch needs a `reset`.
    #[error("the batch failed earlier and needs a reset: {0}")]
    StillFailed(String),
}
