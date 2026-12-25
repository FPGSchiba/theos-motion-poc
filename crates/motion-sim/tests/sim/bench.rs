//! The bench: the plan, the times of a step and the measures that come out.

use motion_formats::conditions::ConditionValue;
use motion_sim::SimError;
use motion_sim::bench::{BUILD_PROFILE, Plan, StepTime, measures, run};

use crate::support::human;

fn reason(dolls: &[u32], steps: u32) -> &'static str {
    match Plan::new(dolls, steps) {
        Err(SimError::BenchPlan { reason }) => reason,
        other => panic!("expected a refused plan, got {other:?}"),
    }
}

#[test]
fn a_plan_refuses_nonsense() {
    let reasons = [
        reason(&[], 5),
        reason(&[1, 0], 5),
        reason(&[1, 9, 1], 5),
        reason(&[1], 0),
    ];
    for (k, a) in reasons.iter().enumerate() {
        assert_ne!(*a, "");
        assert!(reasons[k + 1..].iter().all(|b| a != b), "{reasons:?}");
    }
    assert!(Plan::new(&[30, 1, 9], 1).is_ok());
}

// AC: MP-02.6
#[test]
fn the_bench_times_every_number_of_dolls() {
    let plan = Plan::new(&[1, 9, 30], 5).expect("a plan");
    let times = run(&human(), &plan).expect("a bench");
    let counts: Vec<u32> = times.iter().map(|t| t.dolls).collect();
    assert_eq!(counts, [1, 9, 30]);
    for time in &times {
        assert!(
            time.median_ms.is_finite() && time.median_ms > 0.0,
            "{time:?}"
        );
        assert!(time.p99_ms.is_finite() && time.p99_ms > 0.0, "{time:?}");
        assert!(time.median_ms <= time.p99_ms, "{time:?}");
    }
}

#[test]
fn the_measures_are_named() {
    let times = [
        StepTime {
            dolls: 1,
            median_ms: 0.5,
            p99_ms: 0.75,
        },
        StepTime {
            dolls: 9,
            median_ms: 3.0,
            p99_ms: 4.0,
        },
    ];
    let out = measures(&times);
    assert_eq!(out.len(), 4);
    let expected = [
        ("step_time_median", 1.0, 0.5),
        ("step_time_p99", 1.0, 0.75),
        ("step_time_median", 9.0, 3.0),
        ("step_time_p99", 9.0, 4.0),
    ];
    for (measure, (name, dolls, value)) in out.iter().zip(expected) {
        assert_eq!(measure.name, name);
        assert_eq!(measure.unit, "ms");
        assert!((measure.value - value).abs() < 1e-12);
        let conditions = measure.conditions.as_ref().expect("conditions");
        assert_eq!(
            conditions.get("dolls"),
            Some(&ConditionValue::Number(dolls))
        );
        let build = ConditionValue::Text(BUILD_PROFILE.to_owned());
        assert_eq!(conditions.get("build"), Some(&build));
    }
    assert!(["release", "debug"].contains(&BUILD_PROFILE));
}
