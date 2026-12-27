//! Whether the recordings of a scene belong to the results and to each other, by their headers.

use std::collections::BTreeSet;

use motion_compare::recordings::{FIXED_SCENES, Side, file_name};
use motion_formats::conditions::ConditionValue;
use motion_formats::episode::Header;
use motion_formats::ground::Ground;
use motion_formats::results;
use motion_formats::scene::Shove;

use crate::support::case::{BOTH, Case, assert_refused, edit, file_of};
use crate::support::change::{Point, find, remove};
use crate::support::results::{CHECKPOINT, RUN, best_setting, conditions_of};

// AC: MP-11.1
#[test]
fn all_ten_pairs_pass() {
    for scene in FIXED_SCENES {
        let case = Case::of(scene);
        let seed = case.p08.episode.header().scene.seed;
        let pair = case.check().unwrap();
        assert_eq!(pair.scene(), scene);
        assert_eq!(pair.sha256(Side::P08), "8".repeat(64));
        assert_eq!(pair.sha256(Side::P10), "a".repeat(64));
        assert_eq!(pair.seed(), seed);
    }
}

// AC: MP-11.1
#[test]
fn the_fixed_scenes_are_those_of_the_real_r1() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/results/r1.json");
    let real = results::load(&std::fs::read_to_string(path).unwrap()).unwrap();
    let named: BTreeSet<_> = real
        .values
        .iter()
        .filter_map(|value| match value.conditions.as_ref()?.get("scene")? {
            ConditionValue::Text(scene) if scene != "walk-punch-starts" => Some(scene.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(named, BTreeSet::from(FIXED_SCENES));
}

// AC: MP-11.1
#[test]
fn a_side_has_a_name_and_a_title() {
    assert_eq!(BOTH.map(Side::name), ["P08", "P10"]);
    assert_eq!(BOTH.map(Side::title), ["P08, no learning", "P10, learned"]);
    assert_eq!(file_name("walk-flat"), "walk-flat.episode.msgpack");
}

// AC: MP-11.1
#[test]
fn another_commit_and_another_helper_pass() {
    for side in BOTH {
        let mut case = Case::of("walk-flat");
        edit(case.side(side).0, |header| {
            header.commit = "b".repeat(40);
            header.scene.helper = match header.scene.helper {
                Some(_) => None,
                None => panic!("the example has a helper"),
            };
        });
        case.check().unwrap();
    }
}

// AC: MP-11.1
#[test]
fn a_recording_with_other_physics_or_of_another_scene_is_refused() {
    for side in BOTH {
        let file = file_of(side, "walk-flat");
        assert_refused(
            "walk-flat",
            |case| edit(case.side(side).0, |h| h.physics.solver_iterations += 1),
            &[&file, "solver_iterations", "r1.json"],
        );
        assert_refused(
            "walk-flat",
            |case| {
                edit(case.side(side).0, |h| {
                    "walk-bumps-1".clone_into(&mut h.scene.name);
                });
            },
            &[&file, "`scene.name`", "walk-bumps-1", "walk-flat"],
        );
    }
}

/// A change of a header.
type Change<'a> = &'a dyn Fn(&mut Header);

// AC: MP-11.1
#[test]
fn two_recordings_that_differ_are_refused() {
    let shove = Shove {
        part: "chest".to_owned(),
        start_step: 3,
        steps: 2,
        force: [1.0, 0.0, 0.0],
    };
    let other_ground = |header: &mut Header| {
        let Ground::Bumpy { seed, .. } = &mut header.scene.ground else {
            panic!("the scene has bumps");
        };
        *seed += 1;
    };
    let changes: [(&str, Change<'_>); 5] = [
        ("`body`", &|h| h.body.parts[0].friction += 0.1),
        ("`clips`", &|h| h.clips[0].sha256 = "c".repeat(64)),
        ("`scene`", &|h| h.scene.shoves = Some(vec![shove.clone()])),
        ("`scene`", &other_ground),
        ("`scene`", &|h| h.scene.seed += 1),
    ];
    let files = BOTH.map(|side| file_of(side, "walk-bumps-1"));
    for (key, change) in changes {
        for side in BOTH {
            assert_refused(
                "walk-bumps-1",
                |case| edit(case.side(side).0, change),
                &[&files[0], &files[1], key],
            );
        }
    }
}

// AC: MP-11.1
#[test]
fn a_p10_of_another_policy_is_refused() {
    for other in [
        format!("policy {RUN}/{}", CHECKPOINT + 1.0),
        format!("policy {RUN}-2/{CHECKPOINT}"),
    ] {
        assert_refused(
            "walk-flat",
            |case| edit(&mut case.p10, |h| h.controller.clone_from(&other)),
            &[
                &file_of(Side::P10, "walk-flat"),
                "`controller`",
                &other,
                "r3.json",
                "`policy runs/synthetic/200`",
            ],
        );
    }
}

// AC: MP-11.1
#[test]
fn a_p08_of_another_setting_is_refused() {
    let file = file_of(Side::P08, "walk-flat");
    let mut other = best_setting();
    other[0].1 = ConditionValue::Number(0.7);
    let mut more = best_setting();
    more.push(("delay", ConditionValue::Number(1.0)));
    let fewer = &best_setting()[1..];
    for (conditions, says) in [
        (conditions_of(&other), "hip_height 0.7"),
        (conditions_of(&more), "delay 1"),
        (conditions_of(fewer), "hip_height 0.9"),
        (None, "missing"),
    ] {
        assert_refused(
            "walk-flat",
            |case| edit(&mut case.p08, |h| h.conditions = conditions),
            &[&file, "`conditions`", says, "r1.json"],
        );
    }
}

// AC: MP-11.1
#[test]
fn swapped_sides_are_refused() {
    assert_refused(
        "walk-flat",
        |case| std::mem::swap(&mut case.p08, &mut case.p10),
        &[&file_of(Side::P10, "walk-flat"), "`conditions`"],
    );
}

// AC: MP-11.1
#[test]
fn an_r3_that_does_not_name_its_policy_is_refused() {
    let level: Point<'_> = &[];
    assert_refused(
        "walk-flat",
        |case| remove(&mut case.files.r3, "level", level),
        &["r3.json", "`level`", "is missing"],
    );
    let run = conditions_of(&[("checkpoint", ConditionValue::Number(CHECKPOINT))]);
    assert_refused(
        "walk-flat",
        |case| find(&mut case.files.r3, "level", level).conditions = run,
        &["r3.json", "`level`", "`run`"],
    );
}
