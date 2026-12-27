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

fn has_texts(measure: &Measure, point: &[(&str, &str)]) -> bool {
    point.iter().all(|(condition, text)| {
        let conditions = measure.conditions.as_ref();
        matches!(
            conditions.and_then(|all| all.get(condition)),
            Some(ConditionValue::Text(found)) if found == text
        )
    })
}
