//! An episode of the imitation task in training (spec §5.2 to §5.4): what the seed decides, the
//! start, the delay, the times of clip, observation and reward, and its end.

use std::sync::Arc;

use motion_env::{Environment, Outcome};
use motion_formats::body::Role;
use motion_formats::episode::PartState;
use motion_formats::ground::Ground;
use motion_formats::scene::Pose;
use motion_metrics::step_slide;
use motion_tasks::imitation::reference::{moment, targets};
use motion_tasks::imitation::settings::Settings;
use motion_tasks::imitation::{Ending, Imitation, Task};
use motion_tasks::parts::with_role;
use motion_tasks::{StepRange, TaskError};

use crate::imitation::{AXES, Buffers, NO_CORRECTION, TERMS, env, files, settings, stiffer};
use crate::synthetic::human;

/// The numbers of the observation's term `name`.
pub(crate) fn term<'a>(env: &impl Environment, observation: &'a [f32], name: &str) -> &'a [f32] {
    let layout = env.layout();
    let at = layout
        .observations
        .iter()
        .position(|t| t.name == name)
        .expect("the term is there");
    let start = layout.observation_offsets()[at];
    &observation[start..start + layout.observations[at].size as usize]
}

pub(crate) fn reward(env: &impl Environment, rewards: &[f32], name: &str) -> f32 {
    let at = env.reward_terms().iter().position(|t| t == name);
    rewards[at.expect("the term is there")]
}

/// A correction that differs from step to step and from axis to axis.
pub(crate) fn wave(step: u8) -> Vec<f32> {
    (0..32_u8)
        .map(|axis| f32::from((step + axis) % 7) * 0.02 - 0.06)
        .collect()
}

/// The bits of 100 observations and rewards of `seed`; a finished episode begins again.
fn hundred(env: &mut Imitation, seed: u64) -> Vec<u32> {
    let mut buffers = Buffers::new();
    buffers.reset(env, seed);
    let mut bits: Vec<u32> = buffers.observation.iter().map(|x| x.to_bits()).collect();
    for step in 0..100 {
        let outcome = buffers.step(env, &wave(step));
        bits.extend(buffers.observation.iter().map(|x| x.to_bits()));
        bits.extend(buffers.rewards.iter().map(|x| x.to_bits()));
        if outcome != Outcome::Running {
            buffers.reset(env, seed);
        }
    }
    bits
}

// AC: MP-10.1
#[test]
fn a_seed_alone_decides_the_episode_also_after_another_one() {
    let mut fresh = env(5, |_| ());
    let mut used = env(5, |_| ());
    hundred(&mut used, 6);
    let expected = hundred(&mut fresh, 5);
    assert_eq!(hundred(&mut used, 5), expected);
    let scene = fresh.stage().expect("a stage").scene.clone();
    let again = used.stage().expect("a stage");
    assert_eq!(again.scene, scene);
    assert_eq!(again.body, fresh.stage().expect("a stage").body);
    assert_eq!(fresh.delay_steps(), used.delay_steps());
    assert_ne!(hundred(&mut used, 6), expected);
    assert_ne!(used.stage().expect("a stage").scene, scene);
}

// AC: MP-10.1
#[test]
fn the_doll_starts_in_the_pose_of_the_clip_and_walks_through_the_middle() {
    for level in [1, 3] {
        let mut env = env(level, |_| ());
        let mut buffers = Buffers::new();
        for seed in 0..5 {
            buffers.reset(&mut env, seed);
            let stage = env.stage().expect("a stage");
            assert_eq!(stage.scene.name, "imitation");
            assert_eq!(stage.scene.seed, seed);
            assert_eq!(stage.scene.steps, 1200);
            assert_eq!(stage.scene.start.pose, Pose::Clip);
            assert!(stage.scene.start.yaw.abs() < f32::EPSILON);
            let raise = match stage.scene.ground {
                Ground::Flat { .. } => 0.0,
                Ground::Bumpy { height, .. } => height,
            };
            assert_eq!(raise > 0.0, level == 3);
            let driver = env.driver().expect("a driver");
            let clip = moment(driver, &stage.body, 0.0).expect("a moment");
            for (found, part) in env.start().iter().zip(&clip.parts) {
                let [x, y, z] = part.position;
                let raised = PartState {
                    position: [x, y + raise, z],
                    ..*part
                };
                assert_eq!(*found, raised);
            }
            assert_eq!(env.start().len(), clip.parts.len());
            assert_eq!(env.last_step().parts, env.start());
            let ends = [0.0, 20.0].map(|t| driver.track().pose_held(t).root.position);
            // 20 s at 1.2 m/s.
            assert!((ends[1][2] - ends[0][2] - 24.0).abs() < 1e-3, "{ends:?}");
            for axis in [0, 2] {
                let middle = f32::midpoint(ends[0][axis], ends[1][axis]);
                assert!(middle.abs() < 0.05, "{ends:?}");
            }
        }
    }
}

/// The key a task is refused at.
fn refused(level: usize, edit: impl FnOnce(&mut Settings)) -> String {
    match Task::new(settings(edit), level, files()).err() {
        Some(TaskError::Settings { key, .. }) => key,
        other => panic!("not a settings error: {other:?}"),
    }
}

// AC: MP-10.1
#[test]
fn a_path_that_leaves_the_ground_is_refused() {
    // 20 s of 1.2 m/s are 24 m, so 12 m to each side, and 4 m to spare.
    assert_eq!(refused(1, |s| s.ground_size = 24.0), "ground_size");
    assert_eq!(refused(1, |s| s.ground_size = 31.5), "ground_size");
    assert!(Task::new(settings(|s| s.ground_size = 32.5), 1, files()).is_ok());
}

// AC: MP-10.1
#[test]
fn a_level_that_is_not_in_the_list_and_half_a_step_are_refused() {
    assert_eq!(refused(0, |_| ()), "curriculum.level");
    assert_eq!(refused(13, |_| ()), "curriculum.level");
    assert_eq!(refused(1, |s| s.episode_seconds = 0.99), "episode_seconds");
}

// AC: MP-10.1
#[test]
fn a_body_without_hands_is_refused() {
    let mut files = files();
    for hand in with_role(&files.body, Role::Striker) {
        files.body.parts[hand].roles = None;
    }
    let task = Task::new(settings(|_| ()), 1, files).expect("a task");
    let error = Imitation::new(Arc::new(task)).err().expect("refused");
    assert!(error.to_string().contains("hand"), "{error}");
}

// AC: MP-10.1
#[test]
fn a_delay_holds_the_correction_back_but_not_the_clip() {
    let mut env = env(1, |s| s.delay_steps = StepRange::new(1, 1));
    let mut buffers = Buffers::new();
    let push = [0.05_f32; AXES];
    for episode in 0..2 {
        buffers.reset(&mut env, 9);
        assert_eq!(env.delay_steps(), Some(1));
        let last = term(&env, &buffers.observation, "last_action");
        assert!(last.iter().all(|x| *x == 0.0), "episode {episode}");
        for step in 0..4 {
            let action = if step == 1 { push } else { NO_CORRECTION };
            buffers.step(&mut env, &action);
            assert_eq!(term(&env, &buffers.observation, "last_action"), action);
            let body = &env.stage().expect("a stage").body;
            let clip = targets(env.driver().expect("a driver"), body, step);
            let found = &env.last_step().targets;
            assert_eq!(found.len(), AXES);
            let mut moved = 0;
            for (target, clip) in found.iter().zip(&clip) {
                assert_eq!(target.velocity.to_bits(), clip.velocity.to_bits());
                moved += usize::from(target.angle.to_bits() != clip.angle.to_bits());
            }
            // An axis at a limit cannot move; most can.
            assert_eq!(moved > AXES / 2, step == 2, "step {step}: {moved} moved");
            assert!(step == 2 || moved == 0, "step {step}: {moved} moved");
        }
        // The next episode begins after a correction that is not 0.
        buffers.step(&mut env, &push);
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f64 {
    (0..3)
        .map(|i| f64::from(a[i] - b[i]).powi(2))
        .sum::<f64>()
        .sqrt()
}

// AC: MP-10.1
#[test]
fn the_observation_has_the_clip_of_the_step_to_come_and_the_pelvis_of_now() {
    let mut env = env(1, |_| ());
    let mut buffers = Buffers::new();
    buffers.reset(&mut env, 3);
    let pelvis = human().pelvis().expect("a pelvis");
    let contacts = term(&env, &buffers.observation, "foot_contacts");
    assert_eq!(contacts, [0.0, 0.0], "after a reset nothing was touched");
    for step in 0..40_u32 {
        let body = &env.stage().expect("a stage").body;
        let driver = env.driver().expect("a driver");
        // `step` is the step to come, so now is its start.
        let next = targets(driver, body, step);
        let angles: Vec<f32> = next.iter().map(|t| t.angle).collect();
        let velocities: Vec<f32> = next.iter().map(|t| t.velocity).collect();
        let seen = &buffers.observation;
        assert_eq!(term(&env, seen, "clip_joint_angles"), angles);
        assert_eq!(term(&env, seen, "clip_joint_velocities"), velocities);
        let clip = moment(driver, body, f64::from(step) / 60.0).expect("a moment");
        let offset = term(&env, seen, "clip_pelvis_offset");
        let offset = distance(offset.try_into().expect("three numbers"), [0.0; 3]);
        let doll = env.last_step().parts[pelvis].position;
        let apart = distance(clip.parts[pelvis].position, doll);
        assert!((offset - apart).abs() < 1e-5, "step {step}");
        buffers.step(&mut env, &NO_CORRECTION);
        // What was seen as the clip's next angles is what the motors then got.
        let given: Vec<f32> = env.last_step().targets.iter().map(|t| t.angle).collect();
        assert_eq!(given, angles);
    }
}

// AC: MP-10.1
#[test]
fn the_reward_compares_the_doll_with_the_clip_at_the_end_of_the_step() {
    let mut env = env(1, stiffer);
    let mut buffers = Buffers::new();
    buffers.reset(&mut env, 3);
    let body = human();
    let pelvis = body.pelvis().expect("a pelvis");
    let feet = with_role(&body, Role::Foot);
    let mut before = None;
    let mut slid = false;
    for step in 0..60_u8 {
        let action = wave(step);
        buffers.step(&mut env, &action);
        let now = env.last_step().clone();
        let driver = env.driver().expect("a driver");
        let clip = moment(driver, &body, (f64::from(step) + 1.0) / 60.0).expect("a moment");
        let near = |name: &str, expected: f64| {
            let found = f64::from(reward(&env, &buffers.rewards, name));
            assert!(
                (found - expected).abs() < 1e-5,
                "step {step} {name}: {found} {expected}"
            );
        };
        let apart = distance(now.parts[pelvis].position, clip.parts[pelvis].position);
        near("root_position", 0.5 * (-apart * apart / 0.09).exp());
        let last = if step == 0 {
            NO_CORRECTION.to_vec()
        } else {
            wave(step - 1)
        };
        let jerk: f64 = action
            .iter()
            .zip(&last)
            .map(|(a, b)| f64::from(a - b).powi(2))
            .sum();
        near("action_rate", -0.01 * jerk);
        let slide: f64 = before.as_ref().map_or(0.0, |before| {
            feet.iter()
                .map(|&foot| (step_slide(before, &now, foot) * 60.0).min(2.0))
                .sum()
        });
        near("foot_slide", -0.5 * slide);
        slid |= slide > 1e-3;
        assert_eq!(now.rewards, buffers.rewards);
        before = Some(now);
    }
    assert!(slid, "no foot slid, so the step before was not needed");
}

// AC: MP-10.1
#[test]
fn the_torque_is_measured_against_the_full_helper_also_at_a_level_with_less() {
    let mut env = env(11, stiffer);
    let mut buffers = Buffers::new();
    buffers.reset(&mut env, 5);
    let full = f64::from(settings(stiffer).helper.max_upright_torque);
    let own = f64::from(
        env.stage()
            .expect("a stage")
            .scene
            .helper
            .expect("a helper")
            .max_upright_torque,
    );
    assert!(own < full, "level 11 has a smaller helper: {own} {full}");
    for step in 0..=255_u8 {
        let action = wave(step);
        if buffers.step(&mut env, &action) != Outcome::Running {
            buffers.reset(&mut env, 5);
        }
        let torque = env.last_step().helper.torque;
        let length = torque
            .iter()
            .map(|t| f64::from(*t).powi(2))
            .sum::<f64>()
            .sqrt();
        if length > 0.0 {
            let expected = -0.25 * length / full;
            let found = f64::from(reward(&env, &buffers.rewards, "helper_torque"));
            assert!(
                (found - expected).abs() < 1e-5,
                "step {step}: {found} {expected}"
            );
            return;
        }
    }
    panic!("the helper never gave a torque at level 11");
}

// AC: MP-10.1
#[test]
fn an_episode_of_20_s_ends_truncated() {
    let mut env = env(1, stiffer);
    let mut buffers = Buffers::new();
    buffers.reset(&mut env, 1);
    for step in 0..1200 {
        let outcome = buffers.step(&mut env, &NO_CORRECTION);
        let expected = if step == 1199 {
            Outcome::Truncated
        } else {
            Outcome::Running
        };
        assert_eq!(outcome, expected, "step {step}: {:?}", env.ending());
        assert_eq!(reward(&env, &buffers.rewards, "fall").abs().to_bits(), 0);
    }
    assert_eq!(env.ending(), Some(Ending::Survived));
    let (observation, rewards) = (&mut buffers.observation, &mut buffers.rewards);
    let error = env
        .step(&NO_CORRECTION, observation, rewards)
        .expect_err("the episode is over");
    assert!(error.to_string().contains("ended"), "{error}");
}

// AC: MP-10.1
#[test]
fn a_reward_beyond_f32_from_a_good_state_ends_the_episode_as_broken() {
    let mut env = env(1, |s| {
        s.reward.get_mut("root_position").expect("a term").weight = 1e300;
    });
    let mut buffers = Buffers::new();
    buffers.reset(&mut env, 1);
    let outcome = buffers.step(&mut env, &NO_CORRECTION);
    assert_eq!(outcome, Outcome::Terminated);
    assert_eq!(env.ending(), Some(Ending::Broken));
    assert!(buffers.rewards.iter().all(|x| x.is_finite()));
    assert!((reward(&env, &buffers.rewards, "fall") + 50.0).abs() < 1e-4);
}

// AC: MP-10.1
#[test]
fn a_wrong_length_and_a_step_before_the_reset_are_errors() {
    let mut env = env(1, |_| ());
    let mut buffers = Buffers::new();
    let (observation, rewards) = (&mut buffers.observation, &mut buffers.rewards);
    assert!(env.step(&NO_CORRECTION, observation, rewards).is_err());
    assert!(env.reset(0, &mut observation[1..]).is_err());
    env.reset(0, observation).expect("reset");
    assert!(env.step(&[0.0; 3], observation, rewards).is_err());
    let short = env.step(&NO_CORRECTION, &mut observation[1..], rewards);
    assert!(short.is_err());
    let error = env
        .step(&NO_CORRECTION, observation, &mut rewards[1..])
        .expect_err("refused");
    let text = error.to_string();
    assert!(
        text.contains("imitation") && text.contains(&TERMS.to_string()),
        "{text}"
    );
}
