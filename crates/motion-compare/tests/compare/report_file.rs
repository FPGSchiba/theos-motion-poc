//! That the values of the report are a valid results file.

use motion_compare::recordings::FIXED_SCENES;
use motion_compare::report::{is_report, values};
use motion_compare::{Inputs, Sides};
use motion_formats::results::{self, Question};

use crate::report::{fits, report, wrapped};
use crate::report_scenes::SIX;
use crate::support::change::source;
use crate::support::results::Files;

// AC: MP-11.1
#[test]
fn the_values_are_a_valid_report_that_survives_saving() {
    let results = wrapped(report(|_| {}));
    let saved = results::save(&results).unwrap();
    assert_eq!(results::load(&saved).unwrap(), results);
    assert!(is_report(&results));
}

// AC: MP-11.1
#[test]
fn only_the_report_is_a_report() {
    let files = Files::of_episodes();
    let mut all = vec![files.r1, files.r2, files.r3];
    all.extend(files.look);
    for file in &all {
        assert!(!is_report(file));
    }
    let mut with_question = wrapped(report(|_| {}));
    with_question.question = Some(Question::R3);
    assert!(!is_report(&with_question));
    let mut without_answer = wrapped(report(|_| {}));
    without_answer.values.retain(|value| value.name != "answer");
    assert!(!is_report(&without_answer));
}

// AC: MP-11.1
#[test]
fn the_repositorys_results_give_a_valid_report() {
    let read = |name: &str| {
        let root = env!("CARGO_MANIFEST_DIR");
        let text = std::fs::read_to_string(format!("{root}/../../docs/results/{name}.json"));
        let file = format!("docs/results/{name}.json");
        source(&file, results::load(&text.unwrap()).unwrap())
    };
    let sides = Sides::new(read("r1"), read("r3")).unwrap();
    let inputs = Inputs::new(sides, read("r2"), None).unwrap();
    let results = wrapped(values(&inputs).unwrap());
    let saved = results::save(&results).unwrap();
    assert_eq!(results::load(&saved).unwrap(), results);
    assert!(is_report(&results));
}

// AC: MP-11.1
#[test]
fn the_real_report_has_all_six_values_of_every_scene_and_controller() {
    let read = |name: &str| {
        let root = env!("CARGO_MANIFEST_DIR");
        let text = std::fs::read_to_string(format!("{root}/../../docs/results/{name}.json"));
        source(name, results::load(&text.unwrap()).unwrap())
    };
    let sides = Sides::new(read("r1"), read("r3")).unwrap();
    let values = values(&Inputs::new(sides, read("r2"), None).unwrap()).unwrap();
    for scene in FIXED_SCENES {
        for controller in ["P08", "P10"] {
            for name in SIX {
                let point = [("scene", scene), ("controller", controller)];
                let found = values.iter().filter(|value| value.name == name);
                let found = found.filter(|value| fits(value, &point)).count();
                assert_eq!(found, 1, "{name} {scene} {controller}");
            }
        }
    }
}
