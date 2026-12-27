//! Finding one value of a results file.
//!
//! A point is a value's name and the texts that some of its conditions must have. The other
//! conditions are free, so a point still fits when a file tells more about its values. More than
//! one value that fits is an error, never a choice.

use motion_formats::conditions::ConditionValue;
use motion_formats::results::Measure;

use crate::error::CompareError;
use crate::inputs::Source;

/// The only value `name` whose conditions have the texts of `point`.
pub(crate) fn one<'a>(
    source: &'a Source,
    name: &str,
    point: &[(&str, &str)],
) -> Result<&'a Measure, CompareError> {
    at_most_one(source, name, point)?.ok_or_else(|| CompareError::Missing {
        file: source.file.clone(),
        value: describe(name, point),
    })
}

/// As [`one`], but `None` when there is none. More than one is still an error.
pub(crate) fn at_most_one<'a>(
    source: &'a Source,
    name: &str,
    point: &[(&str, &str)],
) -> Result<Option<&'a Measure>, CompareError> {
    let fits = |measure: &&Measure| measure.name == name && has_texts(measure, point);
    let mut found = source.results.values.iter().filter(fits);
    let first = found.next();
    if found.next().is_some() {
        return Err(CompareError::Doubled {
            file: source.file.clone(),
            value: describe(name, point),
        });
    }
    Ok(first)
}

/// The name and the point in the words of a message, such as ``` `falls` (scenes `shoves`) ```.
pub(crate) fn describe(name: &str, point: &[(&str, &str)]) -> String {
    if point.is_empty() {
        return format!("`{name}`");
    }
    let texts: Vec<_> = point
        .iter()
        .map(|(condition, text)| format!("{condition} `{text}`"))
        .collect();
    format!("`{name}` ({})", texts.join(", "))
}

/// The name of `measure` and its text conditions but for hashes, in the words of a message.
pub(crate) fn name_of(measure: &Measure) -> String {
    let texts: Vec<_> = measure
        .conditions
        .iter()
        .flatten()
        .filter_map(|(condition, value)| match value {
            ConditionValue::Text(text) if !condition.ends_with("sha256") => {
                Some((condition.as_str(), text.as_str()))
            }
            _ => None,
        })
        .collect();
    describe(&measure.name, &texts)
}

/// The text of the condition `condition` of `measure`, which is a value of `source`.
pub(crate) fn text_of<'a>(
    source: &Source,
    measure: &'a Measure,
    condition: &'static str,
) -> Result<&'a str, CompareError> {
    match condition_of(measure, condition) {
        Some(ConditionValue::Text(text)) => Ok(text),
        _ => Err(no_condition(source, measure, condition, "text")),
    }
}

/// The number of the condition `condition` of `measure`, which is a value of `source`.
pub(crate) fn number_of(
    source: &Source,
    measure: &Measure,
    condition: &'static str,
) -> Result<f64, CompareError> {
    match condition_of(measure, condition) {
        Some(ConditionValue::Number(number)) => Ok(*number),
        _ => Err(no_condition(source, measure, condition, "number")),
    }
}

fn condition_of<'a>(measure: &'a Measure, condition: &str) -> Option<&'a ConditionValue> {
    measure.conditions.as_ref()?.get(condition)
}

fn no_condition(
    source: &Source,
    measure: &Measure,
    condition: &'static str,
    kind: &'static str,
) -> CompareError {
    CompareError::NoCondition {
        file: source.file.clone(),
        value: name_of(measure),
        condition,
        kind,
    }
}

fn has_texts(measure: &Measure, point: &[(&str, &str)]) -> bool {
    point.iter().all(|(condition, text)| {
        matches!(
            condition_of(measure, condition),
            Some(ConditionValue::Text(found)) if found == text
        )
    })
}
