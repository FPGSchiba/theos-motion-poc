//! Tests of the totals of a point: counts, falls per minute, conditions (task 2). Every episode
//! is synthetic.

use std::collections::BTreeMap;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::episode::EndReason;
use motion_formats::results::Measure;
use motion_metrics::{Episode, Input, MetricsError, StrikeMode, Totals};

use crate::support::{episode, episode_with, fall_in_step, ground_contact, header};

fn totals(episode: &Episode) -> Totals {
    Totals::of(&Input {
        episode,
        strikes: StrikeMode::Skip,
    })
    .expect("the episode can be measured")
}

fn value(measures: &[Measure], name: &str) -> Option<f64> {
    measures.iter().find(|m| m.name == name).map(|m| m.value)
}

fn measures(totals: &Totals) -> Vec<Measure> {
    totals
        .measures(&Conditions::default())
        .expect("no condition is reserved")
}

// AC: MP-07.1, MP-07.3
#[test]
fn falls_per_minute_adds_up_over_episodes_in_any_order() {
    let long = episode_with(
        header(),
        3600,
        EndReason::Fell,
        fall_in_step("pelvis", 1800),
    );
    let calm = episode(1800, |_, _| {});
    let forward = totals(&long) + totals(&calm);
    let backward = totals(&calm) + totals(&long);
    for sum in [forward, backward] {
        let measures = measures(&sum);
        assert_eq!(value(&measures, "falls"), Some(1.0));
        assert_eq!(value(&measures, "episodes"), Some(2.0));
        assert_eq!(value(&measures, "broken_episodes"), Some(0.0));
        assert!((value(&measures, "measured_time").expect("written") - 60.0).abs() < 1e-9);
        assert!((value(&measures, "falls_per_minute").expect("written") - 1.0).abs() < 1e-9);
    }
}

// AC: MP-07.1, MP-07.3
#[test]
fn units_of_the_counts() {
    let measures = measures(&totals(&episode(60, |_, _| {})));
    let unit = |name: &str| {
        measures
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.unit.clone())
    };
    assert_eq!(unit("episodes").as_deref(), Some("count"));
    assert_eq!(unit("broken_episodes").as_deref(), Some("count"));
    assert_eq!(unit("falls").as_deref(), Some("count"));
    assert_eq!(unit("measured_time").as_deref(), Some("s"));
    assert_eq!(unit("falls_per_minute").as_deref(), Some("1/min"));
}

// AC: MP-07.1, MP-07.3
#[test]
fn no_measured_time_leaves_the_ratio_out_but_writes_the_counts() {
    let empty = episode(0, |_, _| {});
    let at_once = episode(10, fall_in_step("pelvis", 0));
    for episode in [&empty, &at_once] {
        let measures = measures(&totals(episode));
        assert_eq!(value(&measures, "episodes"), Some(1.0));
        assert_eq!(value(&measures, "measured_time"), Some(0.0));
        assert_eq!(value(&measures, "falls_per_minute"), None);
    }
    let measures = measures(&totals(&at_once));
    assert_eq!(value(&measures, "falls"), Some(1.0));
}

// AC: MP-07.1, MP-07.3
#[test]
fn a_broken_episode_is_counted_but_adds_no_fall_and_no_time() {
    let broken = episode(10, |n, step| {
        if n == 1 {
            step.contacts.push(ground_contact("pelvis", [0.0; 3]));
        }
        if n == 5 {
            step.parts[0].position[0] = f32::NAN;
        }
    });
    let good = episode(60, |_, _| {});
    let measures = measures(&(totals(&broken) + totals(&good)));
    assert_eq!(value(&measures, "episodes"), Some(2.0));
    assert_eq!(value(&measures, "broken_episodes"), Some(1.0));
    assert_eq!(value(&measures, "falls"), Some(0.0));
    assert!((value(&measures, "measured_time").expect("written") - 1.0).abs() < 1e-9);
    assert!(
        value(&measures, "falls_per_minute").expect("written").abs() < 1e-12,
        "no fall in a minute"
    );
}

// AC: MP-07.1, MP-07.3
#[test]
fn only_broken_episodes_give_counts_only() {
    let broken = episode(10, |n, step| {
        if n == 2 {
            step.helper.torque[1] = f32::INFINITY;
        }
    });
    let measures = measures(&(totals(&broken) + totals(&broken)));
    assert_eq!(value(&measures, "episodes"), Some(2.0));
    assert_eq!(value(&measures, "broken_episodes"), Some(2.0));
    assert_eq!(value(&measures, "falls"), Some(0.0));
    assert_eq!(value(&measures, "measured_time"), Some(0.0));
    assert_eq!(value(&measures, "falls_per_minute"), None);
}

fn conditions(pairs: &[(&str, &str)]) -> Conditions {
    Conditions::new(
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), ConditionValue::Text((*v).to_owned())))
            .collect::<BTreeMap<_, _>>(),
    )
}

// AC: MP-07.1
#[test]
fn every_measure_carries_the_given_conditions() {
    let given = conditions(&[("scene", "flat"), ("helper", "0.5")]);
    let measures = totals(&episode(60, |_, _| {}))
        .measures(&given)
        .expect("no condition is reserved");
    assert_eq!(
        measures.len(),
        7,
        "four counts, the ratio, the helper share and the footsteps"
    );
    for measure in &measures {
        assert_eq!(
            measure.conditions.as_ref(),
            Some(&given),
            "{}",
            measure.name
        );
    }
}

// AC: MP-07.1
#[test]
fn without_conditions_a_measure_has_none() {
    let measures = measures(&totals(&episode(60, |_, _| {})));
    assert!(measures.iter().all(|m| m.conditions.is_none()));
}

// AC: MP-07.1
#[test]
fn the_condition_part_is_reserved() {
    let error = totals(&episode(60, |_, _| {}))
        .measures(&conditions(&[("part", "hand")]))
        .expect_err("part is reserved");
    assert!(matches!(
        error,
        MetricsError::ReservedCondition { name } if name == "part"
    ));
}
