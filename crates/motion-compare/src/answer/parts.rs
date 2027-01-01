//! The parts of the question, each with its answer and the measures that give it.

use super::rows::{self, Row};
use super::{markdown, numbers};
use crate::error::CompareError;
use crate::find::{Values, one};
use crate::measures::{Part, verdict_of};
use crate::report::in_words;

/// The table of the parts. A part has every measure of the table that belongs to it.
pub(super) fn table(values: Values<'_>, rows: &[Row]) -> Result<String, CompareError> {
    let parts = Part::ALL
        .into_iter()
        .map(|part| {
            let own = || rows.iter().filter(|row| row.entry.part == Some(part));
            let phrases = own()
                .map(|row| phrase(values, row))
                .collect::<Result<Vec<_>, _>>()?;
            let verdict = verdict_of(own().map(|row| row.verdict));
            Ok([
                title(part).to_owned(),
                in_words(verdict).to_owned(),
                phrases.join("; "),
            ])
        })
        .collect::<Result<Vec<_>, CompareError>>()?;
    Ok(markdown::table(
        ["Part of the question", "Answer", "Measures"],
        parts,
    ))
}

fn title(part: Part) -> &'static str {
    match part {
        Part::Stands => "Learns to stand in Rapier without a helper",
        Part::Follows => "Follows the clip",
        Part::Survives => "Survives shoves",
        Part::NeedsLessHelp => "Needs clearly less help",
        Part::LooksBetter => "Looks better",
    }
}

/// What a value says about its part.
fn phrase(values: Values<'_>, row: &Row) -> Result<String, CompareError> {
    let needed = &row.needed;
    let Some(value) = &row.value else {
        return Ok("Jann has not looked at the ten scenes yet".to_owned());
    };
    Ok(match row.name {
        "survived" => format!("R2: {value} ({needed})"),
        "joint_error" => format!("joint error {value} ({needed})"),
        "foot_sliding" => format!("foot sliding {value} ({needed})"),
        "falls_per_minute" => format!("{value} ({needed}), {}", falls_in_minutes(values)?),
        "falls" => format!(
            "{value} ({needed}); {}",
            helper_of_the_run(values, ("controller", "P10"))?
        ),
        "helper_share" => format!(
            "the helper carries {value} of the body's weight on bumps, against {} without \
             learning ({needed})",
            rows::best_helper_share(values)?
        ),
        _ => value.clone(),
    })
}

/// A rate of few falls proves little, so the count and the time stand beside it.
fn falls_in_minutes(values: Values<'_>) -> Result<String, CompareError> {
    let of = |name| {
        let point = [("controller", "P10"), ("scenes", "generated-shoves")];
        one(values, name, &point).map(|found| found.value)
    };
    let falls = numbers::text(of("falls")?, 0, &[]);
    let minutes = numbers::text(of("measured_time")? / 60.0, 1, &[]);
    Ok(format!("{falls} in {minutes} minutes"))
}

/// How much help a learned run still had, which R2 had not. `point` says which run.
pub(super) fn helper_of_the_run(
    values: Values<'_>,
    point: (&str, &str),
) -> Result<String, CompareError> {
    let factor = one(values, "helper_factor", &[point])?.value;
    let share = numbers::text(factor * 100.0, 1, &[0.0]);
    // It is a setting, mostly a whole number.
    let share = share.strip_suffix(".0").unwrap_or(&share);
    Ok(format!("with the helper at {share} % of its limits"))
}
