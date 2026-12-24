//! The rules of a results file that a parser cannot see.

use std::collections::HashSet;

use super::{Measure, Physics, Results};
use crate::checks::Checks;
use crate::conditions::{ConditionValue, Conditions};
use crate::error::FormatError;

/// Checks every rule of §6.7 and reports every broken one.
///
/// # Errors
/// [`FormatError::Invalid`] with one problem per broken rule.
pub fn validate(results: &Results) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    checks.require(
        !matches!(results.physics, Physics::NotUsed { .. }) || results.question.is_none(),
        "question",
        "must be left out when physics is not_used",
    );
    checks.not_empty("command", &results.command);
    checks.commit("commit", &results.commit);
    checks.not_empty("machine.os", &results.machine.os);
    checks.not_empty("machine.arch", &results.machine.arch);
    checks.not_empty("machine.cpu", &results.machine.cpu);
    checks.require(
        results.machine.cores > 0,
        "machine.cores",
        "must be above 0",
    );
    match &results.physics {
        Physics::Rapier(settings) => checks.nested("physics.rapier", settings.validate()),
        Physics::NotUsed { reason } => checks.not_empty("physics.not_used.reason", reason),
    }
    checks.require(!results.values.is_empty(), "values", "must not be empty");
    let mut seen = HashSet::new();
    for (index, measure) in results.values.iter().enumerate() {
        measure_rules(&mut checks, index, measure);
        checks.require(
            seen.insert(point(measure)),
            format_args!("values[{index}]"),
            "must differ from an earlier value in its name or conditions",
        );
    }
    checks.finish()
}

fn measure_rules(checks: &mut Checks, index: usize, measure: &Measure) {
    checks.not_empty(format_args!("values[{index}].name"), &measure.name);
    checks.require(
        measure.value.is_finite(),
        format_args!("values[{index}].value"),
        "must be finite",
    );
    checks.not_empty(format_args!("values[{index}].unit"), &measure.unit);
    if let Some(conditions) = &measure.conditions {
        conditions.check(checks, format_args!("values[{index}].conditions"));
    }
}

/// One condition's value as something that can be hashed: texts and numbers stay apart, and the
/// two zeros are one number.
#[derive(Debug, PartialEq, Eq, Hash)]
enum Key<'a> {
    Text(&'a str),
    Number(u64),
}

/// What tells a value from the others: its name and its conditions. No conditions and an empty
/// map are the same point.
fn point(measure: &Measure) -> (&str, Vec<(&str, Key<'_>)>) {
    let conditions = measure.conditions.as_ref().map(Conditions::iter);
    let list = conditions
        .into_iter()
        .flatten()
        .map(|(name, value)| {
            let key = match value {
                ConditionValue::Text(text) => Key::Text(text),
                ConditionValue::Number(number) => Key::Number((number + 0.0).to_bits()),
            };
            (name.as_str(), key)
        })
        .collect();
    (measure.name.as_str(), list)
}
