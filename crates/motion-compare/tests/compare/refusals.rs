//! Files that are refused, each with a message that names the file and the value or key.

use motion_compare::judge;
use motion_formats::conditions::ConditionValue;
use motion_formats::results::{Physics, Question, Results};

use crate::support::{Files, Point, double, find, remove, set, set_condition};

const STARTS: Point<'_> = &[("scene", "walk-punch-starts")];
const PUNCHES: Point<'_> = &[("scene", "walk-punch-starts"), ("part", "right_hand")];
const BUMPS: Point<'_> = &[("controller", "policy"), ("scenes", "bumps")];
const WALKS: Point<'_> = &[("controller", "policy"), ("scenes", "walks")];
const SHOVES: Point<'_> = &[("controller", "policy"), ("scenes", "shoves")];
const GENERATED: Point<'_> = &[("controller", "policy"), ("scenes", "generated-shoves")];

/// A change of the value of a name at a point.
type Change = fn(&mut Results, &str, Point<'_>);

/// Every value that is read, with the file it is in.
const VALUES_READ: [(&str, &str, Point<'_>); 21] = [
    ("r1.json", "usable_settings", &[]),
    ("r1.json", "best_helper_share", &[]),
    ("r1.json", "broken_episodes", STARTS),
    ("r1.json", "peak_limb_speed_spread", PUNCHES),
    ("r1.json", "peak_limb_speed_share", PUNCHES),
    ("r1.json", "momentum_change_spread", PUNCHES),
    ("r2.json", "episodes", &[]),
    ("r2.json", "broken", &[]),
    ("r2.json", "survived", &[]),
    ("r2.json", "train_steps_per_second", &[]),
    ("r3.json", "r1_best_helper_share", &[]),
    ("r3.json", "broken_episodes", BUMPS),
    ("r3.json", "broken_episodes", WALKS),
    ("r3.json", "broken_episodes", SHOVES),
    ("r3.json", "broken_episodes", GENERATED),
    ("r3.json", "helper_share", BUMPS),
    ("r3.json", "falls_per_minute", GENERATED),
    ("r3.json", "falls", SHOVES),
    ("r3.json", "joint_error", WALKS),
    ("r3.json", "foot_sliding", WALKS),
    ("look.json", "prefers_p10", &[]),
];

fn results_of<'a>(files: &'a mut Files, file: &str) -> &'a mut Results {
    match file {
        "r1.json" => &mut files.r1,
        "r2.json" => &mut files.r2,
        "r3.json" => &mut files.r3,
        "look.json" => files.look.as_mut().unwrap(),
        other => panic!("no synthetic file `{other}`"),
    }
}

/// Asserts that the changed files are refused, with every one of `words` in the message.
fn assert_refused(change: impl FnOnce(&mut Files), words: &[&str]) {
    let mut files = Files::valid();
    change(&mut files);
    let message = match files.inputs().and_then(|inputs| judge(&inputs)) {
        Ok(_) => panic!("nothing was refused; expected {words:?}"),
        Err(error) => error.to_string(),
    };
    for word in words {
        assert!(message.contains(word), "`{word}` is not in: {message}");
    }
}

// AC: MP-11.1
#[test]
fn a_missing_or_doubled_value_is_refused() {
    let changes: [(Change, &str); 2] = [(remove, "is missing"), (double, "more than once")];
    for (change, says) in changes {
        for (file, name, point) in VALUES_READ {
            let quoted = format!("`{name}`");
            let mut words = vec![file, &quoted, says];
            words.extend(point.iter().map(|(_, value)| *value));
            assert_refused(|files| change(results_of(files, file), name, point), &words);
        }
    }
}

// AC: MP-11.1
#[test]
fn a_number_where_a_text_is_asked_is_another_point() {
    assert_refused(
        |files| {
            let share = find(&mut files.r3, "helper_share", BUMPS);
            set_condition(share, "scenes", ConditionValue::Number(5.0));
        },
        &["r3.json", "`helper_share`", "bumps", "is missing"],
    );
}

// AC: MP-11.1
#[test]
fn a_file_of_another_question_is_refused() {
    for (file, needed) in [
        ("r1.json", "R1"),
        ("r2.json", "R2"),
        ("r3.json", "R3"),
        ("look.json", "R3"),
    ] {
        assert_refused(
            |files| results_of(files, file).question = Some(Question::R4),
            &[file, "`question`", "R4", needed],
        );
        assert_refused(
            |files| results_of(files, file).question = None,
            &[file, "`question`", needed],
        );
    }
}

// AC: MP-11.1
#[test]
fn a_file_with_other_physics_is_refused() {
    for file in ["r2.json", "r3.json", "look.json"] {
        assert_refused(
            |files| {
                let Physics::Rapier(settings) = &mut results_of(files, file).physics else {
                    panic!("the synthetic files have physics settings");
                };
                settings.solver_iterations += 1;
                settings.warmstart_joints = !settings.warmstart_joints;
            },
            &[file, "r1.json", "solver_iterations", "warmstart_joints"],
        );
    }
}

// AC: MP-11.1
#[test]
fn a_file_without_physics_is_refused() {
    for file in ["r1.json", "r2.json", "r3.json", "look.json"] {
        assert_refused(
            |files| {
                results_of(files, file).physics = Physics::NotUsed {
                    reason: "synthetic".to_owned(),
                };
            },
            &[file, "`physics`"],
        );
    }
}

// AC: MP-11.1
#[test]
fn an_r3_measured_against_another_r1_is_refused() {
    let other = 60.0_f64.next_up();
    assert_refused(
        |files| set(&mut files.r3, "r1_best_helper_share", &[], other),
        &[
            "r3.json",
            "`r1_best_helper_share`",
            &other.to_string(),
            "r1.json",
            "`best_helper_share`",
        ],
    );
}

// AC: MP-11.1
#[test]
fn a_broken_episode_in_a_judged_group_is_refused() {
    let groups: [(&str, &str, Point<'_>, &str); 6] = [
        ("r1.json", "broken_episodes", STARTS, "`walk-punch-starts`"),
        ("r3.json", "broken_episodes", BUMPS, "`bumps`"),
        ("r3.json", "broken_episodes", WALKS, "`walks`"),
        ("r3.json", "broken_episodes", SHOVES, "`shoves`"),
        (
            "r3.json",
            "broken_episodes",
            GENERATED,
            "`generated-shoves`",
        ),
        ("r2.json", "broken", &[], ""),
    ];
    for (file, name, point, group) in groups {
        assert_refused(
            |files| set(results_of(files, file), name, point, 1.0),
            &[file, &format!("`{name}`"), group, "is 1"],
        );
    }
}

// AC: MP-11.1
#[test]
fn an_r2_of_another_number_of_episodes_is_refused() {
    for episodes in [99.0, 101.0] {
        assert_refused(
            |files| set(&mut files.r2, "episodes", &[], episodes),
            &["r2.json", "`episodes`", &format!("is {episodes}"), "100"],
        );
    }
}

// AC: MP-11.1
#[test]
fn an_r1_without_a_usable_setting_leaves_r3_without_a_limit() {
    let words = [
        "r1.json",
        "`usable_settings`",
        "no limit",
        "helper share of R3",
    ];
    assert_refused(
        |files| set(&mut files.r1, "usable_settings", &[], 0.0),
        &words,
    );
    // Such a sweep has no best share and no fixed scenes either.
    assert_refused(
        |files| {
            set(&mut files.r1, "usable_settings", &[], 0.0);
            remove(&mut files.r1, "best_helper_share", &[]);
            remove(&mut files.r1, "peak_limb_speed_spread", PUNCHES);
        },
        &words,
    );
}
