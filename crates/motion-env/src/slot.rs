//! One environment of a batch with its episode counter, and the guard against panics.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::error::{Cause, Failure};
use crate::shape::Shape;
use crate::{EnvError, Environment, Outcome, episode_seed, scale_action};

/// Runs `f`; a panic becomes the text of its payload (`&str` or `String`, else `"no message"`).
pub(crate) fn guard<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|payload| message(payload.as_ref()))
}

fn message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "no message".to_owned())
}

/// Runs a call of an environment and turns an error or a panic into a cause.
pub(crate) fn run<T>(f: impl FnOnce() -> Result<T, EnvError>) -> Result<T, Cause> {
    match guard(f) {
        Ok(result) => result.map_err(Cause::Error),
        Err(text) => Err(Cause::Panic(text)),
    }
}

/// The parts of the output arrays that belong to one environment.
pub(crate) struct Row<'a> {
    /// The policy's output for this environment.
    pub(crate) output: &'a [f32],
    pub(crate) observation: &'a mut [f32],
    pub(crate) terms: &'a mut [f32],
    pub(crate) reward: &'a mut f64,
    pub(crate) terminated: &'a mut bool,
    pub(crate) truncated: &'a mut bool,
    pub(crate) final_observation: &'a mut [f32],
}

/// An environment, the counter of its episodes and the seed and step of the current one.
pub(crate) struct Slot {
    pub(crate) index: usize,
    pub(crate) env: Box<dyn Environment>,
    pub(crate) next_episode: u64,
    seed: u64,
    step: u64,
    action: Vec<f32>,
}

impl Slot {
    pub(crate) fn new(index: usize, env: Box<dyn Environment>, action_size: usize) -> Self {
        Self {
            index,
            env,
            next_episode: 0,
            seed: 0,
            step: 0,
            action: vec![0.0; action_size],
        }
    }

    fn failure(&self, cause: Cause) -> Failure {
        Failure {
            env: self.index,
            seed: self.seed,
            step: self.step,
            cause,
        }
    }

    /// Starts the next episode; the counter rises also when this fails.
    pub(crate) fn start_episode(
        &mut self,
        shape: &Shape,
        base_seed: u64,
        observation: &mut [f32],
    ) -> Result<(), Failure> {
        let index = u64::try_from(self.index).unwrap_or(u64::MAX);
        self.seed = episode_seed(base_seed, index, self.next_episode);
        self.next_episode = self.next_episode.saturating_add(1);
        self.step = 0;
        let env = &mut self.env;
        let seed = self.seed;
        run(|| env.reset(seed, observation))
            .and_then(|()| shape.check_observation(observation))
            .map_err(|cause| self.failure(cause))
    }

    /// Steps once, and on an end starts the next episode; returns whether the episode ended.
    pub(crate) fn step(
        &mut self,
        shape: &Shape,
        base_seed: u64,
        row: &mut Row<'_>,
    ) -> Result<bool, Failure> {
        self.step = self.step.saturating_add(1);
        let outcome = self
            .advance(shape, row.output, row.observation, row.terms)
            .map_err(|cause| self.failure(cause))?;
        *row.reward = row.terms.iter().map(|&term| f64::from(term)).sum();
        *row.terminated = outcome == Outcome::Terminated;
        *row.truncated = outcome == Outcome::Truncated;
        if outcome == Outcome::Running {
            return Ok(false);
        }
        row.final_observation.copy_from_slice(row.observation);
        self.start_episode(shape, base_seed, row.observation)?;
        Ok(true)
    }

    /// Scales the action, steps the environment and checks what it wrote.
    fn advance(
        &mut self,
        shape: &Shape,
        output: &[f32],
        observation: &mut [f32],
        terms: &mut [f32],
    ) -> Result<Outcome, Cause> {
        scale_action(&shape.layout, output, &mut self.action)
            .map_err(|error| Cause::Error(EnvError::new(error.to_string())))?;
        let (env, action) = (&mut self.env, &self.action);
        let outcome = run(|| env.step(action, observation, terms))?;
        shape.check_observation(observation)?;
        shape.check_rewards(terms)?;
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::guard;

    #[test]
    fn a_panic_message_is_a_str_or_a_string_else_no_message() {
        assert_eq!(guard(|| 5), Ok(5));
        let texts = [
            guard(|| std::panic::resume_unwind(Box::new("a str"))),
            guard(|| std::panic::resume_unwind(Box::new(String::from("a string")))),
            guard(|| std::panic::resume_unwind(Box::new(7_u8))),
        ]
        .map(|r: Result<(), String>| r.unwrap_err());
        assert_eq!(texts, ["a str", "a string", "no message"]);
    }
}
