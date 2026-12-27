//! The values of `comparison.json`: the judged rows, the counts and the answer. The helpers are
//! shared with `report_scenes` and `report_file`.

use motion_compare::judge;
use motion_compare::report::values;
use motion_formats::conditions::ConditionValue;
use motion_formats::results::{Measure, Results};

use crate::support::change::{GENERATED, SHOVES, WALKS, set};
use crate::support::results::{Files, text};

pub(crate) fn report(change: impl FnOnce(&mut Files)) -> Vec<Measure> {
    let mut files = Files::of_episodes();
    change(&mut files);
    values(&files.inputs().unwrap()).unwrap()
}

pub(crate) fn condition<'a>(measure: &'a Measure, name: &str) -> Option<&'a ConditionValue> {
    measure.conditions.as_ref()?.get(name)
}

pub(crate) fn text_of<'a>(measure: &'a Measure, name: &str) -> &'a str {
    match condition(measure, name) {
        Some(ConditionValue::Text(text)) => text,
        other => panic!("`{name}` is {other:?} in {measure:?}"),
    }
}

pub(crate) fn number_of(measure: &Measure, name: &str) -> f64 {
    match condition(measure, name) {
        Some(ConditionValue::Number(number)) => *number,
        other => panic!("`{name}` is {other:?} in {measure:?}"),
    }
}

/// The names of the conditions, in order.
pub(crate) fn names(measure: &Measure) -> Vec<&str> {
    measure
        .conditions
        .iter()
        .flatten()
        .map(|(name, _)| name.as_str())
        .collect()
}

pub(crate) fn named<'a>(values: &'a [Measure], name: &str) -> Vec<&'a Measure> {
    values.iter().filter(|value| value.name == name).collect()
}

pub(crate) fn fits(measure: &Measure, point: &[(&str, &str)]) -> bool {
    point
        .iter()
        .all(|(key, word)| condition(measure, key) == Some(&text(word)))
}

/// The only value `name` whose text conditions include `point`.
pub(crate) fn at<'a>(values: &'a [Measure], name: &str, point: &[(&str, &str)]) -> &'a Measure {
    let found: Vec<_> = named(values, name)
        .into_iter()
        .filter(|value| fits(value, point))
        .collect();
    assert_eq!(found.len(), 1, "`{name}` at {point:?}");
    found[0]
}

pub(crate) fn passed(values: &[Measure], question: &str) -> Measure {
    at(values, "measures_passed", &[("question", question)]).clone()
}

pub(crate) fn answer(values: &[Measure]) -> &Measure {
    let found = named(values, "answer");
    assert_eq!(found.len(), 1);
    found[0]
}

/// The report as a results file, which has no question.
pub(crate) fn wrapped(values: Vec<Measure>) -> Results {
    let mut results = Files::valid().r2;
    results.question = None;
    results.values = values;
    results
}

pub(crate) fn close(found: f64, needed: f64) -> bool {
    (found - needed).abs() < 1e-9
}

// AC: MP-11.1
#[test]
fn a_judged_row_has_the_words_of_its_measure() {
    let values = report(|_| {});
    let rows = judge(&Files::of_episodes().inputs().unwrap()).unwrap();
    for judged in &rows {
        let question = format!("{:?}", judged.entry.question);
        let given = at(
            &values,
            &judged.value.name,
            &[("question", &question), ("measure", judged.entry.measure)],
        );
        assert!(close(given.value, judged.value.value));
        assert_eq!(given.unit, judged.value.unit);
        assert_eq!(text_of(given, "limit"), judged.entry.limit.to_string());
        assert_eq!(text_of(given, "verdict"), judged.verdict.text());
        let mut keys = vec!["limit", "measure", "question", "verdict"];
        if judged.limit_value.is_some() {
            keys.push("limit_value");
        }
        if judged.value.name == "scenes_looked_at" {
            keys.push("answer");
        }
        keys.sort_unstable();
        assert_eq!(names(given), keys, "{}", judged.value.name);
        if let Some(limit) = judged.limit_value {
            assert!(close(number_of(given, "limit_value"), limit));
        }
    }
    let share = at(&values, "helper_share", &[("question", "R3")]);
    assert!(close(number_of(share, "limit_value"), 30.0));
}

// AC: MP-11.1
#[test]
fn the_preference_has_its_answer_only_when_it_was_given() {
    let with = report(|_| {});
    let looked = at(&with, "scenes_looked_at", &[]);
    assert!(close(looked.value, 10.0));
    assert_eq!(text_of(looked, "answer"), "P10");
    assert_eq!(text_of(looked, "verdict"), "pass");

    let without = report(|files| files.look = None);
    let looked = at(&without, "scenes_looked_at", &[]);
    assert!(close(looked.value, 0.0));
    assert_eq!(names(looked), ["limit", "measure", "question", "verdict"]);
    assert_eq!(text_of(looked, "verdict"), "open");
}

// AC: MP-11.1
#[test]
fn the_measures_that_passed_are_counted_once_each() {
    let values = report(|_| {});
    assert_eq!(named(&values, "measures_passed").len(), 2);
    for (question, of) in [("R2", 1.0), ("R3", 5.0)] {
        let count = passed(&values, question);
        assert!(close(count.value, of), "{question}");
        assert!(close(number_of(&count, "of"), of));
        assert_eq!(text_of(&count, "verdict"), "pass");
        assert_eq!(count.unit, "count");
        assert_eq!(names(&count), ["of", "question", "verdict"]);
    }

    // Both rows of the falls fail, and it is one measure that failed.
    let values = report(|files| {
        set(&mut files.r3, "falls_per_minute", GENERATED, 2.0);
        set(&mut files.r3, "falls", SHOVES, 3.0);
    });
    let count = passed(&values, "R3");
    assert!(close(count.value, 4.0));
    assert!(close(number_of(&count, "of"), 5.0));
    assert_eq!(text_of(&count, "verdict"), "fail");
}

// AC: MP-11.1
#[test]
fn a_question_without_a_look_is_open() {
    let values = report(|files| files.look = None);
    let count = passed(&values, "R3");
    assert!(close(count.value, 4.0));
    assert_eq!(text_of(&count, "verdict"), "open");
    assert_eq!(text_of(&passed(&values, "R2"), "verdict"), "pass");
}

// AC: MP-11.1
#[test]
fn the_answer_is_yes_not_yet_or_open() {
    let yes = report(|_| {});
    assert!(close(answer(&yes).value, 1.0));
    assert_eq!(text_of(answer(&yes), "verdict"), "yes");
    assert_eq!(names(answer(&yes)), ["verdict"]);

    let r2_fails = |files: &mut Files| set(&mut files.r2, "survived", &[], 94.0);
    // One fails although the preference is open.
    let r3_fails_and_look_open = |files: &mut Files| {
        files.look = None;
        set(&mut files.r3, "foot_sliding", WALKS, 25.0);
    };
    let look_open = |files: &mut Files| files.look = None;
    let cases: [(Change<'_>, &str); 3] = [
        (&r2_fails, "not yet"),
        (&r3_fails_and_look_open, "not yet"),
        (&look_open, "open"),
    ];
    for (change, verdict) in cases {
        let values = report(change);
        assert!(close(answer(&values).value, 0.0), "{verdict}");
        assert_eq!(text_of(answer(&values), "verdict"), verdict);
    }
}

type Change<'a> = &'a dyn Fn(&mut Files);
