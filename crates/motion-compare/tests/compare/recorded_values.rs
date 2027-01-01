//! The values of a recording, measured again, are those of the results.

use motion_compare::recordings::{FIXED_SCENES, Side};
use motion_formats::conditions::ConditionValue;
use motion_formats::results;
use motion_metrics::Episode;

use crate::support::case::{BOTH, Case, assert_refused, file_of};
use crate::support::change::{find, remove, set};
use crate::support::episodes::{WITH_FALL, WITHOUT_FOOTSTEP};
use crate::support::results::Files;

/// Without this a rule that is never reached would look tested.
#[test]
fn the_synthetic_episodes_have_what_the_rules_need() {
    let mut files = Files::of_episodes();
    for results in [&files.r1, &files.r3] {
        results::validate(results).unwrap();
    }
    for (results, point) in [(&mut files.r1, "scene"), (&mut files.r3, "scenes")] {
        for scene in FIXED_SCENES {
            let falls = find(results, "falls", &[(point, scene)]).value;
            assert_eq!(falls > 0.0, scene == WITH_FALL, "{scene}");
            let slides = results.values.iter().any(|value| {
                let conditions = value.conditions.as_ref();
                let scene = ConditionValue::Text(scene.to_owned());
                value.name == "foot_sliding"
                    && value.value > 0.0
                    && conditions.and_then(|all| all.get(point)) == Some(&scene)
            });
            assert_eq!(slides, scene != WITHOUT_FOOTSTEP, "{scene}");
        }
    }
}

// AC: MP-11.1
#[test]
fn a_value_that_differs_from_the_results_is_refused() {
    for side in BOTH {
        for name in ["falls", "helper_share", "foot_sliding"] {
            let scaled = |factor: f64| {
                move |case: &mut Case| {
                    let (_, results, point) = case.side(side);
                    let value = find(results, name, &point).value;
                    set(results, name, &point, value * factor);
                }
            };
            let results = match side {
                Side::P08 => "r1.json",
                Side::P10 => "r3.json",
            };
            let file = file_of(side, WITH_FALL);
            let words = [file.as_str(), &format!("`{name}`"), WITH_FALL, results];
            assert_refused(WITH_FALL, scaled(1.0 + 1e-8), &words);
            assert_refused(WITH_FALL, scaled(1.0 - 1e-8), &words);

            let mut case = Case::of(WITH_FALL);
            scaled(1.0 + 1e-12)(&mut case);
            case.check().unwrap();
        }
    }
}

// AC: MP-11.1
#[test]
fn sliding_in_only_one_of_results_and_recording_is_refused() {
    for side in BOTH {
        let only_recorded = |case: &mut Case| {
            let (_, results, point) = case.side(side);
            remove(results, "foot_sliding", &point);
        };
        let file = file_of(side, "walk-flat");
        assert_refused(
            "walk-flat",
            only_recorded,
            &[&file, "`foot_sliding`", "missing in r"],
        );

        let only_listed = |case: &mut Case| {
            let (_, results, point) = case.side(side);
            let mut value = find(results, "falls", &point).clone();
            "foot_sliding".clone_into(&mut value.name);
            results.values.push(value);
        };
        let file = file_of(side, WITHOUT_FOOTSTEP);
        let words = [&file, "`foot_sliding`", "is missing when"];
        assert_refused(WITHOUT_FOOTSTEP, only_listed, &words);
    }
}

// AC: MP-11.1
#[test]
fn a_broken_step_is_refused() {
    for side in BOTH {
        assert_refused(
            "walk-flat",
            |case| {
                let recording = case.side(side).0;
                let old = &recording.episode;
                let mut steps = old.steps().to_vec();
                steps[7].helper.force[1] = f32::NAN;
                let header = old.header().clone();
                recording.episode = Episode::new(header, steps, old.end().reason).unwrap();
            },
            &[&file_of(side, "walk-flat"), "broken", "step 7"],
        );
    }
}
