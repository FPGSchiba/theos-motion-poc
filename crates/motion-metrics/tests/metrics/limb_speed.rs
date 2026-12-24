//! Tests of the peak and spread of limb speed (task 6). Every episode is synthetic: the walker
//! stands at rest and only velocities are set. The hand (2 kg) hangs on the arm (3 kg) with its
//! shoulder at (0.25, 1.5, 0), so a hand that moves along +X extends; the momentum change of the
//! limb is then 3 kg times the arm's velocity plus 2 kg times the hand's. The back hand of
//! `two_handed` weighs 4 kg and extends along -X.

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::{EndReason, Header, Step};
use motion_formats::results::Measure;
use motion_formats::strike::Attempt;
use motion_metrics::{Episode, Input, MetricsError, StrikeMode, Totals};

use crate::support::{chest_strikes, episode, episode_with, header, index, two_handed};

/// A change that gives the hand `(step, hand speed, arm speed)` along +X in those steps.
fn punches(list: &[(u32, f32, f32)]) -> impl Fn(u32, &mut Step) {
    let (hand, arm, list) = (index("hand"), index("arm"), list.to_vec());
    move |n, step| {
        if let Some(&(_, speed, arm_speed)) = list.iter().find(|(at, _, _)| *at == n) {
            step.parts[hand].velocity = [speed, 0.0, 0.0];
            step.parts[arm].velocity = [arm_speed, 0.0, 0.0];
        }
    }
}

fn totals(episode: &Episode, strikes: StrikeMode<'_>) -> Result<Totals, MetricsError> {
    Totals::of(&Input {
        episode,
        strikes,
        reference: None,
    })
}

fn measures(totals: &Totals) -> Vec<Measure> {
    totals
        .measures(&Conditions::default())
        .expect("no condition is reserved")
}

/// The value called `name` of the part `part`, when it is written.
fn of(measures: &[Measure], name: &str, part: &str) -> Option<f64> {
    measures
        .iter()
        .find(|m| {
            let given = m.conditions.as_ref().and_then(|c| c.get("part"));
            m.name == name && given == Some(&ConditionValue::Text(part.to_owned()))
        })
        .map(|m| m.value)
}

fn near(value: Option<f64>, expected: f64) {
    let value = value.expect("the value is written");
    assert!((value - expected).abs() < 1e-4, "{value} vs {expected}");
}

fn searched(episode: &Episode) -> Vec<Measure> {
    measures(&totals(episode, StrikeMode::Search).expect("measurable"))
}

fn attempt(part: &str, first_step: u32, last_step: u32) -> Attempt {
    Attempt {
        part: part.to_owned(),
        first_step,
        last_step,
    }
}

fn broken(header: Header) -> Episode {
    episode_with(header, 60, EndReason::Finished, |n, step| {
        if n == 5 {
            step.parts[0].position[0] = f32::NAN;
        }
    })
}

// AC: MP-07.1, MP-07.3
#[test]
fn the_peak_and_spread_are_those_of_the_speeds_over_all_episodes() {
    let first = episode(60, punches(&[(20, 4.0, 0.0), (50, 6.0, 4.0)]));
    let second = episode(60, punches(&[(20, 5.0, 2.0)]));
    let sum = totals(&first, StrikeMode::Search).expect("ok")
        + totals(&second, StrikeMode::Search).expect("ok");
    let measures = measures(&sum);
    assert_eq!(of(&measures, "strikes", "hand"), Some(3.0));
    // Speeds 4, 5 and 6: mean 5, sample deviation 1.
    near(of(&measures, "peak_limb_speed", "hand"), 5.0);
    near(of(&measures, "peak_limb_speed_spread", "hand"), 20.0);
    // Momentum changes 3·0 + 2·4 = 8, 3·2 + 2·5 = 16 and 3·4 + 2·6 = 24: mean 16, deviation 8.
    near(of(&measures, "momentum_change_spread", "hand"), 50.0);
    assert_eq!(of(&measures, "attempts", "hand"), None);
    assert_eq!(of(&measures, "missed_attempts", "hand"), None);
}

// AC: MP-07.1, MP-07.3
#[test]
fn the_peak_is_relative_to_the_pelvis() {
    // The pelvis moves at 2 m/s along +X in every step, the limb with it; the hand reaches 7 m/s
    // in step 20: relative to the pelvis that is 5 m/s.
    let (pelvis, hand, arm) = (index("pelvis"), index("hand"), index("arm"));
    let episode = episode(60, move |n, step| {
        for part in [pelvis, hand, arm] {
            step.parts[part].velocity = [2.0, 0.0, 0.0];
        }
        if n == 20 {
            step.parts[hand].velocity = [7.0, 0.0, 0.0];
        }
    });
    let measures = searched(&episode);
    assert_eq!(of(&measures, "strikes", "hand"), Some(1.0));
    near(of(&measures, "peak_limb_speed", "hand"), 5.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn the_order_of_the_episodes_does_not_matter() {
    let first = totals(&episode(60, punches(&[(20, 4.0, 0.0)])), StrikeMode::Search).expect("ok");
    let second = totals(&episode(60, punches(&[(20, 6.0, 1.0)])), StrikeMode::Search).expect("ok");
    let (a, b) = (
        measures(&(first.clone() + second.clone())),
        measures(&(second + first)),
    );
    near(of(&a, "peak_limb_speed", "hand"), 5.0);
    near(of(&b, "peak_limb_speed", "hand"), 5.0);
    near(
        of(&a, "peak_limb_speed_spread", "hand"),
        2.0_f64.sqrt() / 5.0 * 100.0,
    );
    near(
        of(&b, "peak_limb_speed_spread", "hand"),
        2.0_f64.sqrt() / 5.0 * 100.0,
    );
}

// AC: MP-07.1, MP-07.3
#[test]
fn one_strike_has_a_peak_and_no_spread() {
    let measures = searched(&episode(60, punches(&[(20, 5.0, 0.0)])));
    assert_eq!(of(&measures, "strikes", "hand"), Some(1.0));
    near(of(&measures, "peak_limb_speed", "hand"), 5.0);
    assert_eq!(of(&measures, "peak_limb_speed_spread", "hand"), None);
    assert_eq!(of(&measures, "momentum_change_spread", "hand"), None);
}

// AC: MP-07.1, MP-07.3
#[test]
fn no_strike_has_a_count_of_0_and_nothing_else() {
    let measures = searched(&episode(60, punches(&[(20, 2.0, 0.0)])));
    assert_eq!(of(&measures, "strikes", "hand"), Some(0.0));
    for name in [
        "peak_limb_speed",
        "peak_limb_speed_spread",
        "momentum_change_spread",
    ] {
        assert_eq!(of(&measures, name, "hand"), None, "{name}");
    }
}

// AC: MP-07.1, MP-07.3
#[test]
fn momentum_changes_of_0_have_no_spread() {
    // 3·(-2) + 2·3 = 0 and 3·(-4) + 2·6 = 0.
    let measures = searched(&episode(60, punches(&[(20, 3.0, -2.0), (50, 6.0, -4.0)])));
    assert_eq!(of(&measures, "strikes", "hand"), Some(2.0));
    // Speeds 3 and 6: mean 4.5, deviation 3/√2.
    near(
        of(&measures, "peak_limb_speed_spread", "hand"),
        3.0 / 2.0_f64.sqrt() / 4.5 * 100.0,
    );
    assert_eq!(of(&measures, "momentum_change_spread", "hand"), None);
}

// AC: MP-07.1, MP-07.3
#[test]
fn attempts_count_and_the_missed_ones_are_the_difference() {
    let episode = episode(60, punches(&[(20, 4.0, 0.0), (45, 5.0, 0.0)]));
    let attempts = [
        attempt("hand", 10, 30),
        attempt("hand", 40, 50),
        attempt("hand", 52, 59),
    ];
    let measures = measures(&totals(&episode, StrikeMode::Attempts(&attempts)).expect("ok"));
    assert_eq!(of(&measures, "attempts", "hand"), Some(3.0));
    assert_eq!(of(&measures, "strikes", "hand"), Some(2.0));
    assert_eq!(of(&measures, "missed_attempts", "hand"), Some(1.0));
    near(of(&measures, "peak_limb_speed", "hand"), 4.5);
}

// AC: MP-07.1, MP-07.3
#[test]
fn an_empty_list_of_attempts_still_writes_the_counts() {
    let episode = episode(60, punches(&[(20, 4.0, 0.0)]));
    let measures = measures(&totals(&episode, StrikeMode::Attempts(&[])).expect("ok"));
    assert_eq!(of(&measures, "attempts", "hand"), Some(0.0));
    assert_eq!(of(&measures, "missed_attempts", "hand"), Some(0.0));
    assert_eq!(of(&measures, "strikes", "hand"), Some(0.0));
}

// AC: MP-07.1, MP-07.3
#[test]
fn two_strikers_stay_apart() {
    let header = two_handed();
    let back = header.body.part_index("back_hand").expect("a part");
    let episode = episode_with(header, 60, EndReason::Finished, |n, step| {
        punches(&[(20, 5.0, 0.0)])(n, step);
        // Along -X, with 4 kg: momentum changes of 28 and 36.
        if n == 30 || n == 50 {
            let speed = if n == 30 { 7.0 } else { 9.0 };
            step.parts[back].velocity = [-speed, 0.0, 0.0];
        }
    });
    let measures = searched(&episode);
    assert_eq!(of(&measures, "strikes", "hand"), Some(1.0));
    assert_eq!(of(&measures, "strikes", "back_hand"), Some(2.0));
    near(of(&measures, "peak_limb_speed", "hand"), 5.0);
    near(of(&measures, "peak_limb_speed", "back_hand"), 8.0);
    let spread = 2.0_f64.sqrt() / 8.0 * 100.0;
    near(of(&measures, "peak_limb_speed_spread", "back_hand"), spread);
    // Momentum changes 28 and 36: mean 32, deviation 4·√2.
    near(
        of(&measures, "momentum_change_spread", "back_hand"),
        4.0 * 2.0_f64.sqrt() / 32.0 * 100.0,
    );
    assert_eq!(of(&measures, "peak_limb_speed_spread", "hand"), None);
}

// AC: MP-07.1, MP-07.3
#[test]
fn skipped_strikes_give_none_of_these_values() {
    let episode = episode(60, punches(&[(20, 5.0, 0.0)]));
    let measures = measures(&totals(&episode, StrikeMode::Skip).expect("ok"));
    let names = [
        "strikes",
        "attempts",
        "missed_attempts",
        "peak_limb_speed",
        "peak_limb_speed_spread",
        "momentum_change_spread",
    ];
    for name in names {
        assert!(measures.iter().all(|m| m.name != name), "{name}");
    }
    assert!(measures.iter().any(|m| m.name == "episodes"));
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_broken_episode_counts_its_attempts_all_as_missed() {
    let attempts = [
        attempt("hand", 0, 10),
        attempt("hand", 20, 30),
        attempt("hand", 40, 50),
    ];
    let broken = broken(header());
    let measures = measures(&totals(&broken, StrikeMode::Attempts(&attempts)).expect("ok"));
    assert_eq!(of(&measures, "attempts", "hand"), Some(3.0));
    assert_eq!(of(&measures, "missed_attempts", "hand"), Some(3.0));
    assert_eq!(of(&measures, "strikes", "hand"), Some(0.0));
    assert_eq!(of(&measures, "peak_limb_speed", "hand"), None);
    let value = |name: &str| measures.iter().find(|m| m.name == name).map(|m| m.value);
    assert_eq!(value("broken_episodes"), Some(1.0));
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_broken_episode_adds_its_misses_to_the_good_ones() {
    let good = episode(60, punches(&[(20, 4.0, 0.0), (45, 6.0, 0.0)]));
    let attempts = [attempt("hand", 10, 30), attempt("hand", 40, 50)];
    let sum = totals(&good, StrikeMode::Attempts(&attempts)).expect("ok")
        + totals(&broken(header()), StrikeMode::Attempts(&attempts)).expect("ok");
    let measures = measures(&sum);
    assert_eq!(of(&measures, "attempts", "hand"), Some(4.0));
    assert_eq!(of(&measures, "strikes", "hand"), Some(2.0));
    assert_eq!(of(&measures, "missed_attempts", "hand"), Some(2.0));
    near(of(&measures, "peak_limb_speed", "hand"), 5.0);
}

// AC: MP-07.1, MP-07.3
#[test]
fn strikes_of_a_searched_episode_hide_no_miss() {
    let episode = episode(60, punches(&[(20, 4.0, 0.0)]));
    // The hand is at rest from step 40 to 50: a miss.
    let attempts = [attempt("hand", 10, 30), attempt("hand", 40, 50)];
    let sum = totals(&episode, StrikeMode::Search).expect("ok")
        + totals(&episode, StrikeMode::Attempts(&attempts)).expect("ok");
    let measures = measures(&sum);
    assert_eq!(of(&measures, "strikes", "hand"), Some(2.0));
    assert_eq!(of(&measures, "attempts", "hand"), Some(2.0));
    assert_eq!(of(&measures, "missed_attempts", "hand"), Some(1.0));
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_broken_episode_whose_strikes_are_skipped_gives_counts_and_no_strike_values() {
    let measures = measures(&totals(&broken(header()), StrikeMode::Skip).expect("ok"));
    let value = |name: &str| measures.iter().find(|m| m.name == name).map(|m| m.value);
    assert_eq!(value("episodes"), Some(1.0));
    assert_eq!(value("broken_episodes"), Some(1.0));
    for name in ["strikes", "attempts", "missed_attempts"] {
        assert_eq!(value(name), None, "{name}");
    }
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_broken_episode_that_is_searched_has_0_strikes() {
    let measures = searched(&broken(header()));
    assert_eq!(of(&measures, "strikes", "hand"), Some(0.0));
    assert_eq!(of(&measures, "attempts", "hand"), None);
}

// AC: MP-07.1
#[test]
fn bad_attempts_are_an_error_for_a_broken_episode_too() {
    let broken = broken(header());
    let unknown = [attempt("arm", 0, 10)];
    let backwards = [attempt("hand", 10, 9)];
    assert!(matches!(
        totals(&broken, StrikeMode::Attempts(&unknown)),
        Err(MetricsError::AttemptPart { attempt: 0, .. })
    ));
    assert!(matches!(
        totals(&broken, StrikeMode::Attempts(&backwards)),
        Err(MetricsError::AttemptSteps { attempt: 0 })
    ));
}

// AC: MP-07.1
#[test]
fn a_striker_without_a_limb_is_an_error_unless_skipped() {
    let attempts = [attempt("hand", 0, 10)];
    for episode in [
        episode_with(chest_strikes(header()), 60, EndReason::Finished, |_, _| {}),
        broken(chest_strikes(header())),
    ] {
        for mode in [StrikeMode::Search, StrikeMode::Attempts(&attempts)] {
            let result = totals(&episode, mode);
            assert!(
                matches!(&result, Err(MetricsError::StrikerWithoutLimb { part }) if part == "chest"),
                "{result:?}"
            );
        }
        let skipped = measures(&totals(&episode, StrikeMode::Skip).expect("skipped"));
        assert!(skipped.iter().any(|m| m.name == "episodes"));
        assert!(skipped.iter().all(|m| m.name != "strikes"));
    }
}

// AC: MP-07.1
#[test]
fn a_velocity_too_large_for_single_precision_is_an_error_that_names_part_and_step() {
    let episode = episode(60, |n, step| {
        if n == 20 {
            step.parts[index("hand")].velocity = [1e38, 0.0, 0.0];
            step.parts[index("arm")].velocity = [1e38, 0.0, 0.0];
        }
    });
    let attempts = [attempt("hand", 10, 30)];
    for mode in [StrikeMode::Search, StrikeMode::Attempts(&attempts)] {
        let result = totals(&episode, mode);
        assert!(
            matches!(&result, Err(MetricsError::StrikeNotFinite { part, step: 20 }) if part == "hand"),
            "{result:?}"
        );
    }
    let report = motion_metrics::report(&episode, "big.episode", &motion_metrics::DETECTION, None);
    assert!(
        matches!(&report, Err(MetricsError::StrikeNotFinite { part, step: 20 }) if part == "hand"),
        "{report:?}"
    );
}
