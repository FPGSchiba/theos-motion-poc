//! Tests of the helper share (task 3). Every episode is synthetic: the walker weighs 500 N, and
//! the helper pushes with the force each test gives.

use motion_formats::episode::{EndReason, Step};
use motion_metrics::{MetricsError, Totals};

use crate::support::{episode, episode_with, ground_contact, header, input, measures, value};

/// A change that gives the helper `force` in every step.
fn pushing(force: [f32; 3]) -> impl Fn(u32, &mut Step) {
    move |_, step| step.helper.force = force
}

fn share(episode: &motion_metrics::Episode) -> Option<f64> {
    value(&measures(episode), "helper_share")
}

// AC: MP-07.1, MP-07.3
#[test]
fn an_upward_force_of_half_the_weight_is_50_percent() {
    let share = share(&episode(20, pushing([0.0, 250.0, 0.0]))).expect("written");
    assert!((share - 50.0).abs() < 1e-6, "{share}");
}

// AC: MP-07.1, MP-07.3
#[test]
fn the_weight_is_that_of_the_whole_gravity_vector() {
    // |(6, -8, 0)| is 10 as well: the walker still weighs 500 N, so 250 N up is 50 %.
    let mut header = header();
    header.physics.gravity = [6.0, -8.0, 0.0];
    let episode = episode_with(header, 20, EndReason::Finished, pushing([0.0, 250.0, 0.0]));
    let share = share(&episode).expect("written");
    assert!((share - 50.0).abs() < 1e-6, "{share}");
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_downward_force_counts_as_0_in_the_mean() {
    let episode = episode(20, |n, step| {
        step.helper.force = [0.0, if n < 10 { 250.0 } else { -400.0 }, 0.0];
    });
    let share = share(&episode).expect("written");
    assert!((share - 25.0).abs() < 1e-6, "{share}");
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_sideways_force_counts_nothing() {
    let share = share(&episode(20, pushing([500.0, 0.0, 500.0]))).expect("written");
    assert!(share.abs() < 1e-9, "{share}");
}

// AC: MP-07.1, MP-07.3
#[test]
fn steps_after_the_fall_count_nothing() {
    let episode = episode_with(header(), 10, EndReason::Fell, |n, step| {
        step.helper.force = [0.0, if n < 5 { 250.0 } else { 1000.0 }, 0.0];
        if n == 5 {
            step.contacts.push(ground_contact("pelvis", [0.0; 3]));
        }
    });
    let share = share(&episode).expect("written");
    assert!((share - 50.0).abs() < 1e-6, "{share}");
}

// AC: MP-07.1, MP-07.3
#[test]
fn the_share_of_a_point_is_a_mean_over_steps_and_not_over_episodes() {
    let strong = episode(100, pushing([0.0, 250.0, 0.0]));
    let weak = episode(300, pushing([0.0, 50.0, 0.0]));
    let sum = Totals::of(&input(&strong)).expect("measured")
        + Totals::of(&input(&weak)).expect("measured");
    let measures = sum
        .measures(&motion_formats::conditions::Conditions::default())
        .expect("no condition is reserved");
    let share = value(&measures, "helper_share").expect("written");
    assert!((share - 20.0).abs() < 1e-6, "{share}");
    let unit = measures
        .iter()
        .find(|m| m.name == "helper_share")
        .map(|m| m.unit.as_str());
    assert_eq!(unit, Some("%"));
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_world_without_gravity_has_no_weight() {
    let mut header = header();
    header.physics.gravity = [0.0; 3];
    let episode = episode_with(header, 5, EndReason::Finished, |_, _| {});
    let result = Totals::of(&input(&episode));
    assert!(matches!(result, Err(MetricsError::NoWeight)), "{result:?}");
}

// AC: MP-07.1, MP-07.3
#[test]
fn without_a_measured_step_the_share_is_left_out() {
    let episode = episode_with(header(), 5, EndReason::Fell, |n, step| {
        step.helper.force = [0.0, 250.0, 0.0];
        if n == 0 {
            step.contacts.push(ground_contact("head", [0.0; 3]));
        }
    });
    assert_eq!(share(&episode), None);
}
