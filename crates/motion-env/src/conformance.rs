//! A check of whether an environment keeps the promises of [`Environment`].
//!
//! [`check`] builds environments from a factory, plays episodes of at most 64 steps for the seeds
//! 0, 1 and `u64::MAX` with actions that sweep each component's range, and compares what was
//! written bit for bit. A task's tests call it once, with the task's factory.

mod trace;

use crate::batch::build_one;
use crate::error::{BatchError, Cause};
use crate::shape::Shape;
use crate::{Environment, Factory};

use trace::{Fillers, Frame, first_difference, play};

/// The seeds of the episodes that are played.
const SEEDS: [u64; 3] = [0, 1, u64::MAX];
/// Fills the buffers in the first runs: any finite number that is not 0.
const FINITE_FILLER: f32 = 0.5;

/// A promise of the trait that an environment broke, with what was promised and what was seen.
#[derive(Debug, thiserror::Error)]
pub enum Violation {
    /// The environments are not valid or not alike; a batch refuses them too.
    #[error("the environments cannot form a batch: {0}")]
    Shape(BatchError),
    /// The layout, reward terms or physics settings changed after the environment was built.
    #[error(
        "the {what} changed while the environment ran; `layout`, `reward_terms` and `physics` \
         must never change"
    )]
    Changed {
        /// `"layout"`, `"reward terms"` or `"physics settings"`.
        what: &'static str,
    },
    /// The environment left a number of `observation` or `rewards` as it was before the call, or
    /// reads that content: its output, outcome or episode length follows what the buffer held.
    #[error(
        "what the environment did depends on what `{what}` held before the call (an element \
         was left unwritten, or the old content was read); it must write every element of \
         `observation` and `rewards` itself and never read them"
    )]
    NotWritten {
        /// `"observation"` or `"rewards"`: the buffer that was left or read.
        what: &'static str,
    },
    /// The same seed gave another episode.
    #[error(
        "the same seed gave another episode {how}, first differing at step {step} (0 is the \
         reset); `reset(seed)` alone must determine the episode"
    )]
    NotRepeated {
        /// `"after another episode"`, `"on another thread"` or `"in a fresh environment"`.
        how: &'static str,
        /// The first step that differs; 0 is the reset.
        step: u64,
    },
    /// A call failed: an error, a panic, or a number that is not finite.
    #[error("step {step} (0 is the reset) failed: {cause}")]
    Failed {
        /// The step, counted from 1; 0 is the reset.
        step: u64,
        /// What went wrong.
        cause: Cause,
    },
}

/// Maps the mismatch of a changed environment to `Changed`, anything else to `Shape`.
pub(crate) fn changed(error: BatchError) -> Violation {
    match error {
        BatchError::Mismatch { what, .. } => Violation::Changed { what },
        other => Violation::Shape(other),
    }
}

fn not_repeated(how: &'static str, a: &[Frame], b: &[Frame]) -> Result<(), Violation> {
    match first_difference(a, b) {
        None => Ok(()),
        Some(difference) => Err(Violation::NotRepeated {
            how,
            step: difference.step,
        }),
    }
}

/// Runs `f` on a thread of its own; a panic that escapes becomes a failure.
fn on_new_thread<T: Send>(f: impl FnOnce() -> Result<T, Violation> + Send) -> Result<T, Violation> {
    std::thread::scope(|scope| {
        scope.spawn(f).join().unwrap_or_else(|_| {
            Err(Violation::Failed {
                step: 0,
                cause: Cause::Panic("the thread of the check panicked".to_owned()),
            })
        })
    })
}

fn build(factory: &Factory, index: usize) -> Result<Box<dyn Environment>, Violation> {
    build_one(factory, index).map_err(Violation::Shape)
}

/// Builds a fresh environment and plays `seed` once with `fillers`, on this thread.
fn fresh(
    factory: &Factory,
    shape: &Shape,
    seed: u64,
    fillers: Fillers,
) -> Result<Vec<Frame>, Violation> {
    let mut env = build(factory, 0)?;
    play(env.as_mut(), shape, seed, fillers, false)
}

/// Like [`fresh`], but every call of the episode runs on a thread of its own.
fn fresh_hopping(
    factory: &Factory,
    shape: &Shape,
    seed: u64,
    fillers: Fillers,
) -> Result<Vec<Frame>, Violation> {
    let mut env = build(factory, 0)?;
    play(env.as_mut(), shape, seed, fillers, true)
}

/// The buffer that an episode depends on when a NaN filler changes its outcome or length: the one
/// whose NaN alone does it; `observation` when it takes both.
fn buffer_read(
    factory: &Factory,
    shape: &Shape,
    seed: u64,
    reference: &[Frame],
) -> Result<&'static str, Violation> {
    let only_rewards = Fillers {
        observation: FINITE_FILLER,
        rewards: f32::NAN,
    };
    let frames = on_new_thread(|| fresh(factory, shape, seed, only_rewards))?;
    Ok(match first_difference(reference, &frames) {
        Some(_) => "rewards",
        None => "observation",
    })
}

/// What one seed must give in a fresh environment, on a thread of its own, and on this thread.
fn check_seed(factory: &Factory, shape: &Shape, seed: u64) -> Result<Vec<Frame>, Violation> {
    let finite = Fillers::both(FINITE_FILLER);
    let reference = on_new_thread(|| fresh(factory, shape, seed, finite))?;
    let again = on_new_thread(|| fresh(factory, shape, seed, finite))?;
    not_repeated("in a fresh environment", &reference, &again)?;
    // A NaN that survives is found while playing; a difference in the bits is the same fault.
    let nan = Fillers::both(f32::NAN);
    let other_filler = on_new_thread(|| fresh(factory, shape, seed, nan))?;
    if let Some(difference) = first_difference(&reference, &other_filler) {
        let what = match difference.what {
            "observation" | "rewards" => difference.what,
            // An outcome or a length that follows the filler: some buffer was read.
            _ => buffer_read(factory, shape, seed, &reference)?,
        };
        return Err(Violation::NotWritten { what });
    }
    // Twice, so that a thread-local that counts differs the second time even if it starts at 0.
    for _ in 0..2 {
        let here = fresh(factory, shape, seed, finite)?;
        not_repeated("on another thread", &reference, &here)?;
    }
    // Every call of an episode on a thread of its own, as a batch may move its environments.
    let hopping = fresh_hopping(factory, shape, seed, finite)?;
    not_repeated("on another thread", &reference, &hopping)?;
    Ok(reference)
}

/// Checks that environments of `factory` keep the promises of
/// [`Environment`].
///
/// # Errors
/// The first [`Violation`] found; its text says what the trait promises and what was seen.
pub fn check(factory: &Factory) -> Result<(), Violation> {
    let first = build(factory, 0)?;
    let shape = Shape::of(first.as_ref()).map_err(Violation::Shape)?;
    let second = build(factory, 1)?;
    shape.check(1, second.as_ref()).map_err(Violation::Shape)?;
    drop((first, second));
    let mut references = Vec::with_capacity(SEEDS.len());
    for seed in SEEDS {
        references.push(check_seed(factory, &shape, seed)?);
    }
    // One environment that plays every seed twice: nothing of an earlier episode may show.
    let mut env = build(factory, 0)?;
    for round in 0..2 {
        for (seed, reference) in SEEDS.into_iter().zip(&references) {
            let frames = play(
                env.as_mut(),
                &shape,
                seed,
                Fillers::both(FINITE_FILLER),
                false,
            )?;
            // The first episode of a fresh environment is what the reference was.
            if round > 0 || seed != SEEDS[0] {
                not_repeated("after another episode", reference, &frames)?;
            }
        }
    }
    Ok(())
}
