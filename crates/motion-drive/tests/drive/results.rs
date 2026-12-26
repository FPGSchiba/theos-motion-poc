//! The best setting of a finished sweep, found again in `docs/results/r1.json` with the plan
//! `scenes/r1.sweep.ron` (P08 §5.6). The results are the committed ones; edited copies stay in
//! memory.

use motion_drive::DriveError;
use motion_drive::sweep::{Plan, Setting, best_of_results};
use motion_formats::conditions::Conditions;
use motion_formats::results::{self, Measure, Question, Results};

use crate::synthetic::root;

fn plan() -> Plan {
    let text = std::fs::read_to_string(root().join("scenes").join("r1.sweep.ron")).expect("a plan");
    Plan::parse(&text).expect("a valid plan")
}

fn r1() -> Results {
    let path = root().join("docs").join("results").join("r1.json");
    let text = std::fs::read_to_string(path).expect("the results of R1");
    results::load(&text).expect("valid results")
}

/// The value of a point of the grid: its conditions are the setting's and nothing else.
fn of_point(measure: &Measure, setting: &Setting) -> bool {
    measure.conditions == Some(Conditions::new(setting.conditions()))
}

fn problem(result: Result<impl std::fmt::Debug, DriveError>) -> String {
    match result {
        Err(DriveError::R1Results { problem }) => problem,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

// AC: MP-10.1
#[test]
fn the_best_setting_of_r1_is_the_one_the_file_names() {
    let results = r1();
    let best = best_of_results(&results, &plan()).expect("a best setting");
    let setting = best.setting;
    assert!((setting.hip_height - 0.9).abs() < 1e-12);
    assert!((setting.stiffness - 2000.0).abs() < 1e-9);
    assert!((setting.damping - 200.0).abs() < 1e-9);
    assert!((setting.max_up_force - 450.0).abs() < 1e-9);
    assert!((setting.max_side_force - 400.0).abs() < 1e-9);
    assert!((setting.max_upright_torque - 400.0).abs() < 1e-9);
    let recorded = results
        .values
        .iter()
        .find(|m| m.name == "best_helper_share")
        .expect("the file names it");
    assert_eq!(best.helper_share.to_bits(), recorded.value.to_bits());
}

// AC: MP-10.1
#[test]
fn another_question_is_refused() {
    let mut results = r1();
    results.question = Some(Question::R2);
    let message = problem(best_of_results(&results, &plan()));
    assert!(message.contains("R1"), "{message}");
    results.question = None;
    problem(best_of_results(&results, &plan()));
}

// AC: MP-10.1
#[test]
fn a_setting_without_values_is_refused() {
    let mut results = r1();
    let plan = plan();
    let first = plan.grid.settings()[0];
    results.values.retain(|m| !of_point(m, &first));
    let message = problem(best_of_results(&results, &plan));
    assert!(message.contains("hip_height"), "{message}");
}

// AC: MP-10.1
#[test]
fn no_usable_setting_is_refused() {
    let mut results = r1();
    let plan = plan();
    let points = plan.grid.settings();
    for measure in &mut results.values {
        if points.iter().any(|setting| of_point(measure, setting)) && measure.name == "falls" {
            measure.value = 1.0;
        }
    }
    problem(best_of_results(&results, &plan));
}

// AC: MP-10.1
#[test]
fn a_missing_best_helper_share_is_refused() {
    let mut results = r1();
    results.values.retain(|m| m.name != "best_helper_share");
    let message = problem(best_of_results(&results, &plan()));
    assert!(message.contains("best_helper_share"), "{message}");
}

// AC: MP-10.1
#[test]
fn a_best_helper_share_that_differs_by_one_bit_is_refused() {
    let mut results = r1();
    for measure in &mut results.values {
        if measure.name == "best_helper_share" {
            measure.value = f64::from_bits(measure.value.to_bits() + 1);
        }
    }
    let message = problem(best_of_results(&results, &plan()));
    assert!(message.contains("best_helper_share"), "{message}");
}

// AC: MP-10.1
#[test]
fn values_with_a_scene_are_no_part_of_a_grid_point() {
    // A value of a fixed scene that repeats a setting's conditions and one more must not count.
    let mut results = r1();
    let plan = plan();
    let best = best_of_results(&results, &plan).expect("a best setting");
    let mut extra = results
        .values
        .iter()
        .find(|m| of_point(m, &best.setting) && m.name == "helper_share")
        .cloned()
        .expect("a share");
    extra.value = 0.0;
    let mut conditions: std::collections::BTreeMap<_, _> =
        best.setting.conditions().into_iter().collect();
    conditions.insert(
        "scene".to_owned(),
        motion_formats::conditions::ConditionValue::Text("walk-flat".to_owned()),
    );
    extra.conditions = Some(Conditions::new(conditions));
    results.values.push(extra);
    let again = best_of_results(&results, &plan).expect("the same best setting");
    assert_eq!(again.setting, best.setting);
}
