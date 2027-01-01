//! Where the values of each measure are in the files. One function per entry of the table; the
//! numbers go to [`rules`](super::rules).

use motion_formats::results::Measure;

use super::{Verdict, rules};
use crate::error::CompareError;
use crate::find::{describe, one, one_without};
use crate::inputs::{Inputs, Source};
use crate::look::Judgement;

/// The texts that some conditions of a value must have.
type Point = &'static [(&'static str, &'static str)];

/// The 100 punches of R1. Both hands have values there; the clip punches with the right one.
const STARTS: Point = &[("scene", "walk-punch-starts")];
const PUNCHES: Point = &[("scene", "walk-punch-starts"), ("part", "right_hand")];

/// The groups of R3 that are judged, all of the learned policy.
const BUMPS: Point = &[("controller", "policy"), ("scenes", "bumps")];
const WALKS: Point = &[("controller", "policy"), ("scenes", "walks")];
const SHOVES: Point = &[("controller", "policy"), ("scenes", "shoves")];
const GENERATED_SHOVES: Point = &[("controller", "policy"), ("scenes", "generated-shoves")];

/// The strikes of R4 that are judged, all of the learned policy, which strikes with the right hand.
const STRIKES: Point = &[("controller", "policy")];
const STRIKER: Point = &[("controller", "policy"), ("part", "right_hand")];

/// The number of episodes that the limit of R2 is for.
const R2_EPISODES: f64 = 100.0;

/// The number of strikes that the limits of R4 are for.
const R4_STRIKES: f64 = 100.0;

/// One value and what it says.
pub(super) struct Reading {
    pub value: Measure,
    pub limit_value: Option<f64>,
    pub verdict: Verdict,
}

type Readings = Result<Vec<Reading>, CompareError>;

fn reading(value: &Measure, verdict: Verdict) -> Reading {
    Reading {
        value: value.clone(),
        limit_value: None,
        verdict,
    }
}

/// Without a usable setting the count of them is the value, since any share is then meaningless.
pub(super) fn r1_helper_share(inputs: &Inputs) -> Readings {
    let r1 = inputs.sides().r1();
    let usable = one(r1, "usable_settings", &[])?;
    if usable.value <= 0.0 {
        return Ok(vec![reading(usable, Verdict::Bad)]);
    }
    let share = one(r1, "best_helper_share", &[])?;
    Ok(vec![reading(share, rules::r1_helper_share(share.value))])
}

pub(super) fn r1_peak_spread(inputs: &Inputs) -> Readings {
    let spread = punch(inputs, "peak_limb_speed_spread")?;
    Ok(vec![reading(spread, rules::r1_peak_spread(spread.value))])
}

pub(super) fn r1_peak_share(inputs: &Inputs) -> Readings {
    let share = punch(inputs, "peak_limb_speed_share")?;
    Ok(vec![reading(share, rules::r1_peak_share(share.value))])
}

/// Stands beside the spread of the peak speed, which is a row of its own.
pub(super) fn r1_momentum_spread(inputs: &Inputs) -> Readings {
    let spread = punch(inputs, "momentum_change_spread")?;
    Ok(vec![reading(spread, Verdict::Recorded)])
}

pub(super) fn r2_survived(inputs: &Inputs) -> Readings {
    let r2 = inputs.r2();
    refuse_broken(r2, "broken", &[])?;
    let episodes = one(r2, "episodes", &[])?.value;
    if episodes.total_cmp(&R2_EPISODES).is_ne() {
        return Err(CompareError::Episodes {
            file: r2.file.clone(),
            found: episodes,
            needed: R2_EPISODES,
        });
    }
    let survived = one(r2, "survived", &[])?;
    Ok(vec![reading(survived, rules::r2_survived(survived.value))])
}

pub(super) fn r2_throughput(inputs: &Inputs) -> Readings {
    let speed = one(inputs.r2(), "train_steps_per_second", &[])?;
    Ok(vec![reading(speed, Verdict::Recorded)])
}

pub(super) fn r3_helper_share(inputs: &Inputs) -> Readings {
    let limit = best_helper_share(inputs)? / 2.0;
    let share = of_group(inputs, "helper_share", BUMPS)?;
    Ok(vec![Reading {
        value: share.clone(),
        limit_value: Some(limit),
        verdict: rules::at_most(share.value, limit),
    }])
}

/// The generated shoves give enough minutes for a rate. The fixed ones are too short for one, so
/// they allow no fall at all.
pub(super) fn r3_falls(inputs: &Inputs) -> Readings {
    let rate = of_group(inputs, "falls_per_minute", GENERATED_SHOVES)?;
    let falls = of_group(inputs, "falls", SHOVES)?;
    Ok(vec![
        reading(rate, rules::r3_falls_per_minute(rate.value)),
        reading(falls, rules::r3_falls_on_fixed_shoves(falls.value)),
    ])
}

pub(super) fn r3_joint_error(inputs: &Inputs) -> Readings {
    let error = of_group(inputs, "joint_error", WALKS)?;
    Ok(vec![reading(error, rules::r3_joint_error(error.value))])
}

pub(super) fn r3_foot_sliding(inputs: &Inputs) -> Readings {
    let sliding = of_group(inputs, "foot_sliding", WALKS)?;
    Ok(vec![reading(
        sliding,
        rules::r3_foot_sliding(sliding.value),
    )])
}

/// The value is how many scenes were looked at. The verdict is that of the preference over all of
/// them.
pub(super) fn r3_preference(inputs: &Inputs) -> Readings {
    let Some(look) = inputs.look() else {
        return Ok(vec![looked_at(0, Verdict::Open)]);
    };
    let judgement = Judgement::of(look)?;
    let verdict = rules::r3_preference(judgement.overall().number());
    let scenes = u32::try_from(judgement.scenes()).unwrap_or(u32::MAX);
    Ok(vec![looked_at(scenes, verdict)])
}

pub(super) fn r4_on_target(inputs: &Inputs) -> Readings {
    of_strikes(inputs, "strikes_on_target", STRIKES, rules::r4_on_target)
}

pub(super) fn r4_on_time(inputs: &Inputs) -> Readings {
    of_strikes(inputs, "strikes_on_time", STRIKES, rules::r4_on_time)
}

pub(super) fn r4_peak_spread(inputs: &Inputs) -> Readings {
    of_strikes(
        inputs,
        "peak_limb_speed_spread",
        STRIKER,
        rules::r4_peak_spread,
    )
}

/// A value over all strikes of R4, and none without its file. The file has the counts also for each
/// band of the notice, which have no limit.
///
/// A broken episode is no reason to refuse the file, unlike in R1 to R3: a strike that breaks
/// before it is due is counted there as a miss, and one that breaks later can be on target but is
/// never on time (P12 spec, §5.8).
fn of_strikes(inputs: &Inputs, name: &str, point: Point, rule: fn(f64) -> Verdict) -> Readings {
    let Some(r4) = inputs.r4() else {
        return Ok(Vec::new());
    };
    let due = one_without(r4, "strikes_due", STRIKES, "notice")?.value;
    if due.total_cmp(&R4_STRIKES).is_ne() {
        return Err(CompareError::Strikes {
            file: r4.file.clone(),
            found: due,
            needed: R4_STRIKES,
        });
    }
    let value = one_without(r4, name, point, "notice")?;
    Ok(vec![reading(value, rule(value.value))])
}

fn looked_at(scenes: u32, verdict: Verdict) -> Reading {
    Reading {
        value: Measure {
            name: "scenes_looked_at".to_owned(),
            value: f64::from(scenes),
            unit: "count".to_owned(),
            conditions: None,
        },
        limit_value: None,
        verdict,
    }
}

/// The best helper share of R1, from which the limit of R3 follows.
///
/// # Errors
/// [`CompareError::NoUsableSetting`] when R1 has none.
pub(super) fn best_helper_share(inputs: &Inputs) -> Result<f64, CompareError> {
    let r1 = inputs.sides().r1();
    if one(r1, "usable_settings", &[])?.value <= 0.0 {
        return Err(CompareError::NoUsableSetting {
            file: r1.file.clone(),
        });
    }
    Ok(one(r1, "best_helper_share", &[])?.value)
}

/// A value of the 100 punches, none of which may be broken.
fn punch<'a>(inputs: &'a Inputs, name: &str) -> Result<&'a Measure, CompareError> {
    let r1 = inputs.sides().r1();
    refuse_broken(r1, "broken_episodes", STARTS)?;
    one(r1, name, PUNCHES)
}

/// A value of a group of R3, none of whose episodes may be broken.
fn of_group<'a>(inputs: &'a Inputs, name: &str, group: Point) -> Result<&'a Measure, CompareError> {
    let r3 = inputs.sides().r3();
    refuse_broken(r3, "broken_episodes", group)?;
    one(r3, name, group)
}

/// Numbers of a broken simulation prove nothing, so a judged group may have none.
fn refuse_broken(source: &Source, name: &str, point: Point) -> Result<(), CompareError> {
    let count = one(source, name, point)?.value;
    if count > 0.0 {
        return Err(CompareError::Broken {
            file: source.file.clone(),
            value: describe(name, point),
            count,
        });
    }
    Ok(())
}
