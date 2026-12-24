//! The strike report format: the example loads, and each rejection of §6.5 names its path. The
//! example has attempts; `searched` is the same report without them, for the rules of a search.

use motion_formats::strike::{self, Strike, Strikes};
use motion_formats::{FormatError, body};
use serde_json::{Value, json};

use crate::support::{change, example, parse_path, paths};

const EXAMPLE: &str = "punch.strikes.json";

/// The example as a value: three attempts, two strikes.
pub fn punch() -> Strikes {
    strike::load(&example(EXAMPLE)).expect("the example loads")
}

/// The example without attempts: strikes of the part `hand` at steps 34 and 154.
fn searched() -> Strikes {
    let mut report = punch();
    report.attempts = None;
    for strike in &mut report.strikes {
        strike.attempt = None;
    }
    report
}

fn verdict(mut report: Strikes, edit: impl FnOnce(&mut Strikes)) -> Vec<String> {
    edit(&mut report);
    paths(strike::validate(&report))
}

/// The paths of the problems of the example after `edit`.
pub fn with_attempts(edit: impl FnOnce(&mut Strikes)) -> Vec<String> {
    verdict(punch(), edit)
}

/// The paths of the problems of the example without attempts after `edit`.
pub fn without_attempts(edit: impl FnOnce(&mut Strikes)) -> Vec<String> {
    verdict(searched(), edit)
}

pub fn json_after(edit: impl FnOnce(&mut Value)) -> String {
    let mut value: Value = serde_json::from_str(&example(EXAMPLE)).expect("the example is JSON");
    edit(&mut value);
    value.to_string()
}

pub fn none() -> Vec<String> {
    Vec::new()
}

pub fn at(path: &str) -> Vec<String> {
    vec![path.to_owned()]
}

/// A strike of part `part` at `step` that extends at 3 m/s, for a report without attempts.
pub fn hit(part: &str, step: u32) -> Strike {
    Strike {
        attempt: None,
        part: part.to_owned(),
        step,
        velocity: [0.0, 0.0, 3.0],
        relative_velocity: [0.0, 0.0, 3.0],
        momentum_change: [0.0, 0.0, 3.0],
        direction: [0.0, 0.0, 1.0],
        helper_share: 0.0,
    }
}

// AC: MP-01.5, MP-01.8
#[test]
fn the_example_loads_and_has_the_documented_shape() {
    let report = punch();
    assert_eq!(report.episode, "punch.episode.msgpack");
    assert_eq!(report.detection.window, 6);
    assert_eq!(report.attempts.as_ref().map(Vec::len), Some(3));
    let attempts: Vec<_> = report.strikes.iter().map(|s| s.attempt).collect();
    assert_eq!(attempts, [Some(0), Some(2)], "the second attempt missed");
}

// AC: MP-01.5, MP-01.8
#[test]
fn the_example_saves_as_indented_json_and_loads_again() {
    let report = punch();
    let text = strike::save(&report).expect("valid");
    assert!(text.contains("\n  \"episode\""), "indented");
    assert!(text.ends_with('\n'));
    assert_eq!(strike::load(&text).expect("loads"), report);
    let searched = strike::save(&searched()).expect("valid");
    assert!(
        !searched.contains("attempt"),
        "optional keys are not written"
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn save_refuses_an_invalid_report() {
    let mut report = punch();
    report.episode.clear();
    assert_eq!(paths(strike::save(&report).map(|_| ())), at("episode"));
}

// AC: MP-01.5, MP-01.8
#[test]
fn the_example_fits_the_example_body() {
    let doll = body::load(&example("doll.body.ron")).expect("the doll loads");
    assert!(
        punch()
            .strikes
            .iter()
            .all(|s| doll.part_index(&s.part).is_some()),
        "the strikes name parts of the doll"
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn the_format_and_version_keys_are_checked_first() {
    let wrong = change(&example(EXAMPLE), "\"strikes\"", "\"clip\"");
    assert!(matches!(
        strike::load(&wrong),
        Err(FormatError::WrongFormat {
            expected: "strikes"
        })
    ));
    let v2 = change(
        &example(EXAMPLE),
        "\"version\": 1",
        "\"version\": 2, \"later\": 1",
    );
    assert!(matches!(
        strike::load(&v2),
        Err(FormatError::UnsupportedVersion {
            format: "strikes",
            version: 2
        })
    ));
}

// AC: MP-01.5, MP-01.8
#[test]
fn an_unknown_key_is_a_parse_error_at_every_level() {
    let load = |text: String| parse_path(strike::load(&text).map(|_| ()));
    assert_eq!(load(json_after(|v| v["extra"] = json!(1))), "extra");
    assert_eq!(
        load(json_after(|v| v["detection"]["extra"] = json!(1))),
        "detection.extra"
    );
    assert_eq!(
        load(json_after(|v| v["attempts"][1]["extra"] = json!(1))),
        "attempts[1].extra"
    );
    assert_eq!(
        load(json_after(|v| v["strikes"][0]["extra"] = json!(1))),
        "strikes[0].extra"
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn a_missing_key_and_a_negative_count_are_parse_errors() {
    let missing = json_after(|v| {
        v["detection"]
            .as_object_mut()
            .expect("object")
            .remove("window");
    });
    assert_eq!(parse_path(strike::load(&missing).map(|_| ())), "detection");
    let negative = json_after(|v| v["detection"]["min_gap"] = json!(-1));
    assert_eq!(
        parse_path(strike::load(&negative).map(|_| ())),
        "detection.min_gap"
    );
    let fraction = json_after(|v| v["strikes"][0]["step"] = json!(34.5));
    assert_eq!(
        parse_path(strike::load(&fraction).map(|_| ())),
        "strikes[0].step"
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn an_empty_episode_name_is_refused() {
    assert_eq!(with_attempts(|r| r.episode.clear()), at("episode"));
}

// AC: MP-01.5, MP-01.8
#[test]
fn a_direction_must_have_length_one() {
    for direction in [[0.0, 0.0, 0.0], [0.0, 0.0, 1.01], [f32::NAN, 0.0, 1.0]] {
        let got = with_attempts(|r| r.strikes[0].direction = direction);
        assert_eq!(got, at("strikes[0].direction"), "{direction:?}");
    }
    assert_eq!(
        with_attempts(|r| r.strikes[0].direction = [0.0, 0.0, 1.0005]),
        none()
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn a_helper_share_must_not_be_negative() {
    for share in [-0.5, f32::NAN, f32::INFINITY] {
        let got = with_attempts(|r| r.strikes[1].helper_share = share);
        assert_eq!(got, at("strikes[1].helper_share"));
    }
}

// AC: MP-01.5, MP-01.8
#[test]
fn every_number_of_a_strike_is_finite() {
    let got = with_attempts(|r| {
        r.strikes[0].velocity[1] = f32::INFINITY;
        r.strikes[0].momentum_change[2] = f32::NAN;
        r.strikes[1].relative_velocity[0] = f32::NAN;
    });
    assert_eq!(
        got,
        [
            "strikes[0].velocity",
            "strikes[0].momentum_change",
            "strikes[1].relative_velocity"
        ]
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn the_limb_must_extend() {
    for relative in [[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [0.0, 0.0, -3.0]] {
        let got = without_attempts(|r| {
            r.detection.min_speed = 0.0;
            r.strikes[1].relative_velocity = relative;
        });
        assert_eq!(got, at("strikes[1].relative_velocity"), "{relative:?}");
    }
    let with = with_attempts(|r| r.strikes[0].relative_velocity = [0.0, 0.0, -3.0]);
    assert_eq!(
        with,
        at("strikes[0].relative_velocity"),
        "also with attempts"
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn a_negative_setting_is_refused() {
    for speed in [-1.0, f32::NAN] {
        assert_eq!(
            without_attempts(|r| r.detection.min_speed = speed),
            at("detection.min_speed")
        );
    }
    assert_eq!(without_attempts(|r| r.detection.min_speed = 0.0), none());
    assert_eq!(
        with_attempts(|r| r.detection.min_speed = -1.0),
        at("detection.min_speed")
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn a_window_is_one_step_or_more() {
    assert_eq!(
        with_attempts(|r| r.detection.window = 0),
        at("detection.window")
    );
    assert_eq!(with_attempts(|r| r.detection.window = 1), none());
}

// AC: MP-01.5, MP-01.8
#[test]
fn the_first_window_steps_do_not_count() {
    let early = |step| without_attempts(|r| r.strikes[0].step = step);
    assert_eq!(early(5), at("strikes[0].step"));
    assert_eq!(early(6), none());
    let early = with_attempts(|r| {
        r.attempts.as_mut().expect("attempts")[0].first_step = 0;
        r.strikes[0].step = 5;
    });
    assert_eq!(early, at("strikes[0].step"), "also with attempts");
}
