//! What a whole evaluation must have written: the results file, the recordings, and that both say
//! the same.

use std::collections::BTreeSet;
use std::fs;
use std::io::BufReader;

use motion_drive::sweep::{Plan, best_of_results};
use motion_formats::body;
use motion_formats::conditions::ConditionValue;
use motion_formats::episode::EpisodeReader;
use motion_formats::results::{Measure, Results};
use motion_formats::scene::Scene;
use motion_tasks::imitation::reward::TERMS;
use motion_tasks::imitation::settings::Settings;

use crate::repo::{Repo, group, number, single, succeeded, text};
use crate::{FIXED, TestResult};

/// What P07 always computes for a group that was measured.
const ALWAYS: [&str; 11] = [
    "episodes",
    "broken_episodes",
    "falls",
    "measured_time",
    "falls_per_minute",
    "helper_share",
    "helper_side_share",
    "footsteps",
    "compared_time",
    "joint_error",
    "pelvis_drift",
];

/// The single values at the end of the file.
const SINGLE: [&str; 7] = [
    "r1_best_helper_share",
    "level",
    "helper_factor",
    "level_passed",
    "train_steps_per_second",
    "train_collect_steps_per_second",
    "train_env_steps",
];

/// The names, parts, bits and units of `values`, without the other conditions.
pub fn bits(values: &[&Measure]) -> Vec<(String, Option<String>, u64, String)> {
    let of = |m: &&Measure| {
        let part = text(m, "part").map(str::to_owned);
        (m.name.clone(), part, m.value.to_bits(), m.unit.clone())
    };
    values.iter().map(of).collect()
}

/// Checks `results` and the recordings in `runs/rec`, both of the fixture's run in `repo`.
pub fn check(results: &Results, repo: &Repo) -> TestResult {
    assert_groups(results);
    assert_values_of_groups(results);
    assert_single_values(results, &repo.results("docs/results/r1.json")?);
    assert_only_the_policy_differs(results, repo)?;
    assert_seeds(results, repo)?;
    assert_recordings(repo)?;
    assert_measured_the_same(results, repo)
}

/// The groups are those of §5.8, in its order, with their numbers of episodes.
fn assert_groups(results: &Results) {
    let mut found: Vec<(&str, &str)> = results
        .values
        .iter()
        .filter_map(|m| Some((text(m, "controller")?, text(m, "scenes")?)))
        .collect();
    found.dedup();
    let groups = [
        ("bumps", 5.0),
        ("walks", 9.0),
        ("shoves", 3.0),
        ("generated-shoves", 40.0),
    ];
    let named = groups.into_iter().chain(FIXED.map(|name| (name, 1.0)));
    let expected: Vec<(&str, &str, f64)> = named
        .map(|(scenes, episodes)| ("policy", scenes, episodes))
        .chain([("r1_best", "generated-shoves", 40.0)])
        .collect();
    let order: Vec<(&str, &str)> = expected.iter().map(|(c, s, _)| (*c, *s)).collect();
    assert_eq!(found, order);
    for (controller, scenes, episodes) in expected {
        let values = group(results, controller, scenes);
        let count = number(&values, "episodes");
        assert_eq!(count, Some(episodes), "{controller} {scenes}");
    }
}

/// Every group has everything P07 computes, with no condition but those of Decision 10.
fn assert_values_of_groups(results: &Results) {
    let of_groups = results.values.len() - SINGLE.len();
    for measure in &results.values[..of_groups] {
        let conditions = measure.conditions.iter().flat_map(|c| c.iter());
        let names: BTreeSet<&str> = conditions.map(|(name, _)| name.as_str()).collect();
        let mut expected = BTreeSet::from(["controller", "scenes"]);
        expected.extend(text(measure, "part").map(|_| "part"));
        assert_eq!(names, expected, "{}", measure.name);
    }
    for (controller, scenes) in [("r1_best", "generated-shoves")]
        .into_iter()
        .chain(["bumps", "walks", "shoves", "generated-shoves"].map(|s| ("policy", s)))
        .chain(FIXED.map(|s| ("policy", s)))
    {
        let values = group(results, controller, scenes);
        for name in ALWAYS {
            let found = number(&values, name);
            assert!(found.is_some(), "{controller} {scenes} has no {name}");
        }
        // The slide is per footstep, so without one there is none.
        let steps = number(&values, "footsteps").is_some_and(|n| n > 0.0);
        let slides = number(&values, "foot_sliding").is_some();
        assert_eq!(steps, slides, "{controller} {scenes}");
        let strikers: Vec<&str> = values
            .iter()
            .filter(|m| m.name == "strikes")
            .filter_map(|m| text(m, "part"))
            .collect();
        assert_eq!(strikers, ["left_hand", "right_hand"], "{scenes}");
    }
}

/// The values of the checkpoint 4, whose level 2 has the whole helper, come last.
fn assert_single_values(results: &Results, r1: &Results) {
    let of_groups = results.values.len() - SINGLE.len();
    let last: Vec<&str> = results.values[of_groups..]
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(last, SINGLE);
    let share = single(results, "r1_best_helper_share");
    let copied = single(r1, "best_helper_share");
    assert_eq!(share.value.to_bits(), copied.value.to_bits());
    assert_eq!(share.unit, copied.unit);
    for (name, value) in [
        ("level", 2.0),
        ("helper_factor", 1.0),
        ("level_passed", 1.0),
    ] {
        let measure = single(results, name);
        assert!((measure.value - value).abs() < 1e-12, "{name}");
        assert_eq!(text(measure, "checkpoint_rule"), Some("newest passed"));
        assert_eq!(text(measure, "run"), Some("runs/imitation"));
        let checkpoint = measure
            .conditions
            .as_ref()
            .and_then(|c| c.get("checkpoint"));
        assert_eq!(checkpoint, Some(&ConditionValue::Number(4.0)));
    }
}

/// The level leaves the whole helper, which is the best setting of R1: so what tells the values of
/// the two controllers on the same scenes apart is the policy alone.
fn assert_only_the_policy_differs(results: &Results, repo: &Repo) -> TestResult {
    let plan = Plan::parse(&fs::read_to_string(repo.path("scenes/r1.sweep.ron"))?)?;
    let best = best_of_results(&repo.results("docs/results/r1.json")?, &plan)?;
    let config = fs::read_to_string(repo.path("runs/imitation/config.toml"))?;
    let settings = Settings::from_training_config(&config)?;
    let own = repo.scene("walk-shoves-1")?.helper.ok_or("a helper")?;
    assert_eq!(best.setting.helper(&own), settings.helper);
    let of = |controller| bits(&group(results, controller, "generated-shoves"));
    assert_ne!(of("policy"), of("r1_best"));
    Ok(())
}

/// The seeds are those of the ten scenes and 40 more.
fn assert_seeds(results: &Results, repo: &Repo) -> TestResult {
    assert!(results.seeds.is_sorted_by(|a, b| a < b));
    let mut fixed = BTreeSet::new();
    for name in FIXED {
        fixed.insert(repo.scene(name)?.seed);
    }
    assert!(fixed.iter().all(|seed| results.seeds.contains(seed)));
    assert_eq!(results.seeds.len(), fixed.len() + 40);
    Ok(())
}

/// Ten episodes named after the fixed scenes, on the plain body, with the helper of the level.
fn assert_recordings(repo: &Repo) -> TestResult {
    let mut names: Vec<String> = fs::read_dir(repo.path("runs/rec"))?
        .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<Result<_, _>>()?;
    names.sort();
    let mut expected = FIXED.map(|name| format!("{name}.episode.msgpack"));
    expected.sort();
    assert_eq!(names, expected);
    let plain = body::load(&fs::read_to_string(repo.path("bodies/human.body.ron"))?)?;
    let config = fs::read_to_string(repo.path("runs/imitation/config.toml"))?;
    let settings = Settings::from_training_config(&config)?;
    for name in FIXED {
        let file = fs::File::open(repo.path(&format!("runs/rec/{name}.episode.msgpack")))?;
        let mut reader = EpisodeReader::new(BufReader::new(file))?;
        let header = reader.header().clone();
        assert_eq!(header.body, plain, "{name}");
        // The whole helper of the settings: the level's factor is 1.
        let expected = Scene {
            helper: Some(settings.helper),
            ..repo.scene(name)?
        };
        assert_eq!(header.scene, expected, "{name}");
        assert_eq!(header.controller, "policy runs/imitation/4");
        assert_eq!(header.clips[0].sha256, settings.clip_sha256);
        assert!(header.rewards.iter().eq(TERMS.iter().map(|t| t.name)));
        let conditions = header.conditions.ok_or("conditions")?;
        for (condition, value) in [("level", 2.0), ("helper_factor", 1.0)] {
            let found = conditions.get(condition);
            assert_eq!(found, Some(&ConditionValue::Number(value)), "{name}");
        }
        assert_eq!(conditions.iter().count(), 2);
        let steps = reader.by_ref().collect::<Result<Vec<_>, _>>()?;
        assert!(steps.iter().all(|s| s.rewards.len() == TERMS.len()));
        reader.end().ok_or("no end record")?;
    }
    Ok(())
}

/// `motion measure` on the recordings gives the values of each fixed scene, bit for bit.
fn assert_measured_the_same(results: &Results, repo: &Repo) -> TestResult {
    let files = FIXED.map(|name| format!("scenes/{name}.scene.ron"));
    let mut args = vec!["measure"];
    args.extend(files.iter().map(String::as_str));
    args.extend(["--episodes", "runs/rec", "--out", "measured.json"]);
    succeeded(&repo.motion(&args)?);
    let measured = repo.results("measured.json")?;
    for name in FIXED {
        let is_of = |m: &&Measure| text(m, "scene") == Some(name);
        let again: Vec<&Measure> = measured.values.iter().filter(is_of).collect();
        let ours = group(results, "policy", name);
        assert!(ours.len() >= ALWAYS.len(), "{name}");
        assert_eq!(bits(&ours), bits(&again), "{name}");
    }
    Ok(())
}
