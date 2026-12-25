//! The bench: the plan, the times of a step and the measures that come out.

use motion_formats::conditions::ConditionValue;
use motion_sim::SimError;
use motion_sim::bench::{BUILD_PROFILE, Plan, StepTime, measures, run};
use motion_sim::settings::{physics_world, standard};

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
    let times = run(&human(), &plan, &standard()).expect("a bench");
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

/// The error of the world for `settings`, as text, or `None` where it accepts them.
fn world_error(settings: &motion_formats::physics::PhysicsSettings) -> Option<String> {
    physics_world(settings).err().map(|e| e.to_string())
}

#[test]
fn the_bench_refuses_the_settings_that_the_world_refuses() {
    let plan = Plan::new(&[1], 1).expect("a plan");
    let mut other_version = standard();
    other_version.rapier_version = "0.0.1".to_owned();
    let mut no_pgs = standard();
    no_pgs.internal_pgs_iterations = 0;
    let mut no_rate = standard();
    no_rate.steps_per_second = 0;
    // Whether the world must refuse the settings: it does for another Rapier version; the others
    // are only checked to be treated as the world treats them, whatever that is.
    let cases = [(other_version, true), (no_pgs, false), (no_rate, false)];
    for (settings, must_refuse) in cases {
        let refused = world_error(&settings);
        if must_refuse {
            assert!(refused.is_some(), "the world accepts {settings:?}");
        }
        let got = run(&human(), &plan, &settings).err().map(|e| e.to_string());
        assert_eq!(got, refused, "{settings:?}");
    }
}

#[test]
fn the_bench_runs_with_other_solver_settings() {
    let plan = Plan::new(&[1], 3).expect("a plan");
    let mut settings = standard();
    settings.internal_pgs_iterations = 4;
    let times = run(&human(), &plan, &settings).expect("a bench");
    assert_eq!(times.len(), 1);
}
