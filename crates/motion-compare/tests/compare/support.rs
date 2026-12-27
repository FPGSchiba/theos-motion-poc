//! Synthetic results files with the shapes of `docs/results/r1.json` to `r3.json` and of a
//! `look.json`. Nothing in them was measured: every number is made up.
//!
//! The values at the judged points pass every limit. The values of the same names at other points
//! would not, so a rule that reads a wrong point gives another verdict.

use std::collections::BTreeMap;

use motion_compare::{CompareError, Inputs, Sides, Source};
use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::{Measure, Results};

const SCENES: [&str; 10] = [
    "walk-flat",
    "walk-bumps-1",
    "walk-bumps-2",
    "walk-bumps-3",
    "walk-bumps-4",
    "walk-bumps-5",
    "walk-shoves-1",
    "walk-shoves-2",
    "walk-shoves-3",
    "walk-punch",
];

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

    /// The inputs these files make, or why they are refused.
    pub fn inputs(self) -> Result<Inputs, CompareError> {
        let sides = Sides::new(source("r1.json", self.r1), source("r3.json", self.r3))?;
        let look = self.look.map(|results| source("look.json", results));
        Inputs::new(sides, source("r2.json", self.r2), look)
    }
}

/// Results as if read from `file`. The hash is made up.
pub fn source(file: &str, results: Results) -> Source {
    Source {
        file: file.to_owned(),
        sha256: "0".repeat(64),
        results,
    }
}

/// The text conditions that name a value in a test.
pub type Point<'a> = &'a [(&'a str, &'a str)];

/// Sets the value `name` at `point`.
pub fn set(results: &mut Results, name: &str, point: Point<'_>, value: f64) {
    find(results, name, point).value = value;
}

/// Removes the value `name` at `point`.
pub fn remove(results: &mut Results, name: &str, point: Point<'_>) {
    let gone = find(results, name, point).clone();
    results.values.retain(|measure| *measure != gone);
}

/// Adds the value `name` at `point` once more, with one condition besides, so that the file stays
/// valid.
pub fn double(results: &mut Results, name: &str, point: Point<'_>) {
    let mut again = find(results, name, point).clone();
    set_condition(&mut again, "again", text("yes"));
    results.values.push(again);
}

/// Sets one condition of a value.
pub fn set_condition(measure: &mut Measure, condition: &str, value: ConditionValue) {
    let mut map: BTreeMap<_, _> = measure
        .conditions
        .iter()
        .flatten()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    map.insert(condition.to_owned(), value);
    measure.conditions = Some(Conditions::new(map));
}

/// The only value `name` at `point`. A `scene` that the point does not name must be missing, which
/// tells the overall preference from those of the scenes.
pub fn find<'a>(results: &'a mut Results, name: &str, point: Point<'_>) -> &'a mut Measure {
    let names_scene = point.iter().any(|(condition, _)| *condition == "scene");
    let mut found: Vec<_> = results
        .values
        .iter_mut()
        .filter(|measure| {
            let conditions = measure.conditions.as_ref();
            let has = |condition: &str| conditions.and_then(|all| all.get(condition));
            measure.name == name
                && (names_scene || has("scene").is_none())
                && point
                    .iter()
                    .all(|(condition, value)| has(condition) == Some(&text(value)))
        })
        .collect();
    assert_eq!(found.len(), 1, "`{name}` at {point:?} in a synthetic file");
    found.remove(0)
}

/// R1: a sweep of two settings, and the fixed scenes under the better one.
fn r1() -> Results {
    let mut values = vec![
        measure("usable_settings", 1.0, "count", &[]),
        measure("best_helper_share", 60.0, "%", &[]),
    ];
    for stiffness in [1000.0, BEST_STIFFNESS] {
        let setting = [("stiffness", number(stiffness))];
        // A broken setting of the sweep is not usable, and no reason to refuse the file.
        values.extend(episodes(&setting, 5.0, 1.0));
        values.extend(bad_values(&setting));
        values.extend(bad_strikes(&setting, "right_hand"));
    }
    let best = |scene| {
        [
            ("stiffness", number(BEST_STIFFNESS)),
            ("scene", text(scene)),
        ]
    };
    for scene in SCENES {
        values.extend(episodes(&best(scene), 1.0, 0.0));
        values.extend(bad_values(&best(scene)));
        values.extend(bad_strikes(&best(scene), "right_hand"));
    }
    let starts = best("walk-punch-starts");
    values.extend(episodes(&starts, 100.0, 0.0));
    values.extend(bad_strikes(&starts, "left_hand"));
    values.extend(strikes(&starts, "right_hand", [5.0, 8.0, 90.0]));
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
        measure("train_steps_per_second", 9_000.0, "steps/s", &run),
    ];
    file("R2", vec![70, 71, 3], values)
}

/// R3: the policy on every group and scene, and the best setting of R1 on generated shoves.
fn r3() -> Results {
    let mut values = vec![measure("r1_best_helper_share", 60.0, "%", &[])];
    let groups = ["bumps", "walks", "shoves", "generated-shoves"];
    for scenes in groups.into_iter().chain(SCENES) {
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
    let run = [
        ("run", text("runs/synthetic")),
        ("checkpoint", number(200.0)),
    ];
    values.push(measure("level", 10.0, "1", &run));
    values.push(measure("helper_factor", 0.2, "1", &run));

    let mut results = file("R3", vec![8, 0, 90], values);
    for (name, scenes, value) in [
        ("helper_share", "bumps", 20.0),
        ("joint_error", "walks", 2.0),
        ("foot_sliding", "walks", 15.0),
        ("falls", "shoves", 0.0),
        ("falls_per_minute", "generated-shoves", 0.05),
    ] {
        let point = [("controller", "policy"), ("scenes", scenes)];
        set(&mut results, name, &point, value);
    }
    results
}

/// A judgement, made up: P10 in every scene and over all.
fn look() -> Results {
    let mut values: Vec<Measure> = SCENES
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
    file("R3", vec![0, 1], values)
}

type Given<'a> = &'a [(&'a str, ConditionValue)];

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
    let map: BTreeMap<_, _> = point
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect();
    Measure {
        name: name.to_owned(),
        value,
        unit: unit.to_owned(),
        conditions: (!map.is_empty()).then(|| Conditions::new(map)),
    }
}

fn text(value: &str) -> ConditionValue {
    ConditionValue::Text(value.to_owned())
}

fn number(value: f64) -> ConditionValue {
    ConditionValue::Number(value)
}

/// A file with these values. The rest is that of the example of the contract, whose command says
/// that it is synthetic.
fn file(question: &str, seeds: Vec<u64>, values: Vec<Measure>) -> Results {
    let example = include_str!("../../../../docs/contracts/examples/sweep.results.json");
    let example = example.replace("\"R1\"", &format!("\"{question}\""));
    let mut results = motion_formats::results::load(&example).unwrap();
    results.seeds = seeds;
    results.values = values;
    results
}
