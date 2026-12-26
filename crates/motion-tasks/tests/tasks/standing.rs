//! The standing environment through `motion_env::Environment` (spec §5.2–§5.4).

use std::path::{Path, PathBuf};

use motion_env::{Environment, Outcome, conformance};
use motion_formats::body::{self, Body};
use motion_formats::ground::Ground;
use motion_formats::scene::Pose;
use motion_sim::NO_HELPER;
use motion_tasks::standing::settings::Settings;
use motion_tasks::standing::{Ending, Standing, factory_at};

const CONFIG: &str = include_str!("../../../../configs/standing.toml");
const HUMAN: &str = include_str!("../../../../bodies/human.body.ron");
const OBSERVATION: usize = 106;
const AXES: usize = 32;
const TERMS: usize = 7;
/// Where `last_action` starts in the observation.
const LAST_ACTION: usize = 74;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The settings table of `configs/standing.toml` with `replacements` applied to the config text.
fn table(replacements: &[(&str, &str)]) -> toml::Table {
    let mut text = CONFIG.to_owned();
    for (from, to) in replacements {
        assert!(text.contains(from), "the config has no `{from}`");
        text = text.replacen(from, to, 1);
    }
    let config: toml::Table = text.parse().expect("the config parses");
    config["env"]["args"]["settings"]
        .as_table()
        .expect("a settings table")
        .clone()
}

fn json(replacements: &[(&str, &str)]) -> String {
    serde_json::to_value(table(replacements))
        .expect("toml to json")
        .to_string()
}

fn settings(replacements: &[(&str, &str)]) -> Settings {
    Settings::from_json(&json(replacements)).expect("the settings are valid")
}

fn human() -> Body {
    body::load(HUMAN).expect("the human body loads")
}

fn standing(replacements: &[(&str, &str)]) -> Standing {
    Standing::new(settings(replacements), human()).expect("the environment builds")
}

/// Plays `actions(step)` from `reset(seed)` until the episode ends or `limit` steps; returns the
/// outcomes and the reward rows.
fn play(
    env: &mut Standing,
    seed: u64,
    limit: usize,
    action: impl Fn(usize) -> Vec<f32>,
) -> (Vec<Outcome>, Vec<Vec<f32>>) {
    let mut observation = vec![0.0; OBSERVATION];
    let mut rewards = vec![0.0; TERMS];
    env.reset(seed, &mut observation).expect("reset");
    let mut outcomes = Vec::new();
    let mut rows = Vec::new();
    for step in 0..limit {
        let outcome = env
            .step(&action(step), &mut observation, &mut rewards)
            .expect("step");
        outcomes.push(outcome);
        rows.push(rewards.clone());
        if outcome != Outcome::Running {
            break;
        }
    }
    (outcomes, rows)
}

fn rest(_: usize) -> Vec<f32> {
    vec![0.0; AXES]
}

// AC: MP-09.1
#[test]
fn the_factory_passes_the_conformance_check() {
    let factory = factory_at(
        &json(&[("episode_seconds = 20", "episode_seconds = 2")]),
        &root(),
    )
    .expect("the factory builds");
    conformance::check(&factory).expect("the environment keeps its promises");
}

// AC: MP-09.1
#[test]
fn the_same_seed_gives_the_same_episode_and_two_seeds_differ() {
    let observe = |seed: u64| {
        let mut env = standing(&[]);
        let mut observation = vec![0.0; OBSERVATION];
        let mut rewards = vec![0.0; TERMS];
        env.reset(seed, &mut observation).expect("reset");
        let mut bits: Vec<u32> = observation.iter().map(|x| x.to_bits()).collect();
        for step in 0..100_u8 {
            let action: Vec<f32> = (0..32_u8)
                .map(|i| f32::from((step + i) % 7) * 0.02 - 0.06)
                .collect();
            let outcome = env
                .step(&action, &mut observation, &mut rewards)
                .expect("step");
            bits.extend(observation.iter().map(|x| x.to_bits()));
            bits.extend(rewards.iter().map(|x| x.to_bits()));
            // The rest pose falls after about 1.4 s; the next episode of the seed goes on.
            if outcome != Outcome::Running {
                env.reset(seed, &mut observation).expect("reset");
            }
        }
        (env.episode().expect("an episode").clone(), bits)
    };
    let (info_a, bits_a) = observe(5);
    let (info_b, bits_b) = observe(5);
    assert_eq!(info_a, info_b);
    assert_eq!(bits_a, bits_b);
    let (info_c, bits_c) = observe(6);
    assert_ne!(info_a, info_c);
    assert_ne!(bits_a, bits_c);
}

// AC: MP-09.1
#[test]
fn the_scene_is_the_standing_scene_of_the_seed() {
    let mut env = standing(&[]);
    let mut observation = vec![0.0; OBSERVATION];
    env.reset(42, &mut observation).expect("reset");
    let info = env.episode().expect("an episode");
    let scene = &info.scene;
    assert_eq!(scene.name, "standing");
    assert_eq!(scene.body, "bodies/human.body.ron");
    assert_eq!(scene.seed, 42);
    assert_eq!(scene.steps, 1200);
    assert_eq!(scene.start.position, [0.0, 0.0]);
    assert!(scene.start.yaw.abs() < f32::EPSILON);
    assert_eq!(scene.start.pose, Pose::Rest);
    assert!(scene.clips.is_none());
    assert!(scene.helper.is_none());
    let Ground::Flat { friction } = scene.ground else {
        panic!("the ground is not flat")
    };
    assert!((0.4..=1.2).contains(&friction));
    for part in &info.body.parts {
        assert!(
            (part.friction - friction).abs() < f32::EPSILON,
            "{}",
            part.name
        );
    }
    assert!(info.delay_steps <= 2);
    assert_eq!(env.start().len(), info.body.parts.len());
}

// AC: MP-09.1
#[test]
fn the_rest_pose_falls_and_pays_the_fall_weight() {
    let mut env = standing(&[]);
    let (outcomes, rows) = play(&mut env, 3, 1200, rest);
    assert_eq!(outcomes.last(), Some(&Outcome::Terminated));
    assert!(outcomes.len() < 1200, "ended at {}", outcomes.len());
    let last = rows.last().expect("a step");
    assert!((last[6] - -50.0).abs() < 1e-4, "fall reward {}", last[6]);
    assert!(rows[..rows.len() - 1].iter().all(|row| row[6] == 0.0));
    assert_eq!(env.ending(), Some(Ending::Fell));
}

// AC: MP-09.1
#[test]
fn no_step_has_a_helper_also_with_shoves() {
    let mut env = standing(&[
        ("episode_seconds = 20", "episode_seconds = 10"),
        ("shove_interval = [3.0, 8.0]", "shove_interval = [3.0, 3.0]"),
    ]);
    let mut observation = vec![0.0; OBSERVATION];
    let mut rewards = vec![0.0; TERMS];
    env.reset(1, &mut observation).expect("reset");
    let shoves = env.episode().expect("an episode").scene.shoves.clone();
    assert_eq!(shoves.map(|s| s.len()), Some(3));
    for _ in 0..600 {
        let outcome = env
            .step(&rest(0), &mut observation, &mut rewards)
            .expect("step");
        assert_eq!(env.last_step().helper, NO_HELPER);
        if outcome != Outcome::Running {
            env.reset(1, &mut observation).expect("reset");
        }
    }
}

// AC: MP-09.1
#[test]
fn a_delay_of_two_steps_holds_the_rest_pose_and_last_action_starts_at_zero() {
    let mut env = standing(&[("delay_steps = [0, 2]", "delay_steps = [2, 2]")]);
    let mut observation = vec![0.0; OBSERVATION];
    let mut rewards = vec![0.0; TERMS];
    let held = vec![0.1; AXES];
    for episode in 0..2 {
        env.reset(9, &mut observation).expect("reset");
        assert_eq!(env.episode().expect("an episode").delay_steps, 2);
        assert!(
            observation[LAST_ACTION..].iter().all(|x| *x == 0.0),
            "episode {episode}: last_action is not 0 after reset"
        );
        for step in 0..5 {
            env.step(&held, &mut observation, &mut rewards)
                .expect("step");
            let targets: Vec<f32> = env.last_step().targets.iter().map(|t| t.angle).collect();
            let want = if step < 2 { 0.0 } else { 0.1 };
            assert!(
                targets.iter().all(|a| (a - want).abs() < f32::EPSILON),
                "step {step}: {targets:?}"
            );
            assert!(env.last_step().targets.iter().all(|t| t.velocity == 0.0));
            assert!(
                observation[LAST_ACTION..]
                    .iter()
                    .all(|x| (x - 0.1).abs() < f32::EPSILON)
            );
        }
    }
}

// AC: MP-09.1
#[test]
fn a_short_episode_is_truncated_at_its_length_and_survives() {
    let mut env = standing(&[("episode_seconds = 20", "episode_seconds = 0.5")]);
    let (outcomes, _) = play(&mut env, 2, 100, rest);
    assert_eq!(outcomes.len(), 30);
    assert_eq!(outcomes.last(), Some(&Outcome::Truncated));
    assert_eq!(env.ending(), Some(Ending::Survived));
}

// AC: MP-09.1
#[test]
fn wrong_lengths_are_errors() {
    let mut env = standing(&[]);
    let mut observation = vec![0.0; OBSERVATION];
    let mut rewards = vec![0.0; TERMS];
    assert!(env.reset(0, &mut vec![0.0; OBSERVATION - 1]).is_err());
    env.reset(0, &mut observation).expect("reset");
    assert!(env.step(&[0.0; 3], &mut observation, &mut rewards).is_err());
    assert!(env.step(&rest(0), &mut observation, &mut [0.0; 3]).is_err());
}

// AC: MP-09.1
#[test]
fn the_last_step_keeps_the_rewards_written() {
    let mut env = standing(&[]);
    let mut observation = vec![0.0; OBSERVATION];
    let mut rewards = vec![0.0; TERMS];
    env.reset(8, &mut observation).expect("reset");
    for _ in 0..120 {
        let outcome = env
            .step(&[0.05; AXES], &mut observation, &mut rewards)
            .expect("step");
        let kept: Vec<u32> = env
            .last_step()
            .rewards
            .iter()
            .map(|x| x.to_bits())
            .collect();
        let written: Vec<u32> = rewards.iter().map(|x| x.to_bits()).collect();
        assert_eq!(kept.len(), TERMS);
        assert_eq!(kept, written);
        if outcome != Outcome::Running {
            break;
        }
    }
}

/// The numbers Decision 1's draw order fixes for one seed.
fn golden_numbers() -> (f32, u32, f64, f64, u32, f64, f64) {
    let base = human();
    let mut env = standing(&[]);
    let mut observation = vec![0.0; OBSERVATION];
    env.reset(12345, &mut observation).expect("reset");
    let info = env.episode().expect("an episode");
    let friction = info.body.parts[0].friction;
    let mass = f64::from(info.body.parts[0].mass) / f64::from(base.parts[0].mass);
    let axis = |b: &Body| b.joints[0].axes[0].motor.stiffness;
    let stiffness = f64::from(axis(&info.body)) / f64::from(axis(&base));
    let shoves = info.scene.shoves.as_ref().expect("shoves");
    let first = &shoves[0];
    let total: f64 = info.body.parts.iter().map(|p| f64::from(p.mass)).sum();
    let [x, _, z] = first.force.map(f64::from);
    let speed = x.hypot(z) * 6.0 / 60.0 / total;
    let direction = z.atan2(x);
    (
        friction,
        info.delay_steps,
        mass,
        stiffness,
        first.start_step,
        speed,
        direction,
    )
}

// AC: MP-09.1
#[test]
fn the_draw_order_of_decision_1_is_pinned_for_seed_12345() {
    // These literals pin Decision 1's order (the draws of the episode build); a change of the
    // order changes old seeds' episodes and must do so on purpose.
    let (friction, delay, mass, stiffness, start, speed, direction) = golden_numbers();
    let close = |a: f64, b: f64, what: &str| assert!((a - b).abs() < 1e-6, "{what}: {a} {b}");
    close(f64::from(friction), 0.458_963_36, "friction");
    assert_eq!(delay, 1);
    close(mass, 0.862_736_619_7, "mass factor of the first part");
    close(
        stiffness,
        0.922_060_913_1,
        "stiffness factor of the first axis",
    );
    assert_eq!(start, 325);
    close(speed, 0.909_200_657_5, "shove speed");
    close(direction, 1.322_777_943_9, "shove direction");
}

// AC: MP-09.1
#[test]
fn a_reset_after_other_episodes_equals_a_reset_on_a_fresh_environment() {
    let first_100 = |env: &mut Standing| {
        let mut observation = vec![0.0; OBSERVATION];
        let mut rewards = vec![0.0; TERMS];
        env.reset(5, &mut observation).expect("reset");
        let mut bits: Vec<u32> = observation.iter().map(|x| x.to_bits()).collect();
        for step in 0..100_u8 {
            let action: Vec<f32> = (0..32_u8)
                .map(|i| f32::from((step + i) % 7) * 0.02 - 0.06)
                .collect();
            let outcome = env
                .step(&action, &mut observation, &mut rewards)
                .expect("step");
            bits.extend(observation.iter().map(|x| x.to_bits()));
            if outcome != Outcome::Running {
                break;
            }
        }
        bits
    };
    let mut used = standing(&[]);
    let mut observation = vec![0.0; OBSERVATION];
    let mut rewards = vec![0.0; TERMS];
    used.reset(6, &mut observation).expect("reset");
    for _ in 0..4 {
        used.step(&rest(0), &mut observation, &mut rewards)
            .expect("step");
    }
    assert_eq!(first_100(&mut used), first_100(&mut standing(&[])));
}
