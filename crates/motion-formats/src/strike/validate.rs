//! The rules of a strike report that a parser cannot see.

use std::collections::HashMap;

use super::{Attempt, Detection, Strike, Strikes};
use crate::checks::{Checks, is_unit};
use crate::error::FormatError;

/// How far below `min_speed` a speed may be and still count: the rounding of `f32` files.
const SPEED_TOLERANCE: f64 = 1e-4;

/// Checks every rule of §6.5 and reports every broken one. The order of the strikes, their gap and
/// their speed are checked only for a report without `attempts`; an empty list of attempts is a
/// report with attempts.
///
/// # Errors
/// [`FormatError::Invalid`] with one problem per broken rule.
pub fn validate(strikes: &Strikes) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    checks.not_empty("episode", &strikes.episode);
    let detection = &strikes.detection;
    checks.not_negative("detection.min_speed", detection.min_speed);
    checks.require(
        detection.window >= 1,
        "detection.window",
        "must be 1 or more",
    );
    let attempts = strikes.attempts.as_deref();
    for (index, attempt) in attempts.unwrap_or_default().iter().enumerate() {
        attempt_rules(&mut checks, index, attempt);
    }
    let mut seen = Seen::default();
    for (index, strike) in strikes.strikes.iter().enumerate() {
        strike_rules(&mut checks, index, strike, detection);
        match attempts {
            Some(attempts) => attempt_link(&mut checks, index, strike, attempts, &mut seen),
            None => search_rules(&mut checks, index, strike, detection, &mut seen),
        }
    }
    checks.finish()
}

fn attempt_rules(checks: &mut Checks, index: usize, attempt: &Attempt) {
    let at = format_args!("attempts[{index}]");
    checks.not_empty(format_args!("{at}.part"), &attempt.part);
    checks.require(
        attempt.last_step >= attempt.first_step,
        format_args!("{at}.last_step"),
        "must not be before first_step",
    );
}

/// What the strikes before the one being checked have shown.
#[derive(Default)]
struct Seen<'a> {
    /// The last strike of each part, by name: its step.
    last_step_of: HashMap<&'a str, u32>,
    /// The step of the strike before, whichever part.
    previous_step: Option<u32>,
    /// Which attempts have a strike.
    attempts: Vec<u32>,
}

/// The rules every strike has, with or without attempts.
fn strike_rules(checks: &mut Checks, index: usize, strike: &Strike, detection: &Detection) {
    let at = format_args!("strikes[{index}]");
    checks.not_empty(format_args!("{at}.part"), &strike.part);
    checks.require(
        strike.step >= detection.window,
        format_args!("{at}.step"),
        "must not be in the first window steps",
    );
    checks.finite(format_args!("{at}.velocity"), &strike.velocity);
    checks.finite(
        format_args!("{at}.momentum_change"),
        &strike.momentum_change,
    );
    checks.finite(
        format_args!("{at}.relative_velocity"),
        &strike.relative_velocity,
    );
    checks.unit_vector(format_args!("{at}.direction"), &strike.direction);
    checks.not_negative(format_args!("{at}.helper_share"), strike.helper_share);
    // The dot product only means something for a unit direction and finite numbers.
    if is_unit(&strike.direction) && strike.relative_velocity.iter().all(|v| v.is_finite()) {
        checks.require(
            dot(&strike.relative_velocity, &strike.direction) > 0.0,
            format_args!("{at}.relative_velocity"),
            "must extend: positive along the direction",
        );
    }
}

/// A report with attempts: each strike belongs to one attempt, and each attempt has one.
fn attempt_link(
    checks: &mut Checks,
    index: usize,
    strike: &Strike,
    attempts: &[Attempt],
    seen: &mut Seen<'_>,
) {
    let at = format_args!("strikes[{index}]");
    let Some(number) = strike.attempt else {
        checks.require(
            false,
            format_args!("{at}.attempt"),
            "must be set when there are attempts",
        );
        return;
    };
    let Some(attempt) = usize::try_from(number).ok().and_then(|n| attempts.get(n)) else {
        checks.require(
            false,
            format_args!("{at}.attempt"),
            "must be an index of attempts",
        );
        return;
    };
    checks.require(
        !seen.attempts.contains(&number),
        format_args!("{at}.attempt"),
        "must not repeat: an attempt has one strike",
    );
    seen.attempts.push(number);
    checks.require(
        strike.part == attempt.part,
        format_args!("{at}.part"),
        "must be the part of the attempt",
    );
    // An attempt that ends before it starts has no steps; it is reported by itself.
    if attempt.first_step <= attempt.last_step {
        checks.require(
            (attempt.first_step..=attempt.last_step).contains(&strike.step),
            format_args!("{at}.step"),
            "must be within the steps of the attempt",
        );
    }
}

/// A report without attempts: no index, steps in order, parts apart, and fast enough.
fn search_rules<'a>(
    checks: &mut Checks,
    index: usize,
    strike: &'a Strike,
    detection: &Detection,
    seen: &mut Seen<'a>,
) {
    let at = format_args!("strikes[{index}]");
    checks.require(
        strike.attempt.is_none(),
        format_args!("{at}.attempt"),
        "must not be set without attempts",
    );
    checks.require(
        seen.previous_step
            .is_none_or(|before| before <= strike.step),
        format_args!("{at}.step"),
        "must not be before the strike before",
    );
    if let Some(&before) = seen.last_step_of.get(strike.part.as_str()) {
        checks.require(
            strike.step.abs_diff(before) >= detection.min_gap,
            format_args!("{at}.step"),
            "must be min_gap steps from the strike before of its part",
        );
    }
    seen.previous_step = Some(strike.step);
    seen.last_step_of.insert(&strike.part, strike.step);
    if detection.min_speed.is_finite() && strike.relative_velocity.iter().all(|v| v.is_finite()) {
        let speed = dot(&strike.relative_velocity, &strike.relative_velocity).sqrt();
        checks.require(
            speed >= f64::from(detection.min_speed) - SPEED_TOLERANCE,
            format_args!("{at}.relative_velocity"),
            "must be at least min_speed",
        );
    }
}

/// The dot product, in `f64` so that large `f32` values cannot overflow it early.
fn dot(a: &[f32; 3], b: &[f32; 3]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(&x, &y)| f64::from(x) * f64::from(y))
        .sum()
}
