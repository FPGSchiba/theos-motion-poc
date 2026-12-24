//! The rules of §6.5 that depend on whether a report has attempts: order, gap and speed of a
//! search, and the link of a strike to its attempt. The examples and helpers are in `strike`.

use super::strike::{at, hit, none, with_attempts, without_attempts};

// AC: MP-01.5, MP-01.8
#[test]
fn strikes_must_follow_in_the_order_of_their_steps() {
    let swapped = without_attempts(|r| r.strikes[1].step = 20);
    assert_eq!(swapped, at("strikes[1].step"));
    let same_step = without_attempts(|r| {
        r.strikes = vec![hit("hand", 40), hit("foot", 40), hit("hand", 80)];
    });
    assert_eq!(same_step, none(), "equal steps of two parts are in order");
}

// AC: MP-01.5, MP-01.8
#[test]
fn two_strikes_of_a_part_are_min_gap_steps_apart() {
    let second = |step| without_attempts(|r| r.strikes[1].step = step);
    assert_eq!(second(34 + 9), at("strikes[1].step"));
    assert_eq!(second(34 + 10), none(), "exactly min_gap");
    let other_part = without_attempts(|r| {
        r.strikes[1].step = 36;
        r.strikes[1].part = "foot".to_owned();
    });
    assert_eq!(other_part, none());
    let between = without_attempts(|r| {
        r.strikes = vec![hit("hand", 34), hit("foot", 36), hit("hand", 40)];
    });
    assert_eq!(
        between,
        at("strikes[2].step"),
        "the strike of the same part, not the one before"
    );
    let huge = without_attempts(|r| {
        r.detection.min_gap = u32::MAX;
        r.strikes[1].step = u32::MAX;
    });
    assert_eq!(huge, at("strikes[1].step"));
}

// AC: MP-01.5, MP-01.8
#[test]
fn a_search_finds_only_strikes_of_at_least_min_speed() {
    let at_speed = |min_speed| {
        without_attempts(|r| {
            r.detection.min_speed = min_speed;
            r.strikes[0].relative_velocity = [0.0, 0.0, 3.0];
        })
    };
    assert_eq!(at_speed(3.0), none());
    assert_eq!(at_speed(3.00005), none(), "within 1e-4 m/s");
    assert_eq!(at_speed(3.001), at("strikes[0].relative_velocity"));
}

// AC: MP-01.5, MP-01.8
#[test]
fn a_search_has_no_attempt_indices() {
    let got = without_attempts(|r| r.strikes[1].attempt = Some(0));
    assert_eq!(got, at("strikes[1].attempt"));
}

// AC: MP-01.5, MP-01.8
#[test]
fn a_part_name_is_not_empty() {
    assert_eq!(
        without_attempts(|r| r.strikes[0].part.clear()),
        at("strikes[0].part")
    );
    let got = with_attempts(|r| {
        r.attempts.as_mut().expect("attempts")[0].part.clear();
        r.strikes[0].part.clear();
    });
    assert_eq!(got, ["attempts[0].part", "strikes[0].part"]);
}

// AC: MP-01.5, MP-01.8
#[test]
fn with_attempts_a_strike_needs_an_index_in_range() {
    assert_eq!(
        with_attempts(|r| r.strikes[0].attempt = None),
        at("strikes[0].attempt")
    );
    assert_eq!(
        with_attempts(|r| r.strikes[0].attempt = Some(3)),
        at("strikes[0].attempt")
    );
    assert_eq!(
        with_attempts(|r| r.strikes[0].attempt = Some(u32::MAX)),
        at("strikes[0].attempt")
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn an_empty_list_of_attempts_is_still_with_attempts() {
    let got = without_attempts(|r| r.attempts = Some(Vec::new()));
    assert_eq!(got, ["strikes[0].attempt", "strikes[1].attempt"]);
    assert_eq!(
        without_attempts(|r| {
            r.attempts = Some(Vec::new());
            r.strikes.clear();
        }),
        none()
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn with_attempts_a_strike_is_inside_the_steps_of_its_attempt() {
    let at_step = |step| with_attempts(|r| r.strikes[0].step = step);
    assert_eq!(at_step(19), at("strikes[0].step"));
    assert_eq!(at_step(51), at("strikes[0].step"));
    assert_eq!(at_step(20), none());
    assert_eq!(at_step(50), none());
}

// AC: MP-01.5, MP-01.8
#[test]
fn with_attempts_a_strike_is_of_the_part_of_its_attempt() {
    assert_eq!(
        with_attempts(|r| r.strikes[0].part = "foot".to_owned()),
        at("strikes[0].part")
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn an_attempt_has_at_most_one_strike() {
    let got = with_attempts(|r| {
        r.strikes[1].attempt = Some(0);
        r.strikes[1].step = 40;
    });
    assert_eq!(
        got,
        at("strikes[1].attempt"),
        "the later strike is reported"
    );
}

// AC: MP-01.5, MP-01.8
#[test]
fn an_attempt_does_not_end_before_it_starts() {
    let got = with_attempts(|r| r.attempts.as_mut().expect("attempts")[0].last_step = 19);
    assert_eq!(got, at("attempts[0].last_step"));
    let one_step = with_attempts(|r| {
        let attempt = &mut r.attempts.as_mut().expect("attempts")[0];
        attempt.last_step = 20;
        r.strikes[0].step = 20;
    });
    assert_eq!(one_step, none());
}

// AC: MP-01.5, MP-01.8
#[test]
fn with_attempts_there_is_no_speed_limit_order_or_gap() {
    assert_eq!(
        with_attempts(|r| r.detection.min_speed = 100.0),
        none(),
        "any speed"
    );
    assert_eq!(
        with_attempts(|r| r.detection.min_gap = u32::MAX),
        none(),
        "any gap"
    );
    let reversed = with_attempts(|r| r.strikes.reverse());
    assert_eq!(reversed, none(), "any order");
    let missed = with_attempts(|r| r.strikes.clear());
    assert_eq!(missed, none(), "attempts without a strike");
    let last = with_attempts(|r| {
        r.attempts.as_mut().expect("attempts")[2].last_step = u32::MAX;
        r.strikes[1].step = u32::MAX;
    });
    assert_eq!(last, none(), "the largest step");
}
