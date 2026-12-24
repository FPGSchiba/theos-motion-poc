//! The results format and the conditions of a value: the example loads, and each rejection of §6.7
//! names its path. Most tests change the example in one place and compare the paths of the problems.

use std::collections::BTreeMap;

use motion_formats::FormatError;
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::{self, Physics, Question, Results};
use serde_json::{Value, json};

use crate::support::{example, parse_path, paths};

const EXAMPLE: &str = "sweep.results.json";

/// The example as a value.
fn sweep() -> Results {
    results::load(&example(EXAMPLE)).expect("the example loads")
}

/// The example as a JSON value, changed by `edit`, written as text.
fn json_after(edit: impl FnOnce(&mut Value)) -> String {
    let mut value: Value = serde_json::from_str(&example(EXAMPLE)).expect("the example is JSON");
    edit(&mut value);
    value.to_string()
}

/// The paths of the problems of the example after `edit` of its JSON.
fn load_after(edit: impl FnOnce(&mut Value)) -> Vec<String> {
    paths(results::load(&json_after(edit)).map(|_| ()))
}

/// The paths of the problems of the example after `edit` of the value.
fn edited(edit: impl FnOnce(&mut Results)) -> Vec<String> {
    let mut results = sweep();
    edit(&mut results);
    paths(results::validate(&results))
}

/// The parse error of the example after `edit` of its JSON text.
fn parse_after_text(from: &str, to: &str) -> (String, String) {
    let text = crate::support::change(&example(EXAMPLE), from, to);
    match results::load(&text) {
        Err(FormatError::Parse { path, message, .. }) => (path, message),
        other => panic!("expected a parse error, got {other:?}"),
    }
}

fn none() -> Vec<String> {
    Vec::new()
}

fn conditions(pairs: &[(&str, ConditionValue)]) -> Conditions {
    Conditions::new(
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect::<BTreeMap<_, _>>(),
    )
}

// AC: MP-01.7, MP-01.8
#[test]
fn the_example_loads_and_has_the_documented_shape() {
    let results = sweep();
    assert_eq!(results.question, Some(Question::R1));
    assert!(
        results.command.contains("synthetic"),
        "the command says it is synthetic"
    );
    assert_eq!(results.seeds, [1, 2, 3]);
    assert_eq!(results.values.len(), 2);
    assert_eq!(results.values[0].name, results.values[1].name);
    let first = results.values[0]
        .conditions
        .as_ref()
        .expect("has conditions");
    assert_eq!(
        first.get("max_up_force"),
        Some(&ConditionValue::Number(300.0))
    );
    assert_eq!(
        first.get("scene"),
        Some(&ConditionValue::Text("bumps-1".to_owned()))
    );
    assert!(matches!(results.physics, Physics::Rapier(_)));
}

// AC: MP-01.7, MP-01.8
#[test]
fn a_commit_must_be_forty_lower_case_hex_digits() {
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let with = |text: &str| load_after(|v| v["commit"] = json!(text));
    assert_eq!(with(&commit[..39]), ["commit"]);
    assert_eq!(with(&format!("{commit}0")), ["commit"]);
    assert_eq!(with(&commit.to_uppercase()), ["commit"]);
    assert_eq!(with(&commit.replace('0', "g")), ["commit"]);
    assert_eq!(with(""), ["commit"]);
    assert_eq!(with(commit), none());
}

// AC: MP-01.7, MP-01.8
#[test]
fn empty_texts_are_rejected() {
    assert_eq!(load_after(|v| v["command"] = json!("")), ["command"]);
    assert_eq!(
        load_after(|v| v["machine"]["os"] = json!("")),
        ["machine.os"]
    );
    assert_eq!(
        load_after(|v| v["machine"]["arch"] = json!("")),
        ["machine.arch"]
    );
    assert_eq!(
        load_after(|v| v["machine"]["cpu"] = json!("")),
        ["machine.cpu"]
    );
    assert_eq!(
        load_after(|v| v["values"][1]["unit"] = json!("")),
        ["values[1].unit"]
    );
    assert_eq!(
        load_after(|v| v["values"][0]["name"] = json!("")),
        ["values[0].name"]
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn no_values_and_no_cores_are_rejected() {
    assert_eq!(load_after(|v| v["values"] = json!([])), ["values"]);
    assert_eq!(
        load_after(|v| v["machine"]["cores"] = json!(0)),
        ["machine.cores"]
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn a_name_with_the_same_conditions_twice_is_rejected_at_the_later_entry() {
    let second_like_first =
        |v: &mut Value| v["values"][1]["conditions"] = v["values"][0]["conditions"].clone();
    assert_eq!(load_after(second_like_first), ["values[1]"]);
}

// AC: MP-01.7, MP-01.8
#[test]
fn the_order_of_the_conditions_in_the_file_does_not_matter() {
    let text = json_after(|_| {}).replacen(
        r#"{"max_up_force":600,"scene":"bumps-1"}"#,
        r#"{"scene":"bumps-1","max_up_force":300}"#,
        1,
    );
    assert_eq!(paths(results::load(&text).map(|_| ())), ["values[1]"]);
}

// AC: MP-01.7, MP-01.8
#[test]
fn the_same_name_without_conditions_twice_is_rejected() {
    let bare = |v: &mut Value| {
        for value in v["values"].as_array_mut().expect("values") {
            value.as_object_mut().expect("a value").remove("conditions");
        }
    };
    assert_eq!(load_after(bare), ["values[1]"]);
    assert_eq!(
        edited(|r| {
            r.values[0].conditions = None;
            r.values[1].conditions = Some(Conditions::default());
        }),
        ["values[1]"],
        "no conditions and an empty map are the same point"
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn a_text_and_a_number_are_different_values_of_a_condition() {
    let text_instead = |v: &mut Value| {
        v["values"][1]["conditions"] = json!({"max_up_force": "300", "scene": "bumps-1"});
    };
    assert_eq!(load_after(text_instead), none());
    let same_text = |v: &mut Value| {
        v["values"][0]["conditions"]["max_up_force"] = json!("300");
        v["values"][1]["conditions"] = json!({"max_up_force": "300", "scene": "bumps-1"});
    };
    assert_eq!(load_after(same_text), ["values[1]"]);
}

// AC: MP-01.7, MP-01.8
#[test]
fn another_name_or_other_conditions_are_other_points() {
    assert_eq!(
        load_after(|v| v["values"][1]["name"] = json!("rise_time")),
        none()
    );
    assert_eq!(
        load_after(|v| v["values"][1]["conditions"] = json!({"max_up_force": 300})),
        none(),
        "one condition fewer is another point"
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn not_used_needs_a_reason_and_no_question() {
    let not_used = |reason: &str| json!({"not_used": {"reason": reason}});
    assert_eq!(
        load_after(|v| {
            v["physics"] = not_used("");
            v.as_object_mut().expect("object").remove("question");
        }),
        ["physics.not_used.reason"]
    );
    assert_eq!(
        load_after(|v| v["physics"] = not_used("stand-in environment")),
        ["question"]
    );
    assert_eq!(
        load_after(|v| v["physics"] = not_used("")),
        ["question", "physics.not_used.reason"]
    );
    assert_eq!(
        load_after(|v| {
            v["physics"] = not_used("stand-in environment");
            v.as_object_mut().expect("object").remove("question");
        }),
        none(),
        "not_used without a question is accepted"
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn a_question_may_be_left_out_with_rapier() {
    assert_eq!(
        load_after(|v| {
            v.as_object_mut().expect("object").remove("question");
        }),
        none()
    );
    for name in ["R1", "R2", "R3", "R4"] {
        assert_eq!(load_after(|v| v["question"] = json!(name)), none());
    }
}

// AC: MP-01.7, MP-01.8
#[test]
fn a_missing_physics_names_its_parent_and_the_key() {
    let text = json_after(|v| {
        v.as_object_mut().expect("object").remove("physics");
    });
    match results::load(&text) {
        Err(FormatError::Parse { path, message, .. }) => {
            assert_eq!(path, "");
            assert!(message.contains("physics"), "{message}");
        }
        other => panic!("unexpected {other:?}"),
    }
}

// AC: MP-01.7, MP-01.8
#[test]
fn an_unknown_key_is_a_parse_error_at_every_level() {
    let at = |edit: fn(&mut Value)| {
        let text = json_after(edit);
        parse_path(results::load(&text).map(|_| ()))
    };
    assert_eq!(
        at(|v| v["physics"]["rapier"]["extra"] = json!(1)),
        "physics.rapier.extra"
    );
    assert_eq!(at(|v| v["physics"]["extra"] = json!(1)), "physics");
    assert_eq!(at(|v| v["machine"]["extra"] = json!(1)), "machine.extra");
    assert_eq!(
        at(|v| v["values"][1]["extra"] = json!(1)),
        "values[1].extra"
    );
    assert_eq!(at(|v| v["extra"] = json!(1)), "extra");
    assert_eq!(
        at(|v| v["physics"] = json!({"not_used": {"reason": "x", "extra": 1}, })),
        "physics.not_used.extra"
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn a_wrong_format_or_version_is_refused_by_name() {
    let text = json_after(|v| v["version"] = json!(2));
    assert!(matches!(
        results::load(&text),
        Err(FormatError::UnsupportedVersion {
            format: "results",
            version: 2
        })
    ));
    let text = json_after(|v| v["format"] = json!("clip"));
    assert!(matches!(
        results::load(&text),
        Err(FormatError::WrongFormat {
            expected: "results"
        })
    ));
}

// AC: MP-01.7, MP-01.8
#[test]
fn a_condition_given_twice_is_a_parse_error() {
    let (path, message) = parse_after_text(
        r#""conditions": {"max_up_force": 300, "scene": "bumps-1"}"#,
        r#""conditions": {"scene": "a", "scene": "b"}"#,
    );
    assert!(path.starts_with("values[0].conditions"), "{path}");
    assert!(message.contains("twice"), "{message}");
    assert!(
        !message.contains("scene"),
        "a message never repeats a name of the file: {message}"
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn a_condition_name_must_not_be_empty() {
    assert_eq!(
        load_after(|v| v["values"][0]["conditions"] = json!({"": 1})),
        ["values[0].conditions"]
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn a_condition_is_a_text_or_a_number() {
    for bad in ["true", "null", "[1]", "{}"] {
        let (path, _) = parse_after_text(
            r#""max_up_force": 300"#,
            &format!(r#""max_up_force": {bad}"#),
        );
        assert!(path.starts_with("values[0].conditions"), "{bad}: {path}");
    }
}

// AC: MP-01.7, MP-01.8
#[test]
fn conditions_hold_no_number_that_is_not_finite() {
    assert_eq!(
        edited(|r| {
            r.values[0].conditions = Some(conditions(&[("x", ConditionValue::Number(f64::NAN))]));
        }),
        ["values[0].conditions"]
    );
    assert_eq!(
        edited(|r| {
            r.values[1].conditions = Some(conditions(&[(
                "x",
                ConditionValue::Number(f64::NEG_INFINITY),
            )]));
        }),
        ["values[1].conditions"]
    );
    let (path, _) = parse_after_text(r#""max_up_force": 300"#, r#""max_up_force": 1e999"#);
    assert!(path.starts_with("values[0].conditions"), "{path}");
}

// AC: MP-01.7, MP-01.8
#[test]
fn a_value_must_be_finite_also_when_the_text_overflows() {
    let (path, _) = parse_after_text(r#""value": 1.25"#, r#""value": 1e999"#);
    assert_eq!(path, "values[0].value");
    assert_eq!(
        edited(|r| r.values[0].value = f64::NAN),
        ["values[0].value"]
    );
    assert_eq!(
        edited(|r| r.values[1].value = f64::INFINITY),
        ["values[1].value"]
    );
    assert_eq!(edited(|r| r.values[1].value = -1.0e300), none());
}

// AC: MP-01.7, MP-01.8
#[test]
fn the_physics_rules_name_their_path_below_physics_rapier() {
    assert_eq!(
        load_after(|v| v["physics"]["rapier"]["steps_per_second"] = json!(0)),
        ["physics.rapier.steps_per_second"]
    );
    assert_eq!(
        load_after(|v| v["physics"]["rapier"]["solver_iterations"] = json!(0)),
        ["physics.rapier.solver_iterations"]
    );
    assert_eq!(
        load_after(|v| v["physics"]["rapier"]["rapier_version"] = json!("")),
        ["physics.rapier.rapier_version"]
    );
    assert_eq!(
        load_after(|v| v["physics"]["rapier"]["features"] = json!(["f32", "dim3"])),
        ["physics.rapier.features[1]"]
    );
    assert_eq!(
        load_after(|v| v["physics"]["rapier"]["features"] = json!(["dim3", "dim3"])),
        ["physics.rapier.features[1]"]
    );
    assert_eq!(
        edited(|r| {
            if let Physics::Rapier(settings) = &mut r.physics {
                settings.gravity[1] = f32::NAN;
            }
        }),
        ["physics.rapier.gravity"]
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn every_broken_rule_is_reported_at_once() {
    assert_eq!(
        load_after(|v| {
            v["command"] = json!("");
            v["machine"]["cores"] = json!(0);
            v["commit"] = json!("x");
        }),
        ["command", "commit", "machine.cores"]
    );
}

// AC: MP-01.7, MP-01.8
#[test]
fn saving_and_loading_gives_the_same_value_and_saving_refuses_a_bad_one() {
    let results = sweep();
    let saved = results::save(&results).expect("a valid file saves");
    assert_eq!(
        results::load(&saved).expect("the saved text loads"),
        results
    );
    let mut bad = sweep();
    bad.command = String::new();
    assert_eq!(paths(results::save(&bad).map(|_| ())), ["command"]);
}

// AC: MP-01.7
#[test]
fn a_file_with_a_byte_order_mark_and_crlf_loads() {
    let text = format!("\u{feff}{}", example(EXAMPLE).replace('\n', "\r\n"));
    assert_eq!(results::load(&text).expect("it loads"), sweep());
}

// AC: MP-01.7
#[test]
fn conditions_are_written_bare_and_an_integer_becomes_a_number() {
    let value = conditions(&[
        ("count", ConditionValue::Number(3.0)),
        ("scene", ConditionValue::Text("bumps-1".to_owned())),
    ]);
    let written = serde_json::to_value(&value).expect("written");
    assert_eq!(written, json!({"count": 3.0, "scene": "bumps-1"}));
    let read: Conditions =
        serde_json::from_str(r#"{"count": 3, "scene": "bumps-1"}"#).expect("read");
    assert_eq!(read, value);
    assert_eq!(read.get("count"), Some(&ConditionValue::Number(3.0)));
    assert_eq!(read.get("missing"), None);
    let names: Vec<&str> = read.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["count", "scene"]);
}

// AC: MP-01.4, MP-01.7
#[test]
fn conditions_survive_messagepack_without_json() {
    let value = conditions(&[
        ("count", ConditionValue::Number(3.0)),
        ("ratio", ConditionValue::Number(0.1)),
        ("scene", ConditionValue::Text("bumps-1".to_owned())),
    ]);
    for bytes in [
        rmp_serde::to_vec(&value).expect("written"),
        rmp_serde::to_vec_named(&value).expect("written"),
    ] {
        let back: Conditions = rmp_serde::from_slice(&bytes).expect("read back");
        assert_eq!(back, value);
    }
    // An integer written by another program reads as a number.
    let integer = rmp_serde::to_vec(&BTreeMap::from([("n", 7_u8)])).expect("written");
    let read: Conditions = rmp_serde::from_slice(&integer).expect("read");
    assert_eq!(read.get("n"), Some(&ConditionValue::Number(7.0)));
}

// AC: MP-01.4, MP-01.7
#[test]
fn a_condition_given_twice_is_refused_in_messagepack_too() {
    // A map of two entries with the same key, written by hand: fixmap(2), "a": 1, "a": 2.
    let bytes = [0x82, 0xa1, b'a', 0x01, 0xa1, b'a', 0x02];
    let result = rmp_serde::from_slice::<Conditions>(&bytes);
    assert!(result.is_err(), "{result:?}");
    let bool_value = [0x81, 0xa1, b'a', 0xc3];
    assert!(rmp_serde::from_slice::<Conditions>(&bool_value).is_err());
}

// AC: MP-01.7, MP-01.8
#[test]
fn the_two_zeros_are_the_same_condition() {
    assert_eq!(
        edited(|r| {
            r.values[0].conditions = Some(conditions(&[("x", ConditionValue::Number(0.0))]));
            r.values[1].conditions = Some(conditions(&[("x", ConditionValue::Number(-0.0))]));
        }),
        ["values[1]"]
    );
}
