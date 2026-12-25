//! One episode played to a trace, and the comparison of two traces.

use crate::error::Cause;
use crate::shape::Shape;
use crate::slot::run;
use crate::{Environment, Outcome, scale_action};

use super::{Violation, changed};

/// The most steps of an episode that is played.
const MAX_STEPS: u64 = 64;

/// What the environment wrote in one call, as bits so that equal means equal bit for bit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Frame {
    observation: Vec<u32>,
    rewards: Vec<u32>,
    outcome: Option<Outcome>,
}

/// Where two traces first differ: the step (0 is the reset) and what differs.
pub(super) struct Difference {
    pub(super) step: u64,
    pub(super) what: &'static str,
}

fn bits(numbers: &[f32]) -> Vec<u32> {
    numbers.iter().map(|x| x.to_bits()).collect()
}

fn failed(step: u64, cause: Cause) -> Violation {
    Violation::Failed { step, cause }
}

/// A NaN filler that is still there means the environment did not write that element.
fn check_written(filler: f32, what: &'static str, numbers: &[f32]) -> Result<(), Violation> {
    if filler.is_nan() && numbers.iter().any(|x| x.is_nan()) {
        return Err(Violation::NotWritten { what });
    }
    Ok(())
}

/// The action of `step`: every component sweeps -1 to 1 in a fixed pattern, shifted per component.
#[expect(clippy::cast_precision_loss, reason = "a small number is exact")]
fn sweep(step: u64, size: usize) -> Vec<f32> {
    (0..size)
        .map(|component| {
            let phase = (step * 7 + component as u64 * 3) % 11;
            phase as f32 / 5.0 - 1.0
        })
        .collect()
}

/// What the buffers hold before each call of an episode, one number for each buffer.
#[derive(Debug, Clone, Copy)]
pub(super) struct Fillers {
    pub(super) observation: f32,
    pub(super) rewards: f32,
}

impl Fillers {
    /// The same number in both buffers.
    pub(super) fn both(filler: f32) -> Self {
        Self {
            observation: filler,
            rewards: filler,
        }
    }
}

/// The buffers of one episode, filled with the fillers before every call.
struct Buffers {
    fillers: Fillers,
    observation: Vec<f32>,
    rewards: Vec<f32>,
}

impl Buffers {
    fn new(shape: &Shape, fillers: Fillers) -> Self {
        Self {
            fillers,
            observation: vec![fillers.observation; shape.observation_size],
            rewards: vec![fillers.rewards; shape.reward_terms.len()],
        }
    }

    fn refill(&mut self) {
        self.observation.fill(self.fillers.observation);
        self.rewards.fill(self.fillers.rewards);
    }

    /// Checks what a call left in the buffers and records it.
    fn inspect(
        &self,
        shape: &Shape,
        step: u64,
        outcome: Option<Outcome>,
    ) -> Result<Frame, Violation> {
        check_written(self.fillers.observation, "observation", &self.observation)?;
        if outcome.is_some() {
            check_written(self.fillers.rewards, "rewards", &self.rewards)?;
        }
        shape
            .check_observation(&self.observation)
            .map_err(|cause| failed(step, cause))?;
        if outcome.is_some() {
            shape
                .check_rewards(&self.rewards)
                .map_err(|cause| failed(step, cause))?;
        }
        Ok(Frame {
            observation: bits(&self.observation),
            rewards: if outcome.is_some() {
                bits(&self.rewards)
            } else {
                Vec::new()
            },
            outcome,
        })
    }
}

/// Runs a call of an environment; with `hop` on a thread of its own, so that two calls of one
/// episode never share a thread, as the calls of a batch may not.
fn call<T: Send>(hop: bool, f: impl FnOnce() -> Result<T, Cause> + Send) -> Result<T, Cause> {
    if !hop {
        return f();
    }
    std::thread::scope(|scope| {
        scope
            .spawn(f)
            .join()
            .unwrap_or_else(|_| Err(Cause::Panic("the thread of the call panicked".to_owned())))
    })
}

/// Plays one episode of `seed`, up to its end or 64 steps, with `fillers` in the buffers and,
/// when `hop` is set, every call on another thread.
pub(super) fn play(
    env: &mut dyn Environment,
    shape: &Shape,
    seed: u64,
    fillers: Fillers,
    hop: bool,
) -> Result<Vec<Frame>, Violation> {
    let mut buffers = Buffers::new(shape, fillers);
    call(hop, || run(|| env.reset(seed, &mut buffers.observation)))
        .map_err(|cause| failed(0, cause))?;
    shape.check(0, env).map_err(changed)?;
    let mut frames = vec![buffers.inspect(shape, 0, None)?];
    let mut action = vec![0.0; shape.action_size];
    for step in 1..=MAX_STEPS {
        scale_action(&shape.layout, &sweep(step, shape.action_size), &mut action)
            .map_err(|error| failed(step, Cause::Error(crate::EnvError::new(error.to_string()))))?;
        buffers.refill();
        let outcome = call(hop, || {
            run(|| env.step(&action, &mut buffers.observation, &mut buffers.rewards))
        })
        .map_err(|cause| failed(step, cause))?;
        shape.check(0, env).map_err(changed)?;
        frames.push(buffers.inspect(shape, step, Some(outcome))?);
        if outcome != Outcome::Running {
            break;
        }
    }
    Ok(frames)
}

/// The first difference between two traces, if any.
pub(super) fn first_difference(a: &[Frame], b: &[Frame]) -> Option<Difference> {
    for (step, (x, y)) in (0_u64..).zip(a.iter().zip(b)) {
        if x.observation != y.observation {
            return Some(Difference {
                step,
                what: "observation",
            });
        }
        if x.rewards != y.rewards {
            return Some(Difference {
                step,
                what: "rewards",
            });
        }
        if x.outcome != y.outcome {
            return Some(Difference {
                step,
                what: "outcome",
            });
        }
    }
    (a.len() != b.len()).then(|| Difference {
        step: u64::try_from(a.len().min(b.len())).unwrap_or(u64::MAX),
        what: "length",
    })
}
