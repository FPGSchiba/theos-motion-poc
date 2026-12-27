//! The values of the scenes, of the learned run and of the files in the report.

use std::collections::BTreeSet;

use motion_compare::recordings::FIXED_SCENES;
use motion_compare::report::values;
use motion_formats::results::Measure;

use crate::report::{at, close, condition, fits, named, names, report, text_of};
use crate::support::change::{GENERATED, WALKS, double, find, remove};
use crate::support::episodes::WITHOUT_FOOTSTEP;
use crate::support::results::Files;

pub(crate) const SIX: [&str; 6] = [
    "helper_share",
    "helper_side_share",
    "joint_error",
    "foot_sliding",
    "falls",
    "measured_time",
];

/// The values `name` of `scene` that a results file has for the side.
fn listed<'a>(files: &'a Files, name: &str, scene: &str, p08: bool) -> Vec<&'a Measure> {
    let (results, point) = if p08 {
        (&files.r1, vec![("scene", scene)])
    } else {
        (&files.r3, vec![("controller", "policy"), ("scenes", scene)])
    };
    let found = results.values.iter();
    found
        .filter(|value| value.name == name && fits(value, &point))
        .collect()
}

// AC: MP-11.1
#[test]
fn six_values_of_every_scene_come_from_the_results_of_both_sides() {
    let files = Files::of_episodes();
    let values = report(|_| {});
    let mut count = 0;
    for scene in FIXED_SCENES {
        for name in SIX {
            for (controller, p08) in [("P08", true), ("P10", false)] {
                let source = listed(&files, name, scene, p08);
                let given: Vec<_> = named(&values, name)
                    .into_iter()
                    .filter(|value| fits(value, &[("scene", scene), ("controller", controller)]))
                    .collect();
                if name == "foot_sliding" && scene == WITHOUT_FOOTSTEP {
                    assert!(
                        source.is_empty() && given.is_empty(),
                        "{scene} {controller}"
                    );
                    continue;
                }
                assert_eq!(source.len(), 1, "{name} {scene} {controller}");
                assert_eq!(given.len(), 1, "{name} {scene} {controller}");
                assert_eq!(given[0].value.to_bits(), source[0].value.to_bits());
                assert_eq!(given[0].unit, source[0].unit);
                assert_eq!(names(given[0]), ["controller", "scene"]);
                count += 1;
            }
        }
    }
    // Six values, ten scenes, two sides, but for the two slidings of the scene without footsteps.
    assert_eq!(count, 6 * 10 * 2 - 2);
    // Every joint error has a number of its own, so a swapped scene or side shows.
    let errors: BTreeSet<_> = named(&values, "joint_error")
        .into_iter()
        .filter(|value| condition(value, "scene").is_some())
        .map(|value| value.value.to_bits())
        .collect();
    assert_eq!(errors.len(), 20);
}

// AC: MP-11.1
#[test]
fn a_value_that_the_results_have_twice_is_an_error() {
    let mut files = Files::of_episodes();
    double(&mut files.r1, "helper_share", &[("scene", "walk-flat")]);
    let message = values(&files.inputs().unwrap()).unwrap_err().to_string();
    for word in ["r1.json", "walk-flat", "more than once"] {
        assert!(message.contains(word), "`{word}` is not in: {message}");
    }

    let mut files = Files::of_episodes();
    let point = [("controller", "policy"), ("scenes", "walk-flat")];
    double(&mut files.r3, "helper_share", &point);
    let message = values(&files.inputs().unwrap()).unwrap_err().to_string();
    for word in ["r3.json", "walk-flat", "more than once"] {
        assert!(message.contains(word), "`{word}` is not in: {message}");
    }
}

// AC: MP-11.1
#[test]
fn a_judged_value_that_is_missing_is_an_error() {
    let mut files = Files::of_episodes();
    remove(&mut files.r3, "joint_error", WALKS);
    let message = values(&files.inputs().unwrap()).unwrap_err().to_string();
    assert!(message.contains("joint_error"), "{message}");
}

// AC: MP-11.1
#[test]
fn the_generated_shoves_give_falls_and_time_beside_the_rate() {
    let mut files = Files::of_episodes();
    let values = report(|_| {});
    for name in ["falls", "measured_time"] {
        let point = [("controller", "P10"), ("scenes", "generated-shoves")];
        let given = at(&values, name, &point);
        let listed = find(&mut files.r3, name, GENERATED);
        assert_eq!(given.value.to_bits(), listed.value.to_bits());
        assert_eq!(given.unit, listed.unit);
        assert_eq!(names(given), ["controller", "scenes"]);
    }
}

// AC: MP-11.1
#[test]
fn the_level_and_the_helper_factor_are_those_of_the_learned_run() {
    let values = report(|_| {});
    for (name, number) in [("level", 10.0), ("helper_factor", 0.2)] {
        let given = at(&values, name, &[]);
        assert!(close(given.value, number));
        assert_eq!(names(given), ["controller"]);
        assert_eq!(text_of(given, "controller"), "P10");
        assert_eq!(given.unit, "1");
    }
}

// AC: MP-11.1
#[test]
fn every_file_is_listed_with_how_many_values_it_has() {
    let inputs = Files::of_episodes().inputs().unwrap();
    let values = report(|_| {});
    assert_eq!(named(&values, "source_values").len(), 4);
    let sources = [
        (inputs.sides().r1(), "R1"),
        (inputs.r2(), "R2"),
        (inputs.sides().r3(), "R3"),
        (inputs.look().unwrap(), "R3"),
    ];
    for (file, question) in sources {
        let given = at(&values, "source_values", &[("file", &file.file)]);
        let count = f64::from(u32::try_from(file.results.values.len()).unwrap());
        assert!(close(given.value, count));
        assert_eq!(given.unit, "count");
        assert_eq!(text_of(given, "question"), question);
        assert_eq!(text_of(given, "command"), file.results.command);
        assert_eq!(text_of(given, "commit"), file.results.commit);
        assert_eq!(text_of(given, "dirty"), "no");
        assert_eq!(text_of(given, "sha256"), file.sha256);
    }
    let dirty = report(|files| files.r2.dirty = true);
    let r2 = at(&dirty, "source_values", &[("file", "r2.json")]);
    assert_eq!(text_of(r2, "dirty"), "yes");
    let without = report(|files| files.look = None);
    assert_eq!(named(&without, "source_values").len(), 3);
}
