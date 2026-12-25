//! The bench of the step time (§6.7): many dolls in one world, and how long a step takes.

mod crowd;
mod plan;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use motion_formats::body::Body;
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::Measure;

use crate::SimError;
use crowd::Crowd;

pub use plan::Plan;

/// The profile this crate was built with: `release` or `debug`. A custom profile reports the one
/// it inherits from.
pub const BUILD_PROFILE: &str = env!("MOTION_BUILD_PROFILE");
/// The seed of the bumps the dolls fall on.
pub const GROUND_SEED: u64 = 7;
/// The first steps of every run, which are not timed: the dolls fall and settle.
const SETTLING_STEPS: u32 = 60;
/// Milliseconds in a second.
const MS_PER_S: f64 = 1000.0;
/// The share of the median.
const MEDIAN: f64 = 0.5;
/// The share of the 99th percentile.
const P99: f64 = 0.99;

/// How long a step took with a number of dolls in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepTime {
    /// The dolls in the world.
    pub dolls: u32,
    /// The median of the timed steps, in ms.
    pub median_ms: f64,
    /// The 99th percentile of the timed steps, in ms.
    pub p99_ms: f64,
}

/// Times the steps of a world with each number of dolls of the plan, in its order.
///
/// Each doll is the body, pushed once on the chest in the first step so that it falls. After
/// 60 steps that are not timed, `plan.steps` steps are timed. A timed step is what
/// `World::step` does, but not checking the controls and not writing the record.
///
/// # Errors
/// [`SimError::BenchPlan`] for a body without a part with the role `Chest`, [`SimError::Format`]
/// for an invalid body or a ground that is too large, as with [`World::new`](crate::World::new);
/// [`SimError::Format`] or [`SimError::Settings`] for `settings` that
/// [`physics_world`](crate::settings::physics_world) refuses.
pub fn run(
    body: &Body,
    plan: &Plan,
    settings: &PhysicsSettings,
) -> Result<Vec<StepTime>, SimError> {
    plan.dolls
        .iter()
        .map(|&dolls| time_crowd(body, dolls, plan.steps, settings))
        .collect()
}

fn time_crowd(
    body: &Body,
    dolls: u32,
    steps: u32,
    settings: &PhysicsSettings,
) -> Result<StepTime, SimError> {
    let mut crowd = Crowd::new(body, dolls, settings)?;
    for step in 0..SETTLING_STEPS {
        crowd.step(step == 0);
    }
    let mut times: Vec<f64> = (0..steps)
        .map(|_| crowd.step(false).as_secs_f64() * MS_PER_S)
        .collect();
    let at = |times: &mut [f64], share| {
        percentile(times, share).ok_or(SimError::BenchPlan {
            reason: "there are 0 steps to time",
        })
    };
    Ok(StepTime {
        dolls,
        median_ms: at(&mut times, MEDIAN)?,
        p99_ms: at(&mut times, P99)?,
    })
}

/// The values of a results file: the median and the 99th percentile for every entry, with the
/// conditions `dolls` and `build`.
#[must_use]
pub fn measures(times: &[StepTime]) -> Vec<Measure> {
    let measure = |name: &str, value: f64, dolls: u32| Measure {
        name: name.to_owned(),
        value,
        unit: "ms".to_owned(),
        conditions: Some(Conditions::new(BTreeMap::from([
            ("dolls".to_owned(), ConditionValue::Number(f64::from(dolls))),
            (
                "build".to_owned(),
                ConditionValue::Text(BUILD_PROFILE.to_owned()),
            ),
        ]))),
    };
    let both = |time: &StepTime| {
        [
            measure("step_time_median", time.median_ms, time.dolls),
            measure("step_time_p99", time.p99_ms, time.dolls),
        ]
    };
    times.iter().flat_map(both).collect()
}

/// The percentile by nearest rank: the smallest value with at least `share` of all values at or
/// below it. `share` goes from 0 to 1. Sorts the values.
///
/// A `share` below 0 gives the smallest value. A `share` above 1 gives the largest, and so does
/// NaN.
///
/// NaN sorts last, whatever its sign, so it is not lost. `None` for no values.
pub fn percentile(values: &mut [f64], share: f64) -> Option<f64> {
    values.sort_unstable_by(|a, b| a.is_nan().cmp(&b.is_nan()).then(a.total_cmp(b)));
    let count = values.len();
    // Not `share * count` rounded up: 0.07 * 100.0 is a little more than 7.
    let reached = |rank: usize| fraction(rank, count) >= share;
    let found = values.iter().zip(1..).find(|&(_, rank)| reached(rank));
    found.map(|(&value, _)| value).or(values.last().copied())
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a count below 2^53 is exact, and no slice of f64 in memory is longer"
)]
fn fraction(part: usize, whole: usize) -> f64 {
    part as f64 / whole as f64
}
