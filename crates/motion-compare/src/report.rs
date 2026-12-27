//! The values of `comparison.json`, which hold everything that `answer.md` says.
//!
//! The names, values and conditions are those of the table in the phase spec, §5.4. The report is
//! a results file without a question: [`is_report`] tells it from the files it is made of.

mod scenes;
mod sources;

use std::collections::BTreeMap;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::{Measure, Question, Results};

use crate::error::CompareError;
use crate::inputs::Inputs;
use crate::look::Judgement;
use crate::measures::{Entry, Judged, Limit, Verdict, judge, verdict_of};

/// The name of the value that holds the answer.
pub(crate) const ANSWER: &str = "answer";

/// The three answers.
pub(crate) const YES: &str = "yes";
pub(crate) const NOT_YET: &str = "not yet";
pub(crate) const OPEN: &str = "open";

/// The values of the report: every judged value, how many measures passed, the answer, the values
/// of the ten scenes and of the learned run, and the files they come from.
///
/// # Errors
/// What [`judge`] refuses, and a value of a scene that a results file has more than once.
pub fn values(inputs: &Inputs) -> Result<Vec<Measure>, CompareError> {
    let judged = judge(inputs)?;
    let mut values = judged_rows(inputs, &judged)?;
    let counts = [Question::R2, Question::R3].map(|question| Count::of(question, &judged));
    values.extend(counts.iter().map(Count::measure));
    values.push(answer(&counts));
    values.extend(scenes::values(inputs)?);
    values.extend(sources::run(inputs)?);
    values.extend(sources::files(inputs));
    Ok(values)
}

/// Whether `results` is a report: it has no question, and exactly one value `answer` with a
/// verdict.
#[must_use]
pub fn is_report(results: &Results) -> bool {
    results.question.is_none() && verdict(results).is_some()
}

/// The verdict of the only value `answer` of `results`: `yes`, `not yet` or `open` in a report.
#[must_use]
pub fn verdict(results: &Results) -> Option<&str> {
    let mut answers = results.values.iter().filter(|value| value.name == ANSWER);
    let (Some(answer), None) = (answers.next(), answers.next()) else {
        return None;
    };
    match answer.conditions.as_ref()?.get("verdict")? {
        ConditionValue::Text(verdict) => Some(verdict),
        ConditionValue::Number(_) => None,
    }
}

/// A value with these conditions.
pub(crate) fn measure(
    name: &str,
    value: f64,
    unit: &str,
    conditions: impl IntoIterator<Item = (&'static str, ConditionValue)>,
) -> Measure {
    let map: BTreeMap<_, _> = conditions
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    Measure {
        name: name.to_owned(),
        value,
        unit: unit.to_owned(),
        conditions: (!map.is_empty()).then(|| Conditions::new(map)),
    }
}

pub(crate) fn text(words: &str) -> ConditionValue {
    ConditionValue::Text(words.to_owned())
}

fn judged_rows(inputs: &Inputs, judged: &[Judged]) -> Result<Vec<Measure>, CompareError> {
    let overall = inputs.look().map(Judgement::of).transpose()?;
    let rows = judged.iter().map(|row| {
        let mut conditions = vec![
            ("question", text(&format!("{:?}", row.entry.question))),
            ("measure", text(row.entry.measure)),
            ("limit", text(&row.entry.limit.to_string())),
            ("verdict", text(row.verdict.text())),
        ];
        if let Some(limit) = row.limit_value {
            conditions.push(("limit_value", ConditionValue::Number(limit)));
        }
        let looked = overall
            .as_ref()
            .filter(|_| row.value.name == "scenes_looked_at");
        if let Some(judgement) = looked {
            conditions.push(("answer", text(judgement.overall().text())));
        }
        measure(
            &row.value.name,
            row.value.value,
            &row.value.unit,
            conditions,
        )
    });
    Ok(rows.collect())
}

/// How many measures of a question passed. A measure counts once, whatever its number of rows.
struct Count {
    question: Question,
    passed: usize,
    of: usize,
    verdict: Verdict,
}

impl Count {
    fn of(question: Question, judged: &[Judged]) -> Self {
        let mut measures: Vec<(&'static Entry, Vec<Verdict>)> = Vec::new();
        let rows = judged.iter().filter(|row| {
            row.entry.question == question && matches!(row.entry.limit, Limit::Pass(_))
        });
        for row in rows {
            let known = measures
                .iter_mut()
                .find(|(entry, _)| std::ptr::eq(*entry, row.entry));
            match known {
                Some((_, verdicts)) => verdicts.push(row.verdict),
                None => measures.push((row.entry, vec![row.verdict])),
            }
        }
        let verdicts: Vec<_> = measures
            .into_iter()
            .map(|(_, verdicts)| verdict_of(verdicts))
            .collect();
        Self {
            question,
            passed: verdicts
                .iter()
                .filter(|verdict| **verdict == Verdict::Pass)
                .count(),
            of: verdicts.len(),
            verdict: verdict_of(verdicts),
        }
    }

    fn measure(&self) -> Measure {
        measure(
            "measures_passed",
            count(self.passed),
            "count",
            [
                ("question", text(&format!("{:?}", self.question))),
                ("of", ConditionValue::Number(count(self.of))),
                ("verdict", text(self.verdict.text())),
            ],
        )
    }
}

/// A count as the number of a value.
pub(crate) fn count(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// Yes when R2 and R3 pass, not yet as soon as one fails, else open.
fn answer(counts: &[Count; 2]) -> Measure {
    let whole = verdict_of(counts.each_ref().map(|count| count.verdict));
    let value = if whole == Verdict::Pass { 1.0 } else { 0.0 };
    measure(ANSWER, value, "1", [("verdict", text(in_words(whole)))])
}

/// The answer that the verdict of a whole gives.
pub(crate) fn in_words(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Fail => NOT_YET,
        Verdict::Open => OPEN,
        _ => YES,
    }
}
