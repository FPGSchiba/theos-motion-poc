//! What ends an episode, on hand-made steps, and pushes of the test's own on the running doll. The
//! clip is the synthetic walk, a formula and no motion data.

use std::sync::Arc;

use motion_clips::ClipSampler;
use motion_drive::{LoadedClip, Stage};
use motion_env::{Environment, Outcome};
use motion_formats::episode::{Contact, ContactOther, Step};
use motion_formats::ground::Ground;
use motion_metrics::{FallRule, is_broken};
use motion_sim::Push;
use motion_sim::doll::rest_states;
use motion_sim::world::empty_step;

use super::episode::EndRules;
use super::files::Files;
use super::settings::{LostLimits, Settings};
use super::{Ending, Imitation, Task};

#[path = "../../../motion-drive/tests/drive/synthetic.rs"]
#[expect(
    dead_code,
    reason = "these tests use a part of the synthetic stand-ins"
)]
mod synthetic;

use synthetic::{human, walk, walk_scene};

const CONFIG: &str = include_str!("../../../../configs/imitation.toml");
/// The place of the reward term `fall`.
const FALL: usize = 13;

fn clip() -> LoadedClip {
    let body = human();
    LoadedClip {
        sampler: Arc::new(ClipSampler::new(&walk(&body), &body).expect("a clip")),
        sha256: "0".repeat(64),
    }
}

fn imitation(edit: impl FnOnce(&mut Settings)) -> Imitation {
    let mut settings = Settings::from_training_config(CONFIG).expect("the config");
    edit(&mut settings);
    let files = Files {
        body: human(),
        clip: clip(),
    };
    let task = Task::new(settings, 1, files).expect("a task");
    Imitation::new(Arc::new(task)).expect("an environment")
}

/// The rules of training or of an evaluation, and a step at rest.
fn rules(training: bool) -> (EndRules, Step) {
    let body = human();
    let settings = Settings::from_training_config(CONFIG).expect("the config");
    let mut step = empty_step();
    step.parts = rest_states(&body);
    let rules = EndRules {
        fall: FallRule::new(&body, &Ground::Flat { friction: 0.8 }).expect("a rule"),
        pelvis: body.pelvis().expect("a pelvis"),
        lost: training.then_some(settings.lost),
    };
    (rules, step)
}

fn chest_contact() -> Contact {
    let chest = human().part_index("chest").expect("a chest");
    Contact {
        part: u32::try_from(chest).expect("a small index"),
        other: ContactOther::Ground,
        point: [0.0; 3],
        normal: [0.0, 1.0, 0.0],
        impulse: 1.0,
    }
}

/// `step` with every part moved by `x` m.
fn moved(step: &Step, x: f32) -> Step {
    let mut step = step.clone();
    for part in &mut step.parts {
        part.position[0] += x;
    }
    step
}

// AC: MP-10.1
#[test]
fn an_episode_ends_broken_before_fallen_before_lost() {
    let (rules, rest) = rules(true);
    let clip = &rest.parts;
    assert_eq!(rules.judge(&rest, clip), None);
    let mut step = moved(&rest, 1.1);
    assert_eq!(rules.judge(&step, clip), Some(Ending::Lost));
    step.contacts.push(chest_contact());
    assert_eq!(rules.judge(&step, clip), Some(Ending::Fell));
    step.parts[3].velocity[1] = f32::NAN;
    assert_eq!(rules.judge(&step, clip), Some(Ending::Broken));
}

// AC: MP-10.3
#[test]
fn an_evaluation_knows_neither_lost_nor_the_100_m() {
    let (training, rest) = rules(true);
    let clip = &rest.parts;
    let mut far = moved(&rest, 101.0);
    assert_eq!(training.judge(&far, clip), Some(Ending::Broken));
    let (evaluation, _) = rules(false);
    assert_eq!(evaluation.judge(&far, clip), None);
    far.contacts.push(chest_contact());
    assert_eq!(evaluation.judge(&far, clip), Some(Ending::Fell));
    far.parts[0].position[0] = f32::INFINITY;
    assert_eq!(evaluation.judge(&far, clip), Some(Ending::Broken));
}

/// How an episode with a push went.
#[derive(Debug)]
struct Pushed {
    outcome: Outcome,
    rewards: Vec<f32>,
    /// The furthest the pelvis was from the clip's, horizontally, in m.
    furthest: f32,
}

/// Steps `env`, which was just reset, without corrections: `force` pushes the pelvis in the first
/// step. Every number written must be finite.
fn pushed(env: &mut Imitation, force: [f32; 3]) -> Pushed {
    let pelvis = human().pelvis().expect("a pelvis");
    env.extra_push = Some(Push {
        part: pelvis,
        force,
    });
    let mut observation = vec![0.0; 183];
    let mut rewards = vec![0.0; 14];
    let mut furthest: f32 = 0.0;
    let mut outcome = Outcome::Running;
    for step in 0..600 {
        outcome = env
            .step(&[0.0; 32], &mut observation, &mut rewards)
            .expect("step");
        assert!(observation.iter().all(|x| x.is_finite()), "{observation:?}");
        assert!(rewards.iter().all(|x| x.is_finite()), "{rewards:?}");
        let driver = env.driver().expect("a driver");
        let clip = driver.track().pose_held(driver.end_of(step)).root.position;
        let doll = env.last_step().parts[pelvis].position;
        furthest = furthest.max((doll[0] - clip[0]).hypot(doll[2] - clip[2]));
        if outcome != Outcome::Running {
            break;
        }
    }
    Pushed {
        outcome,
        rewards,
        furthest,
    }
}

/// A push that throws the doll more than 1 m aside before it is on the ground, in N.
const THROW: [f32; 3] = [40_000.0, 0.0, 0.0];

// AC: MP-10.1
#[test]
fn a_doll_thrown_off_its_path_is_lost_in_training() {
    let mut env = imitation(|_| ());
    env.reset(4, &mut [0.0; 183]).expect("reset");
    let found = pushed(&mut env, THROW);
    assert_eq!(found.outcome, Outcome::Terminated, "{found:?}");
    assert_eq!(env.ending(), Some(Ending::Lost), "{found:?}");
    assert!(found.furthest > 1.0, "{found:?}");
    assert!((found.rewards[FALL] + 50.0).abs() < 1e-4, "{found:?}");
}

// AC: MP-10.3
#[test]
fn a_doll_thrown_off_its_path_plays_on_in_an_evaluation() {
    let mut env = imitation(|_| ());
    let stage = Stage {
        scene: walk_scene(),
        body: human(),
        clips: vec![clip()],
    };
    env.reset_to(stage, &mut [0.0; 183]).expect("reset");
    let found = pushed(&mut env, THROW);
    assert!(found.furthest > 1.1, "{found:?}");
    assert_ne!(env.ending(), Some(Ending::Lost));
}

/// Limits that nothing reaches, so that a flying doll is not lost first.
fn never_lost(settings: &mut Settings) {
    settings.lost = LostLimits {
        distance: 1e30,
        below: 1e30,
        angle: 10.0,
    };
}

// AC: MP-10.1
#[test]
fn a_push_of_1e30_newton_ends_the_episode_with_finite_numbers() {
    let mut env = imitation(never_lost);
    env.reset(4, &mut [0.0; 183]).expect("reset");
    // `pushed` checks every number; the doll is smashed into the ground, which is a fall.
    let found = pushed(&mut env, [1e30, 0.0, 0.0]);
    assert_eq!(found.outcome, Outcome::Terminated);
    assert!((found.rewards[FALL] + 50.0).abs() < 1e-4, "{found:?}");
}

// AC: MP-10.1
#[test]
fn a_push_that_carries_a_part_beyond_100_m_breaks_the_episode() {
    // Upwards, so that it is no fall first. The force is found here, as in `standing`: the smallest
    // power of two times 10 kN that ends the episode as broken.
    let found = (0..40)
        .map(|power| 1e4 * 2.0_f32.powi(power))
        .find_map(|force| {
            let mut env = imitation(never_lost);
            env.reset(4, &mut [0.0; 183]).expect("reset");
            let found = pushed(&mut env, [0.0, force, 0.0]);
            (env.ending() == Some(Ending::Broken)).then_some((
                force,
                found,
                env.last_step().clone(),
            ))
        });
    let (force, found, step) = found.expect("some force carries a part beyond 100 m");
    eprintln!("a push of {force} N carries a part beyond 100 m");
    assert_eq!(found.outcome, Outcome::Terminated);
    assert!((found.rewards[FALL] + 50.0).abs() < 1e-4, "{found:?}");
    // The distance ends it, not a number that cannot be read.
    assert!(!is_broken(&step), "{step:?}");
}
