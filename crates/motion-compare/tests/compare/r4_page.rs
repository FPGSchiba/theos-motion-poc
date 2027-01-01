//! The report and the page with and without R4. All files are synthetic.

use motion_compare::answer::answer;
use motion_compare::report::values;
use motion_formats::results::{self, Measure, Results};

use crate::answer_page::{headline, judged, page, part, tables};
use crate::r4::{find, inputs};
use crate::report::{at, close, fits, named, names, report, wrapped};
use crate::support::change::{WALKS, double, set};
use crate::support::results::Files;
use crate::support::strikes::r4;

/// The report with R4, after `change`.
fn report_with(change: impl FnOnce(&mut Files, &mut Results)) -> Results {
    let (mut files, mut r4) = (Files::of_episodes(), r4());
    change(&mut files, &mut r4);
    wrapped(values(&inputs(files, r4).unwrap()).unwrap())
}

fn is_of_r4(value: &Measure) -> bool {
    fits(value, &[("question", "R4")])
}

/// Breaks every limit of R4.
fn fail(r4: &mut Results) {
    for (name, value) in [
        ("strikes_on_target", 1.0),
        ("strikes_on_time", 2.0),
        ("peak_limb_speed_spread", 50.0),
    ] {
        find(r4, name).value = value;
    }
}

// AC: MP-12.2
#[test]
fn without_r4_the_report_and_the_page_are_as_before() {
    let without = wrapped(report(|_| {}));
    let saved = results::save(&without).unwrap();
    assert!(!saved.contains("R4"));
    let stored = include_str!("../fixtures/answer-yes.md");
    assert_eq!(answer(&without).unwrap(), stored);
    // R4 only adds values of its own, so all others keep their places.
    let mut with = report_with(|_, _| {});
    with.values.retain(|value| !is_of_r4(value));
    assert_eq!(results::save(&with).unwrap(), saved);
}

// AC: MP-12.2
#[test]
fn without_r4_the_headline_does_not_call_it_open() {
    let page = page(|files| files.look = None);
    assert_eq!(
        headline(&page),
        "**Open.** No measure failed; 1 is open: Jann looks at the ten fixed scenes, P08 next to \
         P10"
    );
}

// AC: MP-12.2
#[test]
fn an_r4_that_fails_does_not_change_the_headline() {
    let yes = answer(&report_with(|_, r4| fail(r4))).unwrap();
    assert_eq!(headline(&yes), "**Yes.** All 6 measures passed.");

    let not_yet = report_with(|files, r4| {
        fail(r4);
        set(&mut files.r3, "foot_sliding", WALKS, 25.0);
    });
    assert_eq!(
        headline(&answer(&not_yet).unwrap()),
        "**Not yet.** 1 of 6 measures failed: Planted foot sliding (25 mm per step)"
    );
}

// AC: MP-12.2
#[test]
fn the_page_says_below_the_rows_of_r4_what_it_is_and_that_it_does_not_count() {
    let words = "R4 is a policy that learns to hit a target with its fist at a given moment (P12). \
                 R4 does not count for the answer, which rests on R2 and R3. Its strikes were made \
                 with the helper at 30 % of its limits.";
    let passes = report_with(|_, _| {});
    let fails = report_with(|_, r4| fail(r4));
    for (report, verdict) in [(passes, "pass"), (fails, "fail")] {
        let page = answer(&report).unwrap();
        // The last row of the table, then the sentence as a paragraph of its own.
        let below = format!(" | 3–12 % | {verdict} |\n\n{words}\n\n## The ten fixed scenes");
        assert!(page.contains(&below), "{page}");
        assert_eq!(page.matches(words).count(), 1);
    }
    for stored in [
        include_str!("../fixtures/answer-yes.md"),
        include_str!("../fixtures/answer-not-yet.md"),
        include_str!("../fixtures/answer-open.md"),
    ] {
        assert!(!stored.contains("does not count"));
    }
    assert!(!page(|_| {}).contains("does not count"));
}

/// Sets a value about the run of R4.
fn set_run(r4: &mut Results, name: &str, number: f64) {
    let mut values = r4.values.iter_mut();
    values.find(|value| value.name == name).unwrap().value = number;
}

// AC: MP-12.2
#[test]
fn the_page_says_with_how_much_help_r4_was_played() {
    for (factor, share) in [(1.0, "100"), (0.2, "20"), (0.125, "12.5"), (0.0, "0")] {
        let report = report_with(|_, r4| set_run(r4, "helper_factor", factor));
        let page = answer(&report).unwrap();
        let words = format!("Its strikes were made with the helper at {share} % of its limits.\n");
        assert!(page.contains(&words), "{page}");
        // R3 keeps its own.
        assert!(
            part(&page, "Survives")
                .1
                .ends_with("with the helper at 20 % of its limits")
        );
    }
}

// AC: MP-12.2
#[test]
fn the_level_and_the_helper_factor_of_r4_are_in_the_report() {
    let report = report_with(|_, _| {});
    for (name, of_r3, of_r4) in [("level", 10.0, 3.0), ("helper_factor", 0.2, 0.3)] {
        for (point, conditions, number) in [
            (("controller", "P10"), ["controller"], of_r3),
            (("question", "R4"), ["question"], of_r4),
        ] {
            let value = at(&report.values, name, &[point]);
            assert!(close(value.value, number), "{name}");
            assert_eq!(names(value), conditions);
        }
        assert_eq!(named(&report.values, name).len(), 2);
    }
}

// AC: MP-12.2
#[test]
fn a_missing_or_doubled_value_about_the_run_of_r4_is_refused() {
    let message = |r4| {
        let inputs = inputs(Files::of_episodes(), r4).unwrap();
        values(&inputs).unwrap_err().to_string()
    };
    for name in ["level", "helper_factor"] {
        let mut missing = r4();
        missing.values.retain(|value| value.name != name);
        assert_eq!(message(missing), format!("r4.json: `{name}` is missing"));

        let mut doubled = r4();
        double(&mut doubled, name, &[]);
        let words = format!("r4.json: `{name}` is there more than once");
        assert_eq!(message(doubled), words);
    }
}

// AC: MP-12.2
#[test]
fn the_page_has_the_measures_and_the_file_of_r4() {
    let report = report_with(|_, r4| find(r4, "strikes_on_time").value = 89.0);
    let saved = results::save(&report).unwrap();
    assert_eq!(results::load(&saved).unwrap(), report);
    let tables = tables(&answer(&report).unwrap());
    let rows = tables[1].iter().filter(|row| row[0] == "R4");
    let rows: Vec<_> = rows.map(|row| row[1..].join(" | ")).collect();
    assert_eq!(
        rows,
        [
            "strikes within 0.2 m of the target | 99 of 100 strikes | 99 of 100 | pass",
            "speed peak within ±17 ms of the due time | 89 of 100 strikes | 90 of 100 | fail",
            "standard deviation of peak fist speed | 6.3 % | 3–12 % | pass",
        ]
    );
    let command = "synthetic, not a measurement: motion eval R4";
    let source = tables[3].last().unwrap();
    assert_eq!(*source, ["r4.json", "R4", command, &"5".repeat(40)]);
}

// AC: MP-12.2
#[test]
fn a_report_with_only_a_part_of_r4_gives_no_page() {
    let whole = report_with(|_, _| {});
    let of_r4: Vec<_> = whole.values.iter().filter(|v| is_of_r4(v)).collect();
    assert_eq!(of_r4.len(), 6);
    // The page does not show the level, as it does not for R3.
    for gone in of_r4.into_iter().filter(|value| value.name != "level") {
        let mut report = whole.clone();
        report.values.retain(|value| value != gone);
        let message = answer(&report).unwrap_err().to_string();
        for word in [gone.name.as_str(), "`R4`", "is missing"] {
            assert!(message.contains(word), "`{word}` is not in: {message}");
        }
    }
}

// AC: MP-12.2
#[test]
fn a_value_of_r4_never_looks_like_a_limit_that_it_is_not() {
    for (name, measure, inside, outside) in [
        ("strikes_on_target", "strikes within", 99.0, 98.999),
        ("strikes_on_time", "speed peak", 90.0, 89.999),
        ("peak_limb_speed_spread", "standard", 3.0, 2.999),
        ("peak_limb_speed_spread", "standard", 12.0, 12.001),
    ] {
        let at = |value: f64| {
            let report = report_with(|_, r4| find(r4, name).value = value);
            judged(&answer(&report).unwrap(), measure, "")
        };
        let (inside, outside) = (at(inside), at(outside));
        assert_eq!((inside.1.as_str(), outside.1.as_str()), ("pass", "fail"));
        assert_ne!(inside.0, outside.0, "{name}");
    }
}
