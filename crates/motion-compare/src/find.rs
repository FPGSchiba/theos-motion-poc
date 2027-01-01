//! Finding one value of a results file.
//!
//! A point is a value's name and the texts that some of its conditions must have. The other
//! conditions are free, so a point still fits when a file tells more about its values. More than
//! one value that fits is an error, never a choice.

use motion_formats::conditions::ConditionValue;
use motion_formats::results::{Measure, Results};

use crate::error::CompareError;
use crate::inputs::Source;

/// The values to search, and what messages call the file that has them.
#[derive(Clone, Copy)]
pub(crate) struct Values<'a> {
    file: &'a str,
    all: &'a [Measure],
}

impl<'a> Values<'a> {
    /// The values of a report, which is not known by a file name.
    pub fn of_report(report: &'a Results) -> Self {
        Self {
            file: "the report",
            all: &report.values,
        }
    }

    /// What messages call the file.
    pub fn file(self) -> &'a str {
        self.file
    }

    /// Whether any value belongs to `question`, by its condition of that name.
    pub fn has_question(self, question: &str) -> bool {
        let point = [("question", question)];
        self.all.iter().any(|value| has_texts(value, &point))
    }

    /// Every value `name`, in the order of the file.
    pub fn named(self, name: &str) -> impl Iterator<Item = &'a Measure> {
        self.all.iter().filter(move |value| value.name == name)
    }
}

impl<'a> From<&'a Source> for Values<'a> {
    fn from(source: &'a Source) -> Self {
        Self {
            file: &source.file,
            all: &source.results.values,
        }
    }
}

/// The only value `name` whose conditions have the texts of `point`.
pub(crate) fn one<'a>(
    source: impl Into<Values<'a>>,
    name: &str,
    point: &[(&str, &str)],
) -> Result<&'a Measure, CompareError> {
    let values = source.into();
    at_most_one(values, name, point)?.ok_or_else(|| missing(values, name, point))
}

/// As [`one`], but `None` when there is none. More than one is still an error.
pub(crate) fn at_most_one<'a>(
    source: impl Into<Values<'a>>,
    name: &str,
    point: &[(&str, &str)],
) -> Result<Option<&'a Measure>, CompareError> {
    let values = source.into();
    let found = values
        .named(name)
        .filter(|measure| has_texts(measure, point));
    first_and_only(values, found, name, point)
}

/// As [`one`], but a value that has the condition `without` does not fit. This finds the value over
/// everything in a file that has the same one for parts of it.
pub(crate) fn one_without<'a>(
    source: impl Into<Values<'a>>,
    name: &str,
    point: &[(&str, &str)],
    without: &str,
) -> Result<&'a Measure, CompareError> {
    let values = source.into();
    let found = values
        .named(name)
        .filter(|measure| has_texts(measure, point) && condition_of(measure, without).is_none());
    first_and_only(values, found, name, point)?.ok_or_else(|| missing(values, name, point))
}

/// The only value of `found`, which are those `name` at `point`.
fn first_and_only<'a>(
    values: Values<'_>,
    mut found: impl Iterator<Item = &'a Measure>,
    name: &str,
    point: &[(&str, &str)],
) -> Result<Option<&'a Measure>, CompareError> {
    let first = found.next();
    if found.next().is_some() {
        return Err(CompareError::Doubled {
            file: values.file.to_owned(),
            value: describe(name, point),
        });
    }
    Ok(first)
}

/// That at least one value `name` fits `point`.
pub(crate) fn check_there(
    values: Values<'_>,
    name: &str,
    point: &[(&str, &str)],
) -> Result<(), CompareError> {
    if values.named(name).any(|value| has_texts(value, point)) {
        return Ok(());
    }
    Err(missing(values, name, point))
}

fn missing(values: Values<'_>, name: &str, point: &[(&str, &str)]) -> CompareError {
    CompareError::Missing {
        file: values.file.to_owned(),
        value: describe(name, point),
    }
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
pub(crate) fn text_of<'a, 's>(
    source: impl Into<Values<'s>>,
    measure: &'a Measure,
    condition: &'static str,
) -> Result<&'a str, CompareError> {
    match condition_of(measure, condition) {
        Some(ConditionValue::Text(text)) => Ok(text),
        _ => Err(no_condition(source.into(), measure, condition, "text")),
    }
}

/// The number of the condition `condition` of `measure`, which is a value of `source`.
pub(crate) fn number_of<'s>(
    source: impl Into<Values<'s>>,
    measure: &Measure,
    condition: &'static str,
) -> Result<f64, CompareError> {
    match condition_of(measure, condition) {
        Some(ConditionValue::Number(number)) => Ok(*number),
        _ => Err(no_condition(source.into(), measure, condition, "number")),
    }
}

/// The error for a condition of `measure` with a text that has no meaning there.
pub(crate) fn unknown_text(
    values: Values<'_>,
    measure: &Measure,
    condition: &'static str,
    found: &str,
) -> CompareError {
    CompareError::UnknownText {
        file: values.file.to_owned(),
        value: name_of(measure),
        condition,
        found: found.to_owned(),
    }
}

fn condition_of<'a>(measure: &'a Measure, condition: &str) -> Option<&'a ConditionValue> {
    measure.conditions.as_ref()?.get(condition)
}

fn no_condition(
    values: Values<'_>,
    measure: &Measure,
    condition: &'static str,
    kind: &'static str,
) -> CompareError {
    CompareError::NoCondition {
        file: values.file.to_owned(),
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
