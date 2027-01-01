//! R4, which is optional: how its file is judged and when it is refused. The file is synthetic.

use motion_compare::{CompareError, Inputs, Judged, Verdict, judge};
use motion_formats::results::{self, Measure, Physics, Question, Results};

use crate::support::change::{set_condition, source};
use crate::support::results::{Files, text};
use crate::support::strikes::r4;

/// Every value of the file that is read.
const VALUES_READ: [&str; 4] = [
    "strikes_due",
    "strikes_on_target",
    "strikes_on_time",
    "peak_limb_speed_spread",
];

pub(crate) fn inputs(files: Files, r4: Results) -> Result<Inputs, CompareError> {
    files.inputs()?.with_r4(source("r4.json", r4))
}

/// Whether `value` is the judged one of its name: of the policy, over all strikes, and of the hand
/// that strikes.
fn is_judged(value: &Measure) -> bool {
    let conditions = value.conditions.as_ref();
    let has = |name: &str| conditions.and_then(|all| all.get(name));
    has("controller") == Some(&text("policy"))
        && has("notice").is_none()
        && has("part").is_none_or(|part| *part == text("right_hand"))
}

/// The judged value `name`.
pub(crate) fn find<'a>(r4: &'a mut Results, name: &str) -> &'a mut Measure {
    let mut values = r4.values.iter_mut();
    values
        .find(|value| value.name == name && is_judged(value))
        .unwrap()
}

/// The rows of R4 after `change`.
fn rows(change: impl FnOnce(&mut Results)) -> Vec<Judged> {
    let mut r4 = r4();
    change(&mut r4);
    let mut rows = judge(&inputs(Files::valid(), r4).unwrap()).unwrap();
    rows.retain(|row| row.entry.question == Question::R4);
    rows
}

#[test]
fn the_synthetic_file_is_valid() {
    results::validate(&r4()).unwrap();
}

// AC: MP-12.2
#[test]
fn the_policy_is_judged_over_all_strikes_and_by_the_hand_that_strikes() {
    let rows = rows(|_| {});
    let given: Vec<_> = rows
        .iter()
        .map(|row| (row.value.name.as_str(), row.value.value, row.verdict))
        .collect();
    assert_eq!(
        given,
        [
            ("strikes_on_target", 99.0, Verdict::Pass),
            ("strikes_on_time", 92.0, Verdict::Pass),
            ("peak_limb_speed_spread", 6.3, Verdict::Pass),
        ]
    );
}

// AC: MP-12.2
#[test]
fn a_value_of_r4_is_held_to_its_limit() {
    for (place, name, value, verdict) in [
        (0, "strikes_on_target", 99.0, Verdict::Pass),
        (0, "strikes_on_target", 98.0, Verdict::Fail),
        (1, "strikes_on_time", 90.0, Verdict::Pass),
        (1, "strikes_on_time", 89.0, Verdict::Fail),
        (2, "peak_limb_speed_spread", 2.999, Verdict::Fail),
        (2, "peak_limb_speed_spread", 3.0, Verdict::Pass),
        (2, "peak_limb_speed_spread", 12.0, Verdict::Pass),
        (2, "peak_limb_speed_spread", 12.001, Verdict::Fail),
    ] {
        let rows = rows(|r4| find(r4, name).value = value);
        for (row, judged) in rows.iter().enumerate() {
            let needed = if row == place { verdict } else { Verdict::Pass };
            assert_eq!(judged.verdict, needed, "{row}: `{name}` of {value}");
        }
    }
}

/// Asserts that the changed file is refused, with every one of `words` in the message.
fn assert_refused(change: impl FnOnce(&mut Results), words: &[&str]) {
    let mut r4 = r4();
    change(&mut r4);
    let message = match inputs(Files::valid(), r4).and_then(|inputs| judge(&inputs)) {
        Ok(_) => panic!("nothing was refused; expected {words:?}"),
        Err(error) => error.to_string(),
    };
    for word in words {
        assert!(message.contains(word), "`{word}` is not in: {message}");
    }
}

// AC: MP-12.2
#[test]
fn a_missing_or_doubled_value_of_r4_is_refused() {
    for name in VALUES_READ {
        let quoted = format!("`{name}`");
        assert_refused(
            |r4| {
                r4.values
                    .retain(|value| value.name != name || !is_judged(value));
            },
            &["r4.json", &quoted, "`policy`", "is missing"],
        );
        assert_refused(
            |r4| {
                let mut again = find(r4, name).clone();
                set_condition(&mut again, "again", text("yes"));
                r4.values.push(again);
            },
            &["r4.json", &quoted, "`policy`", "more than once"],
        );
    }
}

// AC: MP-12.2
#[test]
fn another_number_of_strikes_is_refused() {
    for due in [99.0, 101.0] {
        assert_refused(
            |r4| find(r4, "strikes_due").value = due,
            &["r4.json", "`strikes_due`", &format!("is {due}"), "100"],
        );
    }
}

// AC: MP-12.2
#[test]
fn a_file_of_another_question_or_with_other_physics_is_refused_as_r4() {
    for question in [Some(Question::R3), None] {
        assert_refused(
            |r4| r4.question = question,
            &["r4.json", "`question`", "not R4"],
        );
    }
    assert_refused(
        |r4| {
            let Physics::Rapier(settings) = &mut r4.physics else {
                panic!("the synthetic file has physics settings");
            };
            settings.solver_iterations += 1;
        },
        &["r4.json", "r1.json", "solver_iterations"],
    );
    assert_refused(
        |r4| {
            r4.physics = Physics::NotUsed {
                reason: "synthetic".to_owned(),
            };
        },
        &["r4.json", "`physics`"],
    );
}

// AC: MP-12.2
#[test]
fn a_broken_strike_is_no_reason_to_refuse_r4() {
    // One that breaks before it is due is a miss in the file. One that breaks later can be on target
    // but is never on time (P12 spec, §5.8).
    let rows = rows(|r4| find(r4, "broken_episodes").value = 1.0);
    assert_eq!(rows.len(), 3);
}

// AC: MP-12.2
#[test]
fn inputs_with_r4_have_its_file_and_its_seeds() {
    let inputs = inputs(Files::valid(), r4()).unwrap();
    assert_eq!(inputs.r4().unwrap().file, "r4.json");
    assert_eq!(inputs.seeds(), [0, 1, 3, 8, 70, 71, 90, 12_000]);
    assert!(Files::valid().inputs().unwrap().r4().is_none());
}
