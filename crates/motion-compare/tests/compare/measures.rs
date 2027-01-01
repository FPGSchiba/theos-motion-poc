//! The verdicts: which value each measure reads, and what it makes of it. Every limit of the plain
//! number rules is tested beside them.

use motion_compare::{Inputs, Judged, Limit, Part, Sides, Verdict, judge, table, verdict_of};
use motion_formats::results::{self, Question};

use crate::support::change::{
    BUMPS, GENERATED, PUNCHES, Point, SHOVES, WALKS, find, remove, set, set_condition, source,
};
use crate::support::results::{Files, text};

fn judged(change: impl FnOnce(&mut Files)) -> Vec<Judged> {
    let mut files = Files::valid();
    change(&mut files);
    judge(&files.inputs().unwrap()).unwrap()
}

/// The row of a value, which must be there once.
fn row<'a>(rows: &'a [Judged], name: &str) -> &'a Judged {
    let found: Vec<_> = rows.iter().filter(|row| row.value.name == name).collect();
    assert_eq!(found.len(), 1, "rows of `{name}`");
    found[0]
}

// AC: MP-11.1
#[test]
fn every_measure_is_judged_in_the_order_of_the_table() {
    let rows = judged(|_| {});
    let given: Vec<_> = rows
        .iter()
        .map(|row| (row.entry.question, row.value.name.as_str(), row.verdict))
        .collect();
    assert_eq!(
        given,
        [
            (Question::R1, "best_helper_share", Verdict::Good),
            (Question::R1, "peak_limb_speed_spread", Verdict::Good),
            (Question::R1, "peak_limb_speed_share", Verdict::Good),
            (Question::R1, "momentum_change_spread", Verdict::Recorded),
            (Question::R2, "survived", Verdict::Pass),
            (Question::R2, "train_steps_per_second", Verdict::Recorded),
            (Question::R3, "helper_share", Verdict::Pass),
            (Question::R3, "falls_per_minute", Verdict::Pass),
            (Question::R3, "falls", Verdict::Pass),
            (Question::R3, "joint_error", Verdict::Pass),
            (Question::R3, "foot_sliding", Verdict::Pass),
            (Question::R3, "scenes_looked_at", Verdict::Pass),
        ]
    );
}

// AC: MP-11.1
#[test]
fn a_strike_of_r1_is_graded() {
    for (name, value, verdict) in [
        ("peak_limb_speed_spread", 2.999, Verdict::InBetween),
        ("peak_limb_speed_spread", 20.001, Verdict::Bad),
        ("peak_limb_speed_share", 79.999, Verdict::InBetween),
        ("peak_limb_speed_share", 49.999, Verdict::Bad),
    ] {
        let rows = judged(|files| set(&mut files.r1, name, PUNCHES, value));
        assert_eq!(row(&rows, name).verdict, verdict, "`{name}` of {value}");
    }
}

// AC: MP-11.1
#[test]
fn r2_needs_95_survivors() {
    for (survived, verdict) in [(94.0, Verdict::Fail), (95.0, Verdict::Pass)] {
        let rows = judged(|files| set(&mut files.r2, "survived", &[], survived));
        assert_eq!(row(&rows, "survived").verdict, verdict);
    }
}

// AC: MP-11.1
#[test]
fn a_value_of_r3_is_held_to_its_limit() {
    for (name, point, passes, fails) in [
        ("falls_per_minute", GENERATED, 0.1, 0.1001),
        ("falls", SHOVES, 0.0, 1.0),
        ("joint_error", WALKS, 4.999, 5.0),
        ("foot_sliding", WALKS, 19.999, 20.0),
    ] {
        for (value, verdict) in [(passes, Verdict::Pass), (fails, Verdict::Fail)] {
            let rows = judged(|files| set(&mut files.r3, name, point, value));
            let row = row(&rows, name);
            assert_eq!(row.verdict, verdict, "`{name}` of {value}");
            assert_eq!(row.value.value.to_bits(), value.to_bits());
        }
    }
}

// AC: MP-11.1
#[test]
fn the_helper_share_of_r1_is_graded() {
    for (share, verdict) in [
        (69.999, Verdict::Good),
        (70.0, Verdict::InBetween),
        (90.0, Verdict::InBetween),
        (90.001, Verdict::Bad),
    ] {
        let rows = judged(|files| {
            set(&mut files.r1, "best_helper_share", &[], share);
            set(&mut files.r3, "r1_best_helper_share", &[], share);
        });
        assert_eq!(row(&rows, "best_helper_share").verdict, verdict, "{share}");
    }
}

// AC: MP-11.1
#[test]
fn no_usable_setting_is_bad_with_and_without_a_share() {
    for with_share in [true, false] {
        let mut files = Files::valid();
        set(&mut files.r1, "usable_settings", &[], 0.0);
        if !with_share {
            remove(&mut files.r1, "best_helper_share", &[]);
        }
        let rows = table()[0].judge(&files.inputs().unwrap()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].value.name, "usable_settings");
        assert_eq!(rows[0].verdict, Verdict::Bad);
    }
}

// AC: MP-11.1
#[test]
fn the_helper_share_of_r3_is_held_to_half_of_r1() {
    let best = 60.895_f64;
    let half = best / 2.0;
    for (share, verdict) in [
        (half.next_down(), Verdict::Pass),
        (half, Verdict::Pass),
        (half.next_up(), Verdict::Fail),
    ] {
        let rows = judged(|files| {
            set(&mut files.r1, "best_helper_share", &[], best);
            set(&mut files.r3, "r1_best_helper_share", &[], best);
            set(&mut files.r3, "helper_share", BUMPS, share);
        });
        let row = row(&rows, "helper_share");
        assert_eq!(row.verdict, verdict, "{share} %");
        assert_eq!(row.limit_value, Some(half));
        let limits = rows.iter().filter(|row| row.limit_value.is_some());
        assert_eq!(limits.count(), 1, "only this limit comes from a file");
    }
}

// AC: MP-11.1
#[test]
fn one_fall_on_the_fixed_shoves_fails_beside_a_rate_of_zero() {
    let rows = judged(|files| {
        set(&mut files.r3, "falls_per_minute", GENERATED, 0.0);
        set(&mut files.r3, "falls", SHOVES, 1.0);
    });
    let falls: Vec<_> = rows
        .iter()
        .filter(|row| row.entry.part == Some(Part::Survives))
        .map(|row| row.verdict)
        .collect();
    assert_eq!(falls, [Verdict::Pass, Verdict::Fail]);
    assert_eq!(verdict_of(falls), Verdict::Fail);
}

/// Sets an answer of the judgement that does not prefer P10.
fn answer(files: &mut Files, point: Point<'_>, answer: &str) {
    let value = find(files.look.as_mut().unwrap(), "prefers_p10", point);
    value.value = 0.0;
    set_condition(value, "answer", text(answer));
}

// AC: MP-11.1
#[test]
fn the_preference_is_the_one_over_all_scenes() {
    let preference = |change: fn(&mut Files)| {
        let rows = judged(change);
        let row = row(&rows, "scenes_looked_at");
        (row.value.value, row.verdict)
    };
    assert_eq!(preference(|_| {}), (10.0, Verdict::Pass));
    // P08 and "no difference" both have the number 0.
    for change in [
        (|files| answer(files, &[], "P08")) as fn(&mut Files),
        |files| answer(files, &[], "no difference"),
    ] {
        assert_eq!(preference(change), (10.0, Verdict::Fail));
    }
    let one_scene = preference(|files| {
        answer(files, &[("scene", "walk-flat")], "P08");
    });
    assert_eq!(one_scene, (10.0, Verdict::Pass));
    let no_file = preference(|files| files.look = None);
    assert_eq!(no_file, (0.0, Verdict::Open));
}

// AC: MP-11.1
#[test]
fn a_question_fails_before_it_is_open() {
    use Verdict::{Fail, Open, Pass, Recorded};
    assert_eq!(verdict_of([Pass, Recorded, Pass]), Pass);
    assert_eq!(verdict_of([Pass, Open, Pass]), Open);
    assert_eq!(verdict_of([Open, Fail, Pass]), Fail);
    assert_eq!(verdict_of([Fail, Open]), Fail);
}

// AC: MP-11.1
#[test]
fn nothing_measured_is_open() {
    assert_eq!(verdict_of([]), Verdict::Open);
    assert_eq!(verdict_of([Verdict::Recorded]), Verdict::Pass);
}

// AC: MP-11.1
#[test]
fn the_text_of_a_verdict_is_read_back() {
    for (verdict, text) in [
        (Verdict::Good, "good"),
        (Verdict::InBetween, "in between"),
        (Verdict::Bad, "bad"),
        (Verdict::Pass, "pass"),
        (Verdict::Fail, "fail"),
        (Verdict::Open, "open"),
        (Verdict::Recorded, "recorded"),
    ] {
        assert_eq!(verdict.text(), text);
        assert_eq!(Verdict::from_text(text), Some(verdict));
    }
    assert_eq!(Verdict::from_text("Pass"), None);
}

// AC: MP-11.1
#[test]
fn every_limit_of_r2_and_r3_belongs_to_a_part() {
    for entry in table() {
        // R4 is optional and answers no part of the question.
        let is_asked = ![Question::R1, Question::R4].contains(&entry.question);
        let has_limit = is_asked && matches!(entry.limit, Limit::Pass(_));
        assert_eq!(entry.part.is_some(), has_limit, "{}", entry.measure);
    }
    for part in Part::ALL {
        assert!(table().iter().any(|entry| entry.part == Some(part)));
    }
}

// AC: MP-11.1
#[test]
fn the_real_files_are_judged() {
    let load = |name: &str| {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/results/");
        let text = std::fs::read_to_string(format!("{folder}{name}")).unwrap();
        source(name, results::load(&text).unwrap())
    };
    let sides = Sides::new(load("r1.json"), load("r3.json")).unwrap();
    let rows = judge(&Inputs::new(sides, load("r2.json"), None).unwrap()).unwrap();
    for entry in table() {
        // No file of R4 is given.
        let is_given = entry.question != Question::R4;
        assert_eq!(
            rows.iter().any(|row| std::ptr::eq(row.entry, entry)),
            is_given,
            "the verdict of `{}`",
            entry.measure
        );
    }
}
