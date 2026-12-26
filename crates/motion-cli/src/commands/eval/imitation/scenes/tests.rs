//! Tests of the scenes, on the real plan and scenes with the synthetic clips of the fixtures.

use motion_drive::clips::sha256_hex;
use motion_drive::sweep::Plan;

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const CONFIG: &str = include_str!("../../../../../tests/fixtures/imitation-run/config.toml");
const FIXED: [&str; 10] = [
    "walk-bumps-1",
    "walk-bumps-2",
    "walk-bumps-3",
    "walk-bumps-4",
    "walk-bumps-5",
    "walk-flat",
    "walk-shoves-1",
    "walk-shoves-2",
    "walk-shoves-3",
    "walk-punch",
];
/// A best setting unlike the helper of any scene or level.
const BEST: Setting = Setting {
    hip_height: 0.9,
    stiffness: 2000.0,
    damping: 200.0,
    max_up_force: 450.0,
    max_side_force: 350.0,
    max_upright_torque: 300.0,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The settings of the fixture's run, whose data folder is that of the synthetic clips.
fn settings() -> Result<Settings, Box<dyn std::error::Error>> {
    let mut settings = Settings::from_training_config(CONFIG)?;
    settings.data = "crates/motion-cli/tests/fixtures/imitation-data".to_owned();
    Ok(settings)
}

fn plan() -> Result<Plan, Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(root().join("scenes/r1.sweep.ron"))?;
    Ok(Plan::parse(&text)?)
}

fn load(plan: &Plan, settings: &Settings) -> anyhow::Result<Scenes> {
    let files = Files::load(settings, &root())?;
    Scenes::load(plan, &root(), settings, &files, 60)
}

fn names(stages: &[Stage]) -> Vec<&str> {
    stages.iter().map(|s| s.scene.name.as_str()).collect()
}

fn without_helper(stage: &Stage) -> Scene {
    with_helper(stage, None).scene
}

// AC: MP-10.3
#[test]
fn the_groups_are_those_of_the_spec_in_its_order() -> TestResult {
    let scenes = load(&plan()?, &settings()?)?;
    assert_eq!(names(&scenes.fixed), FIXED);
    assert_eq!(scenes.generated.len(), 40);
    let groups: Vec<(&str, &[String])> = scenes.groups.iter().collect();
    let order: Vec<&str> = groups.iter().map(|(name, _)| *name).collect();
    let four = ["bumps", "walks", "shoves", "generated-shoves"];
    assert_eq!(order, [four.as_slice(), FIXED.as_slice()].concat());
    assert_eq!(groups[0].1, &FIXED[..5]);
    assert_eq!(groups[1].1, &FIXED[..9]);
    assert_eq!(groups[2].1, &FIXED[6..9]);
    assert_eq!(groups[3].1, names(&scenes.generated));
    for (name, members) in &groups[4..] {
        assert_eq!(*members, [(*name).to_owned()]);
    }
    Ok(())
}

// AC: MP-10.3
#[test]
fn the_policy_plays_every_scene_and_only_the_helper_is_changed() -> TestResult {
    let scenes = load(&plan()?, &settings()?)?;
    let helper = settings()?.helper;
    let jobs = scenes.jobs(Some(helper), &BEST);
    assert_eq!(jobs.len(), 90);
    let originals = scenes.fixed.iter().chain(&scenes.generated);
    for (job, original) in jobs.iter().zip(originals) {
        assert_eq!(job.controller, Controller::Policy);
        assert_eq!(job.stage.scene.helper, Some(helper));
        assert_ne!(original.scene.helper, Some(helper));
        assert_eq!(without_helper(&job.stage), without_helper(original));
        assert_eq!(job.stage.body, original.body);
    }
    Ok(())
}

// AC: MP-10.3
#[test]
fn both_controllers_play_the_same_generated_scenes() -> TestResult {
    let scenes = load(&plan()?, &settings()?)?;
    let jobs = scenes.jobs(Some(settings()?.helper), &BEST);
    let (policy, r1_best) = (&jobs[10..50], &jobs[50..]);
    assert_eq!(r1_best.len(), 40);
    for ((ours, theirs), scene) in policy.iter().zip(r1_best).zip(&scenes.generated) {
        assert_eq!(theirs.controller, Controller::R1Best);
        assert_eq!(without_helper(&ours.stage), without_helper(&theirs.stage));
        assert_eq!(ours.stage.body, theirs.stage.body);
        let own = scene.scene.helper.ok_or("a helper")?;
        assert_eq!(theirs.stage.scene.helper, Some(BEST.helper(&own)));
    }
    Ok(())
}

// AC: MP-10.3
#[test]
fn without_help_at_the_level_the_policy_has_no_helper() -> TestResult {
    let scenes = load(&plan()?, &settings()?)?;
    let jobs = scenes.jobs(None, &BEST);
    let has_helper = |job: &Job| job.stage.scene.helper.is_some();
    assert!(!jobs[..50].iter().any(has_helper));
    assert!(jobs[50..].iter().all(has_helper));
    Ok(())
}

// AC: MP-10.3
#[test]
fn the_seeds_are_those_of_all_scenes_each_once() -> TestResult {
    let scenes = load(&plan()?, &settings()?)?;
    let seeds = scenes.seeds();
    assert!(seeds.is_sorted_by(|a, b| a < b), "{seeds:?}");
    // Nine walks and the punch have the seeds 0 to 8: `walk-flat` and `walk-punch` share 0.
    assert_eq!(seeds.len(), 9 + 40);
    assert_eq!(seeds[..9], [0, 1, 2, 3, 4, 5, 6, 7, 8]);
    Ok(())
}

// AC: MP-10.3
#[test]
fn a_scene_with_the_name_of_a_group_is_refused() -> TestResult {
    let scenes = load(&plan()?, &settings()?)?;
    let (grid, others, punch) = (&scenes.fixed[..5], &scenes.fixed[5..9], &scenes.fixed[9]);
    assert_eq!(
        groups(grid, others, punch, &scenes.generated)?,
        scenes.groups
    );
    for name in ["walks", "Generated-Shoves"] {
        let mut grid = grid.to_vec();
        name.clone_into(&mut grid[0].scene.name);
        let error = groups(&grid, others, punch, &scenes.generated).expect_err("a group");
        assert!(format!("{error:#}").contains("the name of the group"));
    }
    Ok(())
}

// AC: MP-10.3
#[test]
fn a_walk_or_a_body_that_is_not_the_runs_is_refused() -> TestResult {
    let settings = settings()?;
    let files = Files::load(&settings, &root())?;
    let other_clip = Settings {
        clip_sha256: "0".repeat(64),
        ..settings.clone()
    };
    let error = Scenes::load(&plan()?, &root(), &other_clip, &files, 60).expect_err("a clip");
    let text = format!("{error:#}");
    assert!(text.contains(&settings.clip_sha256), "{text}");
    assert!(text.contains(&other_clip.clip_sha256), "{text}");
    // A run on another clip: its file is as its own hash says, but the scenes have the walk.
    let punch = "clips/cross_right.clip.json";
    let other_name = Settings {
        clip: punch.to_owned(),
        clip_sha256: sha256_hex(&std::fs::read(root().join(&settings.data).join(punch))?),
        ..settings.clone()
    };
    let error = Scenes::load(&plan()?, &root(), &other_name, &files, 60).expect_err("a clip");
    let text = format!("{error:#}");
    assert!(text.contains(&settings.clip_sha256), "{text}");
    assert!(text.contains(&other_name.clip_sha256), "{text}");
    let mut other_body = files;
    other_body.body.parts[0].mass *= 2.0;
    let error = Scenes::load(&plan()?, &root(), &settings, &other_body, 60).expect_err("body");
    assert!(format!("{error:#}").contains("not the one of the run"));
    Ok(())
}

// AC: MP-10.3
#[test]
fn a_plan_without_the_base_of_the_generated_scenes_is_refused() -> TestResult {
    let mut plan = plan()?;
    plan.other_scenes.retain(|file| !file.contains(BASE));
    let error = load(&plan, &settings()?).expect_err("no base");
    assert!(format!("{error:#}").contains(BASE), "{error:#}");
    Ok(())
}
