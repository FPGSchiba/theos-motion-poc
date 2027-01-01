//! Tests of the judgement of a strike against its target (P12 spec, §5.8). Every episode is
//! synthetic: the walker stands at rest, its hand at (1, 1.5, 0), and only the hand's velocity, its
//! place, falls and broken numbers are set. The strike is due in step 40 and was announced 20 steps
//! before.

use motion_formats::conditions::Conditions;
use motion_formats::episode::Step;
use motion_metrics::{Aim, Aimed, Episode, MetricsError, aim_counts, aim_measures};

use crate::support::{episode, fall_in_step, index, numbers, value};

const DUE: u32 = 40;
const NOTICE: u32 = 20;
/// Where the hand rests.
const HAND: [f32; 3] = [1.0, 1.5, 0.0];
/// The steps of an episode: long enough for the whole attempt, which ends in step 55.
const STEPS: u32 = 80;

fn aim_at(target: [f32; 3]) -> Aim {
    Aim {
        part: "hand".to_owned(),
        due_step: DUE,
        notice_steps: NOTICE,
        target,
    }
}

/// An episode with a peak of the hand in each of `peaks`; `more` may change the steps further.
fn played(steps: u32, peaks: &[u32], more: impl Fn(u32, &mut Step)) -> Episode {
    let place = index("hand");
    let peaks = peaks.to_vec();
    episode(steps, move |n, step| {
        if peaks.contains(&n) {
            step.parts[place].velocity = [5.0, 0.0, 0.0];
        }
        more(n, step);
    })
}

/// The hand is at `z` in every step of `from` to `until`, not included.
fn hand_at(z: f32, from: u32, until: u32) -> impl Fn(u32, &mut Step) {
    let place = index("hand");
    move |n, step| {
        if (from..until).contains(&n) {
            step.parts[place].position[2] = z;
        }
    }
}

/// The hand has a number that cannot be measured in step `at`.
fn broken_in(at: u32) -> impl Fn(u32, &mut Step) {
    let place = index("hand");
    move |n, step| {
        if n == at {
            step.parts[place].position = [f32::NAN; 3];
        }
    }
}

fn judged(episode: &Episode, aim: &Aim) -> Aimed {
    Aimed::of(episode, aim).expect("the episode can be judged")
}

/// The judgement of a hand that rests on its target, with peaks in `peaks`.
fn with_peaks(peaks: &[u32]) -> Aimed {
    judged(&played(STEPS, peaks, |_, _| {}), &aim_at(HAND))
}

// AC: MP-12.2
#[test]
fn the_attempt_runs_from_the_notice_to_fifteen_steps_after_the_due_step() {
    let attempt = aim_at(HAND).attempt();
    assert_eq!(
        (attempt.part.as_str(), attempt.first_step, attempt.last_step),
        ("hand", DUE + 1 - NOTICE, DUE + 15)
    );
}

// AC: MP-12.2
#[test]
fn exactly_two_tenths_of_a_metre_is_on_target_and_the_next_single_is_not() {
    let episode = played(STEPS, &[], |_, _| {});
    let exact = judged(&episode, &aim_at([1.0, 1.5, 0.2_f32]));
    assert!(exact.on_target());
    assert!(exact.past_target());
    let above = judged(&episode, &aim_at([1.0, 1.5, 0.2_f32.next_up()]));
    assert!(!above.on_target());
    assert!(!above.past_target());
    let distance = above.distance.expect("the hand got there");
    assert!((distance - 0.2).abs() < 1e-6, "{distance}");
}

// AC: MP-12.2
#[test]
fn the_distance_is_read_at_the_end_of_the_due_step() {
    // The hand is on the target in step 40 only: 0.5 m from it before and after.
    let episode = played(STEPS, &[], |n, step| {
        hand_at(0.5, 0, DUE)(n, step);
        hand_at(0.5, DUE + 1, STEPS)(n, step);
    });
    let aimed = judged(&episode, &aim_at(HAND));
    assert_eq!(aimed.distance, Some(0.0));
    assert!(aimed.on_target());
    assert_eq!(aimed.closest, Some(0.0));
}

// AC: MP-12.2
#[test]
fn peaks_one_step_early_and_late_are_on_time_and_two_are_not() {
    for (peak, delay, on_time) in [
        (DUE - 2, -2, false),
        (DUE - 1, -1, true),
        (DUE, 0, true),
        (DUE + 1, 1, true),
        (DUE + 2, 2, false),
    ] {
        let aimed = with_peaks(&[peak]);
        assert_eq!(aimed.peak_delay_steps, Some(delay), "peak in step {peak}");
        assert_eq!(aimed.on_time(), on_time, "peak in step {peak}");
        assert!(aimed.on_target());
    }
}

// AC: MP-12.2
#[test]
fn a_peak_outside_the_attempt_does_not_count() {
    // The attempt is steps 21 to 55.
    for peak in [DUE - NOTICE, DUE + 16] {
        let aimed = with_peaks(&[peak]);
        assert_eq!(aimed.peak_delay_steps, None, "peak in step {peak}");
        assert!(!aimed.on_time());
    }
    assert_eq!(with_peaks(&[DUE + 15]).peak_delay_steps, Some(15));
    assert_eq!(
        with_peaks(&[DUE + 1 - NOTICE]).peak_delay_steps,
        Some(1 - 20)
    );
}

// AC: MP-12.2
#[test]
fn the_fastest_peak_of_the_attempt_is_the_strike() {
    let episode = played(STEPS, &[DUE - 10], |n, step| {
        if n == DUE + 1 {
            step.parts[index("hand")].velocity = [4.0, 0.0, 0.0];
        }
    });
    assert_eq!(judged(&episode, &aim_at(HAND)).peak_delay_steps, Some(-10));
}

// AC: MP-12.2
#[test]
fn a_fall_before_the_end_of_the_due_step_is_a_miss_but_its_peak_is_known() {
    let target = aim_at(HAND);
    for fall in [DUE - 1, DUE] {
        let episode = played(STEPS, &[DUE - 5], fall_in_step("pelvis", fall));
        let aimed = judged(&episode, &target);
        assert!(!aimed.reached_due, "fall in step {fall}");
        assert_eq!(aimed.distance, None);
        assert!(!aimed.on_target());
        assert!(!aimed.on_time());
        assert_eq!(aimed.peak_delay_steps, Some(-5));
        // The peak is in the spread of P07 all the same.
        let measures = aim_measures(&[aimed], 60, &Conditions::default());
        let delay = value(&measures, "peak_delay").expect("a peak was found");
        assert!((delay + 5.0 * 1000.0 / 60.0).abs() < 1e-9, "{delay}");
    }
}

// AC: MP-12.2
#[test]
fn a_fall_in_the_step_after_the_due_step_can_be_on_target_and_on_time() {
    let episode = played(STEPS, &[DUE], fall_in_step("pelvis", DUE + 1));
    let aimed = judged(&episode, &aim_at(HAND));
    assert!(aimed.reached_due);
    assert!(aimed.on_target());
    assert!(aimed.on_time());
}

// AC: MP-12.2
#[test]
fn a_peak_in_the_fall_step_is_not_measured() {
    let episode = played(STEPS, &[DUE + 1], fall_in_step("pelvis", DUE + 1));
    let aimed = judged(&episode, &aim_at(HAND));
    assert_eq!(aimed.peak_delay_steps, None);
    assert!(!aimed.on_time());
}

// AC: MP-12.2
#[test]
fn no_strike_found_is_not_on_time_and_has_no_delay() {
    let aimed = with_peaks(&[]);
    assert_eq!(aimed.peak_delay_steps, None);
    assert!(aimed.reached_due);
    assert!(!aimed.on_time());
    assert!(aimed.on_target());
}

// AC: MP-12.2
#[test]
fn a_broken_episode_has_no_peak_and_is_never_on_time() {
    for at in [DUE - 3, DUE + 5] {
        let episode = played(STEPS, &[DUE], broken_in(at));
        let aimed = judged(&episode, &aim_at(HAND));
        assert_eq!(aimed.peak_delay_steps, None, "broken in step {at}");
        assert!(!aimed.on_time());
    }
}

// AC: MP-12.2
#[test]
fn a_broken_episode_has_a_distance_when_it_broke_after_the_due_step() {
    let after = judged(&played(STEPS, &[], broken_in(DUE + 1)), &aim_at(HAND));
    assert!(after.reached_due);
    assert_eq!(after.distance, Some(0.0));
    assert!(after.on_target());
    for at in [DUE - 1, DUE] {
        let before = judged(&played(STEPS, &[], broken_in(at)), &aim_at(HAND));
        assert!(!before.reached_due, "broken in step {at}");
        assert_eq!(before.distance, None);
        assert!(!before.on_target());
    }
}

// AC: MP-12.2
#[test]
fn a_broken_episode_is_judged_by_the_steps_before_a_fall_too() {
    let more = |n: u32, step: &mut Step| {
        fall_in_step("pelvis", DUE - 2)(n, step);
        broken_in(DUE + 5)(n, step);
    };
    let aimed = judged(&played(STEPS, &[], more), &aim_at(HAND));
    assert!(!aimed.reached_due);
}

// AC: MP-12.2
#[test]
fn a_broken_start_gives_no_number() {
    let mut header = crate::support::header();
    header.start[index("hand")].position = [f32::NAN; 3];
    let episode = crate::support::episode_with(
        header,
        STEPS,
        motion_formats::episode::EndReason::Finished,
        |_, _| {},
    );
    let aimed = judged(&episode, &aim_at(HAND));
    assert!(!aimed.reached_due);
    assert_eq!(aimed.closest, None);
}

// AC: MP-12.2
#[test]
fn the_closest_distance_is_read_over_the_attempt_before_a_fall() {
    // The hand is 0.1 m from the target in steps 25 to 27 and 0.5 m from it otherwise; it falls
    // in step 30, after which the hand would be on the target.
    let more = |n: u32, step: &mut Step| {
        hand_at(0.5, 0, STEPS)(n, step);
        hand_at(0.1, 25, 28)(n, step);
        hand_at(0.0, 31, STEPS)(n, step);
        fall_in_step("pelvis", 30)(n, step);
    };
    let aimed = judged(&played(STEPS, &[], more), &aim_at(HAND));
    let closest = aimed.closest.expect("steps of the attempt were measured");
    assert!((closest - 0.1).abs() < 1e-6, "{closest}");
    assert!(aimed.past_target());
    assert!(!aimed.on_target());
}

// AC: MP-12.2
#[test]
fn only_the_steps_from_the_notice_to_fifteen_after_the_due_step_count_for_the_closest() {
    // The hand is on the target in one step only, 0.5 m from it in all others.
    for (step, inside) in [
        (DUE - NOTICE, false),
        (DUE + 1 - NOTICE, true),
        (DUE + 15, true),
        (DUE + 16, false),
    ] {
        let more = move |n: u32, s: &mut Step| {
            hand_at(0.5, 0, STEPS)(n, s);
            hand_at(0.0, step, step + 1)(n, s);
        };
        let aimed = judged(&played(STEPS, &[], more), &aim_at(HAND));
        assert_eq!(aimed.past_target(), inside, "on the target in step {step}");
    }
}

// AC: MP-12.2
#[test]
fn a_peak_before_a_fall_in_the_due_step_is_found_but_not_on_time() {
    let aimed = judged(
        &played(STEPS, &[DUE - 1], fall_in_step("pelvis", DUE)),
        &aim_at(HAND),
    );
    assert_eq!(aimed.peak_delay_steps, Some(-1));
    assert!(!aimed.reached_due);
    assert!(!aimed.on_time());
    assert!(!aimed.on_target());
}

// AC: MP-12.2
#[test]
fn a_peak_in_the_last_step_of_an_episode_that_ends_before_the_due_step_is_not_on_time() {
    let aimed = judged(&played(DUE, &[DUE - 1], |_, _| {}), &aim_at(HAND));
    assert_eq!(aimed.peak_delay_steps, Some(-1));
    assert!(!aimed.reached_due);
    assert!(!aimed.on_time());
    assert!(!aimed.on_target());
}

// AC: MP-12.2
#[test]
fn a_judgement_that_did_not_reach_the_due_step_is_not_on_time_whatever_its_peak() {
    let aimed = Aimed {
        reached_due: false,
        ..hand_made(20, None, None, Some(0))
    };
    assert!(!aimed.on_time());
    assert!(hand_made(20, Some(0.0), Some(0.0), Some(0)).on_time());
}

// AC: MP-12.2
#[test]
fn an_episode_that_ends_before_the_due_step_has_no_distance() {
    let aimed = judged(&played(DUE, &[DUE - 5], |_, _| {}), &aim_at(HAND));
    assert!(!aimed.reached_due);
    assert_eq!(aimed.distance, None);
    assert!(aimed.closest.is_some());
    assert_eq!(aimed.peak_delay_steps, Some(-5));
    assert!(!aimed.on_target());
    assert!(!aimed.on_time());
    // One step more, and step `d` is there.
    assert!(judged(&played(DUE + 1, &[], |_, _| {}), &aim_at(HAND)).reached_due);
}

// AC: MP-12.2
#[test]
fn a_part_the_body_lacks_or_that_does_not_strike_is_an_error() {
    let episode = played(STEPS, &[], |_, _| {});
    for part in ["nose", "pelvis", "arm"] {
        let aim = Aim {
            part: part.to_owned(),
            ..aim_at(HAND)
        };
        let error = Aimed::of(&episode, &aim).expect_err("no such striker");
        assert!(
            matches!(&error, MetricsError::AttemptPart { part: p, .. } if p == part),
            "{error}"
        );
    }
}

// AC: MP-12.2
#[test]
fn a_broken_episode_of_an_unknown_part_is_an_error_too() {
    let episode = played(STEPS, &[], broken_in(3));
    let aim = Aim {
        part: "nose".to_owned(),
        ..aim_at(HAND)
    };
    assert!(Aimed::of(&episode, &aim).is_err());
}

fn hand_made(
    notice_steps: u32,
    distance: Option<f64>,
    closest: Option<f64>,
    delay: Option<i64>,
) -> Aimed {
    Aimed {
        notice_steps,
        distance,
        closest,
        peak_delay_steps: delay,
        reached_due: distance.is_some(),
    }
}

/// Four strikes that are known by hand.
fn four() -> Vec<Aimed> {
    vec![
        hand_made(20, Some(0.10), Some(0.05), Some(0)),
        hand_made(30, Some(0.30), Some(0.15), Some(2)),
        hand_made(10, Some(0.50), Some(0.40), Some(-1)),
        hand_made(40, None, None, None),
    ]
}

fn near(measures: &[motion_formats::results::Measure], name: &str, expected: f64) {
    let got = value(measures, name).unwrap_or_else(|| panic!("no value {name}"));
    assert!((got - expected).abs() < 1e-9, "{name}: {got} vs {expected}");
}

// AC: MP-12.2
#[test]
fn the_values_of_four_strikes_are_counts_out_of_all_and_means_over_those_found() {
    let measures = aim_measures(&four(), 60, &Conditions::default());
    let names: Vec<&str> = measures.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "strikes_due",
            "strikes_on_target",
            "strikes_on_time",
            "strikes_past_target",
            "target_distance",
            "peak_delay",
            "peak_delay_spread",
        ]
    );
    near(&measures, "strikes_due", 4.0);
    near(&measures, "strikes_on_target", 1.0);
    near(&measures, "strikes_on_time", 2.0);
    near(&measures, "strikes_past_target", 2.0);
    // The mean over the three that got there, in cm.
    near(&measures, "target_distance", 30.0);
    // Delays of 0, 2 and -1 steps of 1/60 s, in ms.
    let ms = 1000.0 / 60.0;
    near(&measures, "peak_delay", ms / 3.0);
    let deviation = (42.0_f64 / 9.0 / 2.0).sqrt();
    near(&measures, "peak_delay_spread", deviation * ms);
    let units: Vec<&str> = measures.iter().map(|m| m.unit.as_str()).collect();
    assert_eq!(
        units,
        ["count", "count", "count", "count", "cm", "ms", "ms"]
    );
    assert!(measures.iter().all(|m| m.conditions.is_none()));
}

// AC: MP-12.2
#[test]
fn the_delay_is_in_milliseconds_of_the_steps_per_second_given() {
    let one = [hand_made(20, Some(0.1), Some(0.1), Some(3))];
    let measures = aim_measures(&one, 120, &Conditions::default());
    near(&measures, "peak_delay", 25.0);
    // One delay has no deviation.
    assert_eq!(value(&measures, "peak_delay_spread"), None);
}

// AC: MP-12.2
#[test]
fn a_mean_of_none_is_left_out() {
    let none = [hand_made(20, None, None, None)];
    let measures = aim_measures(&none, 60, &Conditions::default());
    let names: Vec<&str> = measures.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "strikes_due",
            "strikes_on_target",
            "strikes_on_time",
            "strikes_past_target"
        ]
    );
    near(&measures, "strikes_due", 1.0);
    assert_eq!(aim_measures(&[], 60, &Conditions::default()).len(), 4);
}

// AC: MP-12.2
#[test]
fn the_counts_of_a_band_are_the_three_counts_with_the_conditions() {
    let conditions = numbers(&[("notice", 1.0)]);
    let band: Vec<Aimed> = four()
        .into_iter()
        .filter(|a| a.notice_steps <= 20)
        .collect();
    let measures = aim_counts(&band, &conditions);
    let names: Vec<&str> = measures.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        ["strikes_due", "strikes_on_target", "strikes_on_time"]
    );
    near(&measures, "strikes_due", 2.0);
    near(&measures, "strikes_on_target", 1.0);
    near(&measures, "strikes_on_time", 2.0);
    assert!(measures.iter().all(|m| m.unit == "count"));
    assert!(
        measures
            .iter()
            .all(|m| m.conditions.as_ref() == Some(&conditions))
    );
    // The same counts come in the full list.
    let full = aim_measures(&band, 60, &conditions);
    assert_eq!(&full[..3], &measures[..]);
}
