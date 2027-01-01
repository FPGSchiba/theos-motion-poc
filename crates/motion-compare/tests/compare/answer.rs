//! The text of `answer.md`. The numbers in the three stored pages are made up.

use motion_compare::answer::{FIRST_LINE, answer};
use motion_compare::recordings::FIXED_SCENES;
use motion_compare::report::values;
use motion_compare::{Limit, Part, table};
use motion_formats::results::{Measure, Question, Results};

use crate::answer_page::{headline, judged, page, part, tables};
use crate::report::{fits, report, text_of, wrapped};
use crate::report_file::repository;
use crate::support::change::{GENERATED, PUNCHES, SHOVES, WALKS, find, set, set_condition};
use crate::support::results::{Files, text};

/// Breaks limits of R2 and R3, and takes the judgement of the scenes away.
fn not_yet(files: &mut Files) {
    set(&mut files.r2, "survived", &[], 69.0);
    set(&mut files.r3, "foot_sliding", WALKS, 67.84);
    set(&mut files.r1, "peak_limb_speed_spread", PUNCHES, 12.04);
    files.r2.dirty = true;
    files.look = None;
}

// AC: MP-11.2
#[test]
fn the_pages_are_the_stored_ones() {
    let look_open = |files: &mut Files| files.look = None;
    let cases = [
        (page(|_| {}), include_str!("../fixtures/answer-yes.md")),
        (page(not_yet), include_str!("../fixtures/answer-not-yet.md")),
        (page(look_open), include_str!("../fixtures/answer-open.md")),
    ];
    for (page, stored) in cases {
        assert_eq!(page, stored);
        assert!(!page.contains('\r'));
        assert!(page.ends_with('\n') && !page.ends_with("\n\n"));
        assert_eq!(page.lines().next(), Some(FIRST_LINE));
    }
}

// AC: MP-11.2
#[test]
fn the_question_is_that_of_the_umbrella() {
    let root = env!("CARGO_MANIFEST_DIR");
    let umbrella = std::fs::read_to_string(format!("{root}/../../docs/specs/00-umbrella.md"));
    let umbrella = umbrella.unwrap().replace("**", "");
    let umbrella: Vec<_> = umbrella.split_whitespace().collect();
    let page = page(|_| {});
    // The umbrella has it after a colon, so its first letter is a small one there.
    let question = page.split("\n\n").nth(1).unwrap();
    let question = question.strip_prefix("Can ").unwrap();
    let needed = format!("working program: can {question} The PoC is throwaway.");
    assert!(umbrella.join(" ").contains(&needed), "{question}");
}

// AC: MP-11.2
#[test]
fn the_headline_names_a_measure_once() {
    let both_falls = page(|files| {
        set(&mut files.r3, "falls_per_minute", GENERATED, 0.3);
        set(&mut files.r3, "falls", SHOVES, 2.0);
    });
    assert_eq!(
        headline(&both_falls),
        "**Not yet.** 1 of 6 measures failed: Falls (0.30 falls per minute, 2 on the fixed \
         scenes with shoves)"
    );
    // One row of two fails, and the measure and its part with it.
    let one_falls = page(|files| set(&mut files.r3, "falls", SHOVES, 1.0));
    assert!(headline(&one_falls).starts_with("**Not yet.** 1 of 6 measures failed: Falls ("));
    assert_eq!(part(&one_falls, "Survives").0, "not yet");
}

// AC: MP-11.2
#[test]
fn the_preference_is_written_as_it_was_given() {
    for (given, number, words, answered) in [
        ("P10", 1.0, "Jann prefers P10", "yes"),
        ("P08", 0.0, "Jann prefers P08", "not yet"),
        ("no difference", 0.0, "Jann sees no difference", "not yet"),
    ] {
        let page = page(|files| {
            let overall = find(files.look.as_mut().unwrap(), "prefers_p10", &[]);
            overall.value = number;
            set_condition(overall, "answer", text(given));
        });
        let (answer, measures) = part(&page, "Looks better");
        assert_eq!((answer.as_str(), measures.as_str()), (answered, words));
        let named = headline(&page).contains(&format!("P08 next to P10 ({words})"));
        assert_eq!(named, answered == "not yet");
    }
}

// AC: MP-11.2
#[test]
fn every_limit_of_r2_and_r3_has_a_part_and_every_part_a_measure() {
    for entry in table() {
        // R4 is optional and answers no part of the question.
        let is_asked = ![Question::R1, Question::R4].contains(&entry.question);
        let needed = is_asked && matches!(entry.limit, Limit::Pass(_));
        assert_eq!(entry.part.is_some(), needed, "{}", entry.measure);
    }
    for part in Part::ALL {
        assert!(table().iter().any(|entry| entry.part == Some(part)));
    }
    assert_eq!(tables(&page(|_| {}))[0].len(), 1 + Part::ALL.len());
}

// AC: MP-11.2
#[test]
fn every_measure_of_the_table_has_a_row() {
    let page = page(|_| {});
    let rows = &tables(&page)[1];
    // No file of R4 is given, so its measures have one row together.
    let given = || table().iter().filter(|e| e.question != Question::R4);
    for entry in given() {
        let question = format!("{:?}", entry.question);
        let limit = entry.limit.to_string();
        let found = rows
            .iter()
            .filter(|row| row[0] == question && row[1] == entry.measure && row[3] == limit);
        let needed = if entry.measure == "Falls" { 2 } else { 1 };
        assert_eq!(found.count(), needed, "{}", entry.measure);
    }
    // The header, the second row of the falls, and R4.
    assert_eq!(rows.len(), 1 + given().count() + 1 + 1);
}

// AC: MP-11.2
#[test]
fn what_varies_less_compares_the_two_spreads() {
    for (peak, momentum, words) in [
        (3.8, 7.5, "peak speed (3.8 % against 7.5 %)"),
        (7.5, 3.8, "change of momentum (3.8 % against 7.5 %)"),
        (3.8, 3.8, "both the same (3.8 %)"),
        // They differ, so they must not look the same.
        (3.81, 3.84, "peak speed (3.81 % against 3.84 %)"),
        // The limits of the peak speed count here as in its own row.
        (12.04, 7.6, "change of momentum (7.6 % against 12.04 %)"),
        (12.04, 12.04, "both the same (12.04 %)"),
    ] {
        let page = page(|files| {
            set(&mut files.r1, "peak_limb_speed_spread", PUNCHES, peak);
            set(&mut files.r1, "momentum_change_spread", PUNCHES, momentum);
        });
        assert_eq!(judged(&page, "Which varies", "%").0, words);
    }
}

// AC: MP-11.2
#[test]
fn texts_of_the_inputs_stay_in_their_cells() {
    let command = r"motion eval --run C:\my runs\_a\ | tee `x` *y* <b> &amp; \| [l](u) ~~z~~";
    let file = r"D:\my results\_new\r|1.json";
    let mut results = wrapped(report(|files| {
        files.r2.command = format!("{command}\r\n--next");
        files.r2.dirty = true;
    }));
    let first = results
        .values
        .iter_mut()
        .find(|value| value.name == "source_values");
    set_condition(first.unwrap(), "file", text(file));
    let sources = tables(&answer(&results).unwrap()).remove(3);
    assert_eq!(sources.len(), 5);
    assert_eq!(sources[1][0], file);
    let command = format!("{command} --next");
    let commit = format!("{} with uncommitted changes", "2".repeat(40));
    assert_eq!(sources[2], ["r2.json", "R2", &command, &commit]);
}

/// The message of a report that `change` made unreadable.
fn refused(change: impl FnOnce(&mut Results)) -> String {
    let mut results = wrapped(report(|_| {}));
    change(&mut results);
    answer(&results).unwrap_err().to_string()
}

// AC: MP-11.2
#[test]
fn a_value_that_the_page_needs_is_named_when_it_is_missing() {
    let generated = [("controller", "P10"), ("scenes", "generated-shoves")];
    let cases: [(&str, &[(&str, &str)]); 9] = [
        ("measured_time", &generated),
        ("falls", &generated),
        ("falls", &[("question", "R3")]),
        ("best_helper_share", &[]),
        ("helper_factor", &[]),
        ("measures_passed", &[("question", "R2")]),
        ("answer", &[]),
        ("source_values", &[("question", "R2")]),
        ("source_values", &[("question", "R3")]),
    ];
    for (name, point) in cases {
        let gone = |value: &Measure| value.name == name && fits(value, point);
        let message = refused(|results| {
            assert!(results.values.iter().any(gone));
            results.values.retain(|value| !gone(value));
        });
        assert!(message.starts_with("the report: "), "{message}");
        assert!(message.contains(&format!("`{name}`")), "{message}");
        for (_, word) in point {
            assert!(message.contains(word), "{message}");
        }
        assert!(message.ends_with("is missing"), "{message}");
    }
}

// AC: MP-11.2
#[test]
fn a_condition_that_the_page_cannot_read_is_named() {
    for (name, condition) in [
        ("answer", "verdict"),
        ("survived", "verdict"),
        ("survived", "measure"),
        ("scenes_looked_at", "answer"),
        ("source_values", "dirty"),
        ("helper_share", "limit_value"),
    ] {
        // The first of a name is the judged one.
        let message = refused(|results| {
            let mut values = results.values.iter_mut();
            let value = values.find(|value| value.name == name).unwrap();
            set_condition(value, condition, text("maybe"));
        });
        assert!(message.starts_with(&format!("the report: `{name}`")));
        assert!(message.contains(&format!("as `{condition}`")), "{message}");
    }
}

// AC: MP-11.2
#[test]
fn an_answer_that_its_rows_contradict_is_refused() {
    let fails = |files: &mut Files| set(&mut files.r2, "survived", &[], 94.0);
    let look_open = |files: &mut Files| files.look = None;
    let reports = [
        (report(|_| {}), "yes"),
        (report(fails), "not yet"),
        (report(look_open), "open"),
    ];
    for (values, needed) in reports {
        for given in ["yes", "not yet", "open"] {
            let mut results = wrapped(values.clone());
            let mut answers = results.values.iter_mut();
            let value = answers.find(|value| value.name == "answer").unwrap();
            set_condition(value, "verdict", text(given));
            let page = answer(&results);
            if given == needed {
                assert!(page.is_ok());
                continue;
            }
            assert_eq!(
                page.unwrap_err().to_string(),
                format!(
                    "the report: `answer` is `{given}`, but its rows of R2 and R3 give `{needed}`"
                )
            );
        }
    }
}

// AC: MP-11.2
#[test]
fn only_a_value_of_a_scene_may_be_missing() {
    let mut results = wrapped(report(|_| {}));
    let point = [("scene", "walk-flat"), ("controller", "P08")];
    results
        .values
        .retain(|value| value.name != "joint_error" || !fits(value, &point));
    let scenes = tables(&answer(&results).unwrap()).remove(2);
    assert_eq!(scenes.len(), 1 + FIXED_SCENES.len());
    assert_eq!(scenes[1][0], "walk-flat");
    assert_eq!(scenes[1][5], "– / 1.5");
    // No foot touches the ground there, on neither side.
    assert_eq!(scenes[9][0], "walk-shoves-3");
    assert_eq!(scenes[9][6], "– / –");
}

// AC: MP-11.2
#[test]
fn the_repositorys_page_names_every_failed_measure() {
    let results = wrapped(values(&repository()).unwrap());
    let page = answer(&results).unwrap();
    let failed = results
        .values
        .iter()
        .filter(|value| fits(value, &[("verdict", "fail")]) && value.name != "measures_passed");
    for value in failed {
        let measure = text_of(value, "measure");
        assert!(headline(&page).contains(measure), "{measure}");
    }
}
