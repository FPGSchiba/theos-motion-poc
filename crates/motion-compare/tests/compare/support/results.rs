//! Synthetic results files with the shapes of `docs/results/r1.json` to `r3.json` and of a
//! `look.json`. Nothing in them was measured: every number is made up.
//!
//! The values at the judged points pass every limit. The values of the same names at other points
//! would not, so a rule that reads a wrong point gives another verdict.
//!
//! The tests of `motion compare` include this file too, so it holds only what they also need.

use std::collections::BTreeMap;

use motion_compare::recordings::FIXED_SCENES;
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::{Measure, Results};

/// The run and the checkpoint of the synthetic policy.
pub const RUN: &str = "runs/synthetic";
pub const CHECKPOINT: f64 = 200.0;

/// The setting under which the synthetic R1 lists its scenes.
const BEST_STIFFNESS: f64 = 2000.0;

/// The results files of one comparison, to be changed by a test.
pub struct Files {
    pub r1: Results,
    pub r2: Results,
    pub r3: Results,
    pub look: Option<Results>,
}

impl Files {
    /// Files that pass every limit, with a judgement of the scenes.
    pub fn valid() -> Self {
        Self {
            r1: r1(),
            r2: r2(),
            r3: r3(),
            look: Some(look()),
        }
    }
}

/// R1: a sweep of two settings, and the fixed scenes under the better one.
fn r1() -> Results {
    let mut values = vec![
        measure("usable_settings", 1.0, "count", &[]),
        measure("best_helper_share", 60.0, "%", &[]),
    ];
    for stiffness in [1000.0, BEST_STIFFNESS] {
        let setting = setting(stiffness);
        // A broken setting of the sweep is not usable, and no reason to refuse the file.
        values.extend(episodes(&setting, 5.0, 1.0));
        values.extend(bad_values(&setting));
        values.extend(bad_strikes(&setting, "right_hand"));
    }
    let best = |scene| {
        let mut point = best_setting();
        point.push(("scene", text(scene)));
        point
    };
    for scene in FIXED_SCENES {
        values.extend(episodes(&best(scene), 1.0, 0.0));
        values.extend(bad_values(&best(scene)));
        values.extend(bad_strikes(&best(scene), "right_hand"));
    }
    let starts = best("walk-punch-starts");
    values.extend(episodes(&starts, 100.0, 0.0));
    values.extend(bad_strikes(&starts, "left_hand"));
    values.extend(strikes(&starts, "right_hand", [5.4, 7.6, 93.0]));
    file("R1", vec![0, 3, 8], values)
}

/// R2: one evaluation of 100 episodes, and the speeds.
fn r2() -> Results {
    let run = [
        ("run", text("runs/synthetic")),
        ("checkpoint", number(100.0)),
    ];
    let values = vec![
        measure("episodes", 100.0, "count", &run),
        measure("survived", 97.0, "count", &run),
        measure("falls", 3.0, "count", &run),
        measure("broken", 0.0, "count", &run),
        measure("eval_steps_per_second", 90_000.0, "steps/s", &run),
        measure("train_steps_per_second", 9_120.0, "steps/s", &run),
    ];
    file("R2", vec![70, 71, 3], values)
}

/// R3: the policy on every group and scene, and the best setting of R1 on generated shoves.
fn r3() -> Results {
    let mut values = vec![measure("r1_best_helper_share", 60.0, "%", &[])];
    let groups = ["bumps", "walks", "shoves", "generated-shoves"];
    for scenes in groups.into_iter().chain(FIXED_SCENES) {
        let point = [("controller", text("policy")), ("scenes", text(scenes))];
        values.extend(episodes(&point, 5.0, 0.0));
        values.extend(bad_values(&point));
    }
    let best = [
        ("controller", text("r1_best")),
        ("scenes", text("generated-shoves")),
    ];
    // The other controller is not judged, so its broken episode refuses nothing.
    values.extend(episodes(&best, 5.0, 1.0));
    values.extend(bad_values(&best));
    let run = [("run", text(RUN)), ("checkpoint", number(CHECKPOINT))];
    values.push(measure("level", 10.0, "1", &run));
    values.push(measure("helper_factor", 0.2, "1", &run));

    let mut results = file("R3", vec![8, 0, 90], values);
    for (name, scenes, value) in [
        ("helper_share", "bumps", 22.4),
        ("joint_error", "walks", 2.3),
        ("foot_sliding", "walks", 14.0),
        ("falls", "shoves", 0.0),
        // One fall in 19.7 minutes.
        ("falls", "generated-shoves", 1.0),
        ("measured_time", "generated-shoves", 1182.0),
        ("falls_per_minute", "generated-shoves", 60.0 / 1182.0),
    ] {
        let point = [("controller", "policy"), ("scenes", scenes)];
        let point = point.map(|(condition, value)| (condition, text(value)));
        let judged = results
            .values
            .iter_mut()
            .find(|measure| measure.name == name && measure.conditions == conditions_of(&point));
        judged.unwrap().value = value;
    }
    results
}

/// A judgement, made up: P10 in every scene and over all.
fn look() -> Results {
    let mut values: Vec<Measure> = FIXED_SCENES
        .iter()
        .map(|scene| {
            let point = [
                ("scene", text(scene)),
                ("answer", text("P10")),
                ("p08_sha256", text(&"8".repeat(64))),
                ("p10_sha256", text(&"a".repeat(64))),
            ];
            measure("prefers_p10", 1.0, "1", &point)
        })
        .collect();
    values.push(measure("prefers_p10", 1.0, "1", &[("answer", text("P10"))]));
    let mut results = file("R3", vec![0, 1], values);
    results.command = "synthetic, not a judgement: motion compare look".to_owned();
    results.commit = "4".repeat(40);
    results
}

/// The setting under which the synthetic R1 lists its scenes.
pub fn best_setting() -> Vec<(&'static str, ConditionValue)> {
    setting(BEST_STIFFNESS)
}

/// The five settings of a point of the sweep.
fn setting(stiffness: f64) -> Vec<(&'static str, ConditionValue)> {
    vec![
        ("hip_height", number(0.9)),
        ("stiffness", number(stiffness)),
        ("max_up_force", number(450.0)),
        ("max_side_force", number(400.0)),
        ("max_upright_torque", number(400.0)),
    ]
}

/// The conditions of a value.
pub type Given<'a> = &'a [(&'a str, ConditionValue)];

fn episodes(point: Given<'_>, count: f64, broken: f64) -> Vec<Measure> {
    vec![
        measure("episodes", count, "count", point),
        measure("broken_episodes", broken, "count", point),
        measure("measured_time", count * 30.0, "s", point),
    ]
}

/// The values of a point that no rule may read: each breaks its limit.
fn bad_values(point: Given<'_>) -> Vec<Measure> {
    vec![
        measure("falls", 4.0, "count", point),
        measure("falls_per_minute", 2.0, "1/min", point),
        measure("helper_share", 95.0, "%", point),
        measure("helper_side_share", 40.0, "%", point),
        measure("foot_sliding", 900.0, "mm per footstep", point),
        measure("joint_error", 17.0, "cm", point),
    ]
}

fn bad_strikes(point: Given<'_>, part: &str) -> Vec<Measure> {
    strikes(point, part, [40.0, 50.0, 10.0])
}

/// The spread of the peak speed, that of the change of momentum, and the peak speed's share.
fn strikes(point: Given<'_>, part: &str, numbers: [f64; 3]) -> Vec<Measure> {
    let mut point = point.to_vec();
    point.push(("part", text(part)));
    let [spread, momentum, share] = numbers;
    vec![
        measure("peak_limb_speed_spread", spread, "%", &point),
        measure("momentum_change_spread", momentum, "%", &point),
        measure("peak_limb_speed_share", share, "%", &point),
    ]
}

fn measure(name: &str, value: f64, unit: &str, point: Given<'_>) -> Measure {
    Measure {
        name: name.to_owned(),
        value,
        unit: unit.to_owned(),
        conditions: conditions_of(point),
    }
}

/// None for a value without conditions.
pub fn conditions_of(point: Given<'_>) -> Option<Conditions> {
    let map: BTreeMap<_, _> = point
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect();
    (!map.is_empty()).then(|| Conditions::new(map))
}

pub fn text(value: &str) -> ConditionValue {
    ConditionValue::Text(value.to_owned())
}

fn number(value: f64) -> ConditionValue {
    ConditionValue::Number(value)
}

/// A file with these values. The command and the commit are its own, so that two files cannot be
/// taken for each other. The rest is that of the example of the contract.
fn file(question: &str, seeds: Vec<u64>, values: Vec<Measure>) -> Results {
    let example = include_str!("../../../../../docs/contracts/examples/sweep.results.json");
    let example = example.replace("\"R1\"", &format!("\"{question}\""));
    let mut results = motion_formats::results::load(&example).unwrap();
    results.command = format!("synthetic, not a measurement: motion eval {question}");
    results.commit = question[1..].repeat(40);
    results.seeds = seeds;
    results.values = values;
    results
}
