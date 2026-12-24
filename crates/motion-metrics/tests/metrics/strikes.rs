//! Tests of the strike detector (task 5). Every episode is synthetic: the walker stands at rest
//! and only the velocities are set, so a hand that moves along +X extends. The shoulder of the
//! arm is at (0.25, 1.5, 0), the hand at (1, 1.5, 0).

use motion_formats::FormatError;
use motion_formats::body::Role;
use motion_formats::episode::{EndReason, Header, Step};
use motion_formats::strike::{Attempt, Detection, Strike, Strikes};
use motion_metrics::{BrokenAt, DETECTION, Episode, MetricsError, check_strikers, report};

use crate::support::{episode, episode_with, ground_contact, header, index, two_handed};

const FILE: &str = "punch.episode";

/// A change that moves the hand along +X with the given speeds in the given steps.
fn hand(speeds: &[(u32, f32)]) -> impl Fn(u32, &mut Step) {
    part("hand", speeds)
}

/// [`hand`] for another part of the walker.
fn part(name: &str, speeds: &[(u32, f32)]) -> impl Fn(u32, &mut Step) {
    let (place, speeds) = (index(name), speeds.to_vec());
    move |n, step| {
        if let Some((_, speed)) = speeds.iter().find(|(at, _)| *at == n) {
            step.parts[place].velocity = [*speed, 0.0, 0.0];
        }
    }
}

/// The strikes a search with [`DETECTION`] finds.
fn search(episode: &Episode) -> Vec<Strike> {
    search_with(episode, DETECTION)
}

fn search_with(episode: &Episode, detection: Detection) -> Vec<Strike> {
    let strikes = report(episode, FILE, &detection, None).expect("a valid report");
    assert_eq!(strikes.attempts, None);
    strikes.strikes
}

/// The steps a search finds in 60 steps in which the hand has `speeds`.
fn found(speeds: &[(u32, f32)]) -> Vec<u32> {
    steps_of(&search(&episode(60, hand(speeds))))
}

fn steps_of(strikes: &[Strike]) -> Vec<u32> {
    strikes.iter().map(|strike| strike.step).collect()
}

fn close(numbers: [f32; 3], expected: [f32; 3]) {
    let near = numbers
        .iter()
        .zip(&expected)
        .all(|(a, b)| (a - b).abs() < 1e-5);
    assert!(near, "{numbers:?} vs {expected:?}");
}

/// The only strike of `strikes`.
fn only(strikes: &[Strike]) -> &Strike {
    assert_eq!(strikes.len(), 1, "{strikes:?}");
    &strikes[0]
}

// AC: MP-07.2, MP-07.3
#[test]
fn a_single_peak_is_a_strike() {
    let episode = episode(60, hand(&[(19, 4.0), (20, 5.0), (21, 4.0)]));
    let strikes = search(&episode);
    let strike = only(&strikes);
    assert_eq!((strike.part.as_str(), strike.step), ("hand", 20));
    assert_eq!(strike.attempt, None);
    close(strike.velocity, [5.0, 0.0, 0.0]);
    close(strike.relative_velocity, [5.0, 0.0, 0.0]);
    close(strike.direction, [1.0, 0.0, 0.0]);
}

// AC: MP-07.2
#[test]
fn the_report_names_its_episode_and_settings() {
    let strikes = report(&episode(60, hand(&[])), FILE, &DETECTION, None).expect("valid");
    assert_eq!(strikes.episode, FILE);
    assert_eq!(
        strikes.detection,
        Detection {
            min_speed: 3.0,
            min_gap: 15,
            window: 6
        }
    );
    assert_eq!(strikes.strikes, []);
}

// AC: MP-07.2, MP-07.3
#[test]
fn a_moving_pelvis_changes_only_the_velocity_in_the_world() {
    let strikes = search(&episode(60, |n, step| {
        step.parts[index("pelvis")].velocity = [2.0, 0.0, 0.0];
        // 2 m/s with the body, and 5 m/s more in step 20.
        step.parts[index("hand")].velocity = [if n == 20 { 7.0 } else { 2.0 }, 0.0, 0.0];
    }));
    let strike = only(&strikes);
    assert_eq!(strike.step, 20);
    close(strike.velocity, [7.0, 0.0, 0.0]);
    close(strike.relative_velocity, [5.0, 0.0, 0.0]);
}

// AC: MP-07.2
#[test]
fn the_way_back_is_ignored_although_it_is_faster() {
    assert_eq!(found(&[(20, 5.0), (21, -6.0)]), [20]);
}

// AC: MP-07.2
#[test]
fn a_search_needs_min_speed() {
    assert_eq!(found(&[(20, 2.9)]), [0_u32; 0]);
    assert_eq!(found(&[(20, 3.0)]), [20]);
}

// AC: MP-07.2
#[test]
fn the_earlier_of_two_equal_peaks_wins_within_min_gap() {
    assert_eq!(found(&[(20, 5.0), (35, 5.0)]), [20]);
    assert_eq!(found(&[(20, 5.0), (36, 5.0)]), [20, 36]);
}

// AC: MP-07.2
#[test]
fn the_faster_of_two_peaks_wins_within_min_gap() {
    assert_eq!(found(&[(20, 5.0), (35, 6.0)]), [35]);
    assert_eq!(found(&[(20, 6.0), (35, 5.0)]), [20]);
    assert_eq!(found(&[(20, 5.0), (36, 6.0)]), [20, 36]);
}

// AC: MP-07.2
#[test]
fn a_plateau_is_a_strike_in_its_first_step() {
    let short: Vec<(u32, f32)> = (20..25).map(|n| (n, 5.0)).collect();
    assert_eq!(found(&short), [20]);
    // Longer than min_gap: each later step has an equal one just before it.
    let long: Vec<(u32, f32)> = (20..55).map(|n| (n, 5.0)).collect();
    assert_eq!(found(&long), [20]);
}

// AC: MP-07.2
#[test]
fn a_step_that_is_beaten_still_beats_the_steps_after_it() {
    // 32 is beaten by 20, and 44 by 32, although 44 is 24 steps from 20.
    assert_eq!(found(&[(20, 7.0), (32, 6.0), (44, 5.0)]), [20]);
}

// AC: MP-07.2
#[test]
fn the_first_window_steps_neither_count_nor_hide_a_strike() {
    assert_eq!(found(&[(5, 9.0)]), [0_u32; 0]);
    assert_eq!(found(&[(5, 9.0), (7, 5.0)]), [7]);
    assert_eq!(found(&[(6, 5.0)]), [6]);
}

// AC: MP-07.2, MP-07.3
#[test]
fn the_momentum_change_covers_the_whole_limb() {
    let strikes = search(&episode(60, |n, step| {
        let (arm, hand) = match n {
            14 => ([-1.0, 0.5, 0.0], [1.0, 0.0, 0.0]),
            20 => ([2.0, 0.0, 1.0], [5.0, 0.0, 0.0]),
            _ => return,
        };
        step.parts[index("arm")].velocity = arm;
        step.parts[index("hand")].velocity = hand;
        // The chest is not part of the limb.
        step.parts[index("chest")].velocity = [3.0, 3.0, 3.0];
    }));
    // Step 20: 3·(2, 0, 1) + 2·(5, 0, 0) = (16, 0, 3). Step 14: 3·(-1, 0.5, 0) + 2·(1, 0, 0)
    // = (-1, 1.5, 0).
    close(only(&strikes).momentum_change, [17.0, -1.5, 3.0]);
}

// AC: MP-07.2, MP-07.3
#[test]
fn the_shoulder_is_carried_by_a_raised_and_turned_arm() {
    let half = std::f32::consts::FRAC_PI_4;
    let strikes = search(&episode(60, |n, step| {
        // The shoulder is 0.25 m to the left of the arm; a quarter turn about Z puts it 0.25 m
        // below: at (0.5, 1.75, 0). The hand is (0.3, 0.4, 0) from there.
        let arm = &mut step.parts[index("arm")];
        arm.position = [0.5, 2.0, 0.0];
        arm.rotation = [0.0, 0.0, half.sin(), half.cos()];
        let hand = &mut step.parts[index("hand")];
        hand.position = [0.8, 2.15, 0.0];
        if n == 20 {
            hand.velocity = [0.0, 5.0, 0.0];
        }
    }));
    close(only(&strikes).direction, [0.6, 0.8, 0.0]);
}

// AC: MP-07.2
#[test]
fn a_tip_at_its_shoulder_does_not_extend() {
    let strikes = search(&episode(60, |n, step| {
        hand(&[(20, 9.0), (22, 5.0)])(n, step);
        if n == 20 {
            step.parts[index("hand")].position = [0.25, 1.5, 0.0];
        }
    }));
    assert_eq!(steps_of(&strikes), [22]);
}

// AC: MP-07.2, MP-07.3
#[test]
fn the_helper_share_is_that_of_the_step() {
    let with_force = |force: f32| {
        let strikes = search(&episode(60, |n, step| {
            hand(&[(20, 5.0)])(n, step);
            step.helper.force = [70.0, if n == 20 { force } else { 100.0 }, 0.0];
        }));
        only(&strikes).helper_share
    };
    // The walker weighs 500 N.
    assert!((with_force(250.0) - 0.5).abs() < 1e-6);
    assert!(with_force(-400.0).abs() < 1e-9);
}

// AC: MP-07.2
#[test]
fn only_the_steps_before_the_fall_are_searched() {
    let falling_in = |at: u32| {
        let strikes = search(&episode_with(header(), 60, EndReason::Fell, |n, step| {
            hand(&[(10, 5.0), (12, 7.0), (13, 9.0)])(n, step);
            if n == at {
                step.contacts.push(ground_contact("pelvis", [0.0; 3]));
            }
        }));
        steps_of(&strikes)
    };
    assert_eq!(falling_in(9), [0_u32; 0]);
    assert_eq!(falling_in(12), [10]);
    assert_eq!(falling_in(13), [12]);
}

// AC: MP-07.2
#[test]
fn settings_up_to_the_largest_number_work() {
    let episode = episode(60, hand(&[(10, 5.0), (30, 6.0), (59, 6.0)]));
    let far = Detection {
        min_gap: u32::MAX,
        ..DETECTION
    };
    assert_eq!(steps_of(&search_with(&episode, far)), [30]);
    let late = Detection {
        window: u32::MAX,
        ..DETECTION
    };
    assert_eq!(steps_of(&search_with(&episode, late)), [0_u32; 0]);
    let next = Detection {
        min_gap: 0,
        ..DETECTION
    };
    assert_eq!(steps_of(&search_with(&episode, next)), [10, 30, 59]);
}

// AC: MP-07.2
#[test]
fn settings_the_format_refuses_are_an_error() {
    let episode = episode(60, hand(&[(20, 5.0)]));
    let none = Detection {
        window: 0,
        ..DETECTION
    };
    let result = report(&episode, FILE, &none, None);
    assert!(
        matches!(result, Err(MetricsError::Format(FormatError::Invalid(_)))),
        "{result:?}"
    );
}

fn attempt(part: &str, first_step: u32, last_step: u32) -> Attempt {
    Attempt {
        part: part.to_owned(),
        first_step,
        last_step,
    }
}

fn judged(episode: &Episode, attempts: &[Attempt]) -> Strikes {
    let strikes = report(episode, FILE, &DETECTION, Some(attempts)).expect("a valid report");
    assert_eq!(strikes.attempts.as_deref(), Some(attempts));
    strikes
}

/// The attempts of the hand over `ranges` that have a strike, and its step, in 60 steps in which
/// the hand has `speeds`.
fn hits(speeds: &[(u32, f32)], ranges: &[(u32, u32)]) -> Vec<(Option<u32>, u32)> {
    let attempts: Vec<Attempt> = ranges
        .iter()
        .map(|&(first, last)| attempt("hand", first, last))
        .collect();
    judged(&episode(60, hand(speeds)), &attempts)
        .strikes
        .iter()
        .map(|strike| (strike.attempt, strike.step))
        .collect()
}

const MISSED: [(Option<u32>, u32); 0] = [];

// AC: MP-07.2
#[test]
fn an_attempt_has_the_fastest_step_of_its_range_whatever_its_speed() {
    let speeds = [(9, 8.0), (10, 1.0), (12, 2.0), (14, 1.5), (21, 9.0)];
    assert_eq!(hits(&speeds, &[(10, 20)]), [(Some(0), 12)]);
    // Both ends belong to the range.
    assert_eq!(hits(&speeds, &[(9, 20)]), [(Some(0), 9)]);
    assert_eq!(hits(&speeds, &[(10, 21)]), [(Some(0), 21)]);
}

// AC: MP-07.2
#[test]
fn the_earliest_step_wins_a_tie_in_an_attempt() {
    assert_eq!(hits(&[(12, 2.0), (40, 2.0)], &[(10, 50)]), [(Some(0), 12)]);
}

// AC: MP-07.2
#[test]
fn an_attempt_without_an_extending_step_is_a_miss() {
    assert_eq!(hits(&[(12, -5.0)], &[(10, 20)]), MISSED);
    // The strike of the second attempt keeps the index of the second attempt.
    assert_eq!(hits(&[(30, 5.0)], &[(10, 20), (25, 35)]), [(Some(1), 30)]);
    // The first window steps do not count here either.
    assert_eq!(hits(&[(5, 5.0)], &[(0, 20)]), MISSED);
}

// AC: MP-07.2
#[test]
fn an_attempt_is_judged_by_the_measured_steps_only() {
    let fallen = episode_with(header(), 60, EndReason::Fell, |n, step| {
        hand(&[(12, 4.0), (25, 9.0)])(n, step);
        if n == 20 {
            step.contacts.push(ground_contact("chest", [0.0; 3]));
        }
    });
    let attempts = [attempt("hand", 22, 30), attempt("hand", 10, 30)];
    let strikes = judged(&fallen, &attempts).strikes;
    let strike = only(&strikes);
    assert_eq!((strike.attempt, strike.step), (Some(1), 12));
}

// AC: MP-07.2
#[test]
fn an_attempt_may_end_past_the_episode() {
    let speeds = [(59, 4.0)];
    assert_eq!(hits(&speeds, &[(50, 90)]), [(Some(0), 59)]);
    assert_eq!(hits(&speeds, &[(50, u32::MAX)]), [(Some(0), 59)]);
    assert_eq!(hits(&speeds, &[(60, 90)]), MISSED);
    assert_eq!(hits(&speeds, &[(u32::MAX, u32::MAX)]), MISSED);
}

// AC: MP-07.2
#[test]
fn two_attempts_can_have_the_same_peak() {
    assert_eq!(
        hits(&[(12, 5.0)], &[(10, 20), (12, 12)]),
        [(Some(0), 12), (Some(1), 12)]
    );
}

// AC: MP-07.2
#[test]
fn the_strikes_are_in_the_order_of_the_attempts() {
    assert_eq!(
        hits(&[(12, 5.0), (40, 5.0)], &[(35, 45), (10, 20)]),
        [(Some(0), 40), (Some(1), 12)]
    );
}

// AC: MP-07.2
#[test]
fn an_empty_list_of_attempts_has_no_strikes() {
    assert_eq!(hits(&[(12, 5.0)], &[]), MISSED);
}

// AC: MP-07.2
#[test]
fn attempts_that_do_not_fit_the_body_are_refused_by_index() {
    let episode = episode(60, hand(&[(12, 5.0)]));
    let good = attempt("hand", 10, 20);
    for name in ["tail", "arm"] {
        let attempts = [good.clone(), attempt(name, 10, 20)];
        let result = report(&episode, FILE, &DETECTION, Some(&attempts));
        assert!(
            matches!(&result, Err(MetricsError::AttemptPart { attempt: 1, part }) if part == name),
            "{result:?}"
        );
    }
    let attempts = [good.clone(), good, attempt("hand", 20, 19)];
    let result = report(&episode, FILE, &DETECTION, Some(&attempts));
    assert!(
        matches!(result, Err(MetricsError::AttemptSteps { attempt: 2 })),
        "{result:?}"
    );
}

/// The walker with `roles` for the part `name`.
fn with_roles(name: &str, roles: &[Role]) -> Header {
    let mut header = header();
    header.body.parts[index(name)].roles = Some(roles.to_vec());
    header
}

// AC: MP-07.2, MP-07.3
#[test]
fn strikes_of_one_step_are_in_the_order_of_the_body() {
    let header = two_handed();
    let back = header.body.part_index("back_hand").expect("a part");
    let episode = episode_with(header, 60, EndReason::Finished, |n, step| {
        hand(&[(20, 5.0), (40, 5.0)])(n, step);
        if n == 10 || n == 40 {
            step.parts[back].velocity = [-6.0, 0.0, 0.0];
        }
    });
    let strikes = search(&episode);
    let order: Vec<(&str, u32)> = strikes.iter().map(|s| (s.part.as_str(), s.step)).collect();
    assert_eq!(
        order,
        [
            ("back_hand", 10),
            ("hand", 20),
            ("hand", 40),
            ("back_hand", 40)
        ]
    );
    // The other side extends along -X, and its limb is one part of 4 kg.
    close(strikes[0].direction, [-1.0, 0.0, 0.0]);
    close(strikes[0].momentum_change, [-24.0, 0.0, 0.0]);
}

// AC: MP-07.2, MP-07.3
#[test]
fn the_limb_of_a_kicking_foot_ends_at_the_pelvis() {
    let header = with_roles("left_foot", &[Role::Foot, Role::Striker]);
    let strikes = search(&episode_with(header, 60, EndReason::Finished, |n, step| {
        if n == 20 {
            step.parts[index("left_foot")].velocity = [0.0, -5.0, 0.0];
        }
    }));
    let strike = only(&strikes);
    assert_eq!((strike.part.as_str(), strike.step), ("left_foot", 20));
    // From the hip at (0.25, 1, 0) straight down, with 5 kg.
    close(strike.direction, [0.0, -1.0, 0.0]);
    close(strike.momentum_change, [0.0, -25.0, 0.0]);
}

// AC: MP-07.2
#[test]
fn a_striker_without_a_limb_is_refused_by_name() {
    for (name, role) in [("chest", Role::Chest), ("pelvis", Role::Pelvis)] {
        let header = with_roles(name, &[role, Role::Striker]);
        let refused = |result: Result<(), MetricsError>| {
            assert!(
                matches!(&result, Err(MetricsError::StrikerWithoutLimb { part }) if part == name),
                "{result:?}"
            );
        };
        refused(check_strikers(&header.body));
        let episode = episode_with(header, 60, EndReason::Finished, hand(&[(20, 5.0)]));
        refused(report(&episode, FILE, &DETECTION, None).map(|_| ()));
        let attempts = [attempt("hand", 10, 30)];
        refused(report(&episode, FILE, &DETECTION, Some(&attempts)).map(|_| ()));
    }
    assert!(check_strikers(&header().body).is_ok());
}

// AC: MP-07.2
#[test]
fn a_body_without_a_striker_has_an_empty_report() {
    let header = with_roles("hand", &[]);
    assert!(check_strikers(&header.body).is_ok());
    let episode = episode_with(header, 60, EndReason::Finished, hand(&[(20, 5.0)]));
    assert_eq!(search(&episode), []);
}

// AC: MP-07.2
#[test]
fn an_episode_without_enough_steps_has_no_strikes() {
    for count in [0, 1, 6] {
        let episode = episode(count, hand(&[(0, 5.0), (5, 5.0)]));
        assert_eq!(search(&episode), [], "{count} steps");
        let attempts = [attempt("hand", 0, 5)];
        assert_eq!(judged(&episode, &attempts).strikes, [], "{count} steps");
    }
}

// AC: MP-07.2
#[test]
fn a_broken_episode_is_an_error_that_names_the_step() {
    let broken = episode(60, |n, step| {
        hand(&[(20, 5.0)])(n, step);
        if n == 50 {
            step.parts[index("head")].velocity[1] = f32::NAN;
        }
    });
    let result = report(&broken, FILE, &DETECTION, None);
    assert!(
        matches!(
            result,
            Err(MetricsError::Broken {
                at: BrokenAt::Step(50)
            })
        ),
        "{result:?}"
    );
}
