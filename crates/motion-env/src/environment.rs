//! The environment trait.

use motion_formats::layout::Layout;
use motion_formats::physics::PhysicsSettings;

/// Why an environment could not be built, reset or stepped, as text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct EnvError(String);

impl EnvError {
    /// An error with the given message.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

/// How an episode stands after a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The episode goes on.
    Running,
    /// The episode ended inside the task, such as a fall.
    Terminated,
    /// The episode ended from outside, such as the time limit.
    Truncated,
}

/// Builds the environment with the given index; every environment of a factory has the same
/// layout, reward terms and physics settings.
pub type Factory = Box<dyn Fn(usize) -> Result<Box<dyn Environment>, EnvError> + Send + Sync>;

/// One environment: an episode that is reset and stepped.
///
/// What an implementation promises:
///
/// - `reset(seed)` alone determines the episode: nothing of an earlier episode, no other source
///   of randomness, no clock, no thread-local or global state. The environment makes its own
///   generator from the seed.
/// - It is moved between threads, but only one thread uses it at a time.
/// - `action` is finite, clipped and in the units of the layout: the batch refuses a non-finite
///   action before anything steps. The content of `observation` and `rewards` before a call has no
///   meaning; the environment writes every element.
/// - Every number written is finite, also in the step that ends the episode and after `reset`. A
///   simulation state that is not finite ends the episode as [`Outcome::Terminated`], with finite
///   numbers, and is not an error.
/// - An `Err`, a panic or a non-finite number fails the whole batch until the next `reset`, which
///   builds every environment anew.
/// - [`layout`](Self::layout), [`reward_terms`](Self::reward_terms) and
///   [`physics`](Self::physics) never change, and are equal for every environment of a factory.
/// - The environment decides when an episode ends. [`Outcome::Terminated`] is an end inside the
///   task, such as a fall; [`Outcome::Truncated`] is an end from outside, such as the time limit.
///   If both hold, it is `Terminated`.
///
/// The tests of every task call [`conformance::check`](crate::conformance::check).
pub trait Environment: Send {
    /// What the environment reads and writes, term by term.
    fn layout(&self) -> &Layout;

    /// The names of the reward terms, in the order of `rewards` in [`step`](Self::step).
    fn reward_terms(&self) -> &[String];

    /// The physics settings of the Rapier world; `None` when no Rapier world takes part.
    fn physics(&self) -> Option<&PhysicsSettings>;

    /// Starts an episode from `seed` and writes its first observation.
    ///
    /// # Errors
    /// [`EnvError`] when the episode cannot start, or `observation` has the wrong length.
    fn reset(&mut self, seed: u64, observation: &mut [f32]) -> Result<(), EnvError>;

    /// Advances the episode by one step and writes the observation and one reward per term.
    ///
    /// # Errors
    /// [`EnvError`] when the step cannot be made, or a slice has the wrong length.
    fn step(
        &mut self,
        action: &[f32],
        observation: &mut [f32],
        rewards: &mut [f32],
    ) -> Result<Outcome, EnvError>;
}
