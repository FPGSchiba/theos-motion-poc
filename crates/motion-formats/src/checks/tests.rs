use super::*;

fn problems(checks: Checks) -> Vec<(String, String)> {
    match checks.finish() {
        Err(FormatError::Invalid(list)) => list.into_iter().map(|p| (p.path, p.message)).collect(),
        Ok(()) => Vec::new(),
        Err(other) => panic!("unexpected {other:?}"),
    }
}

fn paths(checks: Checks) -> Vec<String> {
    problems(checks).into_iter().map(|(path, _)| path).collect()
}

#[test]
fn an_empty_collection_finishes_ok() {
    assert!(Checks::new().finish().is_ok());
}

#[test]
fn require_reports_only_a_false_condition() {
    let mut c = Checks::new();
    c.require(true, "a", "fine");
    c.require(false, format_args!("b[{}]", 2), "broken");
    assert_eq!(problems(c), vec![("b[2]".to_owned(), "broken".to_owned())]);
}

#[test]
fn two_broken_rules_give_two_problems() {
    let mut c = Checks::new();
    c.positive("mass", 0.0);
    c.finite("pos", &[f32::NAN]);
    assert_eq!(paths(c), ["mass", "pos"]);
}

#[test]
fn finite_rejects_nan_and_infinity() {
    let mut c = Checks::new();
    c.finite("ok", &[0.0, -1.0, 1e30]);
    c.finite("nan", &[0.0, f32::NAN]);
    c.finite("inf", &[f32::INFINITY]);
    c.finite("neg", &[f32::NEG_INFINITY]);
    assert_eq!(paths(c), ["nan", "inf", "neg"]);
}

#[test]
fn positive_rejects_zero_negative_nan_and_infinity() {
    let mut c = Checks::new();
    c.positive("ok", 0.001);
    for (i, v) in [0.0, -1.0, f32::NAN, f32::INFINITY].into_iter().enumerate() {
        c.positive(format_args!("bad{i}"), v);
    }
    assert_eq!(paths(c), ["bad0", "bad1", "bad2", "bad3"]);
}

#[test]
fn not_negative_accepts_zero_only_when_finite() {
    let mut c = Checks::new();
    c.not_negative("zero", 0.0);
    c.not_negative("one", 1.0);
    c.not_negative("neg", -0.001);
    c.not_negative("nan", f32::NAN);
    c.not_negative("inf", f32::INFINITY);
    assert_eq!(paths(c), ["neg", "nan", "inf"]);
}

#[test]
fn unit_quaternion_allows_a_tolerance_of_1e_3() {
    let mut c = Checks::new();
    c.unit_quaternion("identity", &[0.0, 0.0, 0.0, 1.0]);
    c.unit_quaternion("close", &[0.0, 0.0, 0.0, 1.0009]);
    c.unit_quaternion("far", &[0.0, 0.0, 0.0, 1.002]);
    c.unit_quaternion("zero", &[0.0; 4]);
    c.unit_quaternion("nan", &[f32::NAN, 0.0, 0.0, 1.0]);
    c.unit_quaternion("inf", &[f32::INFINITY, 0.0, 0.0, 0.0]);
    assert_eq!(paths(c), ["far", "zero", "nan", "inf"]);
}

#[test]
fn unit_vector_allows_a_tolerance_of_1e_3() {
    let mut c = Checks::new();
    c.unit_vector("y", &[0.0, 1.0, 0.0]);
    c.unit_vector("long", &[0.0, 2.0, 0.0]);
    c.unit_vector("zero", &[0.0; 3]);
    c.unit_vector("nan", &[0.0, f32::NAN, 0.0]);
    assert_eq!(paths(c), ["long", "zero", "nan"]);
}

#[test]
fn not_empty_rejects_the_empty_string() {
    let mut c = Checks::new();
    c.not_empty("a", "x");
    c.not_empty("b", "");
    assert_eq!(paths(c), ["b"]);
}

#[test]
fn names_must_be_non_empty_and_unique_and_the_later_entry_is_named() {
    let mut c = Checks::new();
    c.names("parts", "name", ["pelvis", "chest", "pelvis", "", "arm"]);
    assert_eq!(paths(c), ["parts[2].name", "parts[3].name"]);
    let mut c = Checks::new();
    c.names("parts", "name", ["a", "b"]);
    assert!(c.finish().is_ok());
}

#[test]
fn relative_path_refuses_empty_absolute_parent_and_backslash() {
    let mut c = Checks::new();
    for (i, ok) in ["a.json", "dir/a.json", "a..b", "./a", "dir/.hidden"]
        .into_iter()
        .enumerate()
    {
        c.relative_path(format_args!("ok{i}"), ok);
    }
    assert!(c.finish().is_ok());
    let mut c = Checks::new();
    let bad = [
        "",
        "/etc/x",
        "C:/x",
        "c:x",
        "../x",
        "a/../x",
        "a\\b",
        "..",
        "\\\\host\\x",
    ];
    for (i, bad) in bad.into_iter().enumerate() {
        c.relative_path(format_args!("bad{i}"), bad);
    }
    assert_eq!(problems(c).len(), bad.len());
}

#[test]
fn commit_is_forty_lower_case_hex_digits() {
    let good = "0123456789abcdef0123456789abcdef01234567";
    let mut c = Checks::new();
    c.commit("ok", good);
    c.commit("upper", &good.to_uppercase());
    c.commit("short", &good[1..]);
    c.commit("long", &format!("{good}0"));
    c.commit("letter", &good.replace('0', "g"));
    c.commit("empty", "");
    assert_eq!(paths(c), ["upper", "short", "long", "letter", "empty"]);
}

#[test]
fn sha256_is_sixty_four_lower_case_hex_digits() {
    let good = "ab".repeat(32);
    let mut c = Checks::new();
    c.sha256("ok", &good);
    c.sha256("upper", &good.to_uppercase());
    c.sha256("short", &good[1..]);
    assert_eq!(paths(c), ["upper", "short"]);
}

#[test]
fn messages_never_repeat_the_value() {
    let mut c = Checks::new();
    c.commit("c", "SECRET-VALUE");
    c.relative_path("p", "../SECRET-VALUE");
    c.names("n", "name", ["SECRET-VALUE", "SECRET-VALUE"]);
    for (_, message) in problems(c) {
        assert!(!message.contains("SECRET"), "{message}");
    }
}

#[test]
fn nested_prefixes_the_paths_of_a_nested_value() {
    let mut inner = Checks::new();
    inner.positive("parts[0].mass", 0.0);
    inner.require(false, "", "whole value");
    inner.require(false, "[1]", "indexed");
    let mut outer = Checks::new();
    outer.nested("header.body", inner.finish());
    outer.nested("fine", Ok(()));
    assert_eq!(
        paths(outer),
        ["header.body.parts[0].mass", "header.body", "header.body[1]"]
    );
}

#[test]
fn nested_turns_another_error_into_a_problem_at_the_prefix() {
    let mut outer = Checks::new();
    outer.nested("body", Err(FormatError::WrongFormat { expected: "body" }));
    assert_eq!(paths(outer), ["body"]);
}
