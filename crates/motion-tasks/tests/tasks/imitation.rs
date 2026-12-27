//! The imitation environment through `motion_env::Environment` (spec §5.4): the conformance check,
//! and a correction of 0, which is P08's doll bit for bit. The clip is the synthetic walk, a
//! formula and no motion data. The other tests of the environment take their helpers from here.

use std::sync::Arc;

use motion_clips::ClipSampler;
use motion_drive::clips::sha256_hex;
use motion_drive::episode::{self, Played, Setup};
use motion_drive::{LoadedClip, Stage};
use motion_env::{Environment, Outcome, conformance};
use motion_formats::body::Limits;
use motion_formats::episode::{ContactOther, EndReason, Step};
use motion_formats::ground::Ground;
use motion_formats::scene::{Scene, Shove};
use motion_sim::settings::standard;
use motion_tasks::imitation::files::Files;
use motion_tasks::imitation::settings::Settings;
use motion_tasks::imitation::{Ending, Imitation, Task, corrected, factory_at};

use crate::synthetic::{Data, WALK_FILE, human, root, walk, walk_scene};

pub const CONFIG: &str = include_str!("../../../../configs/imitation.toml");
pub const OBSERVATION: usize = 183;
pub const AXES: usize = 32;
pub const TERMS: usize = 14;
pub const NO_CORRECTION: [f32; AXES] = [0.0; AXES];

/// The synthetic walk, ready to be sampled.
pub fn clip() -> LoadedClip {
    let body = human();
    LoadedClip {
        sampler: Arc::new(ClipSampler::new(&walk(&body), &body).expect("a clip for the body")),
        sha256: "0".repeat(64),
    }
}

/// The settings of the committed config after `edit`.
pub fn settings(edit: impl FnOnce(&mut Settings)) -> Settings {
    let mut settings = Settings::from_training_config(CONFIG).expect("the config is valid");
    edit(&mut settings);
    settings.check().expect("the edited settings are valid");
    settings
}

/// The files of a task: the human body and the synthetic walk.
pub fn files() -> Files {
    Files {
        body: human(),
        clip: clip(),
    }
}

/// The environment of `level` with the committed settings after `edit`.
pub fn env(level: usize, edit: impl FnOnce(&mut Settings)) -> Imitation {
    let task = Task::new(settings(edit), level, files()).expect("a task");
    Imitation::new(Arc::new(task)).expect("an environment")
}

/// Gives the settings the stiffer helper of the synthetic scene: the synthetic walk is no walk a doll
/// can do, and the helper of the config does not hold it up for a whole episode.
pub fn stiffer(settings: &mut Settings) {
    settings.helper = walk_scene().helper.expect("the scene has a helper");
}

/// The buffers an environment writes into.
pub struct Buffers {
    pub observation: Vec<f32>,
    pub rewards: Vec<f32>,
}

impl Buffers {
    pub fn new() -> Self {
        Self {
            observation: vec![f32::NAN; OBSERVATION],
            rewards: vec![f32::NAN; TERMS],
        }
    }

    pub fn reset(&mut self, env: &mut impl Environment, seed: u64) {
        env.reset(seed, &mut self.observation).expect("reset");
    }

    pub fn step(&mut self, env: &mut impl Environment, action: &[f32]) -> Outcome {
        env.step(action, &mut self.observation, &mut self.rewards)
            .expect("step")
    }
}

/// The stage of `scene`, which plays the synthetic walk.
pub fn stage(scene: Scene) -> Stage {
    Stage {
        scene,
        body: human(),
        clips: vec![clip()],
    }
}

/// Every number of a step but its rewards, which P08 has none of, as bits.
pub fn bits(step: &Step) -> Vec<u32> {
    let mut all = vec![step.step];
    let mut put = |numbers: &[f32]| all.extend(numbers.iter().map(|x| x.to_bits()));
    for part in &step.parts {
        put(&part.position);
        put(&part.rotation);
        put(&part.velocity);
        put(&part.angular_velocity);
    }
    for target in &step.targets {
        put(&[target.angle, target.velocity]);
    }
    put(&step.helper.force);
    put(&step.helper.torque);
    for contact in &step.contacts {
        put(&contact.point);
        put(&contact.normal);
        put(&[contact.impulse]);
    }
    for contact in &step.contacts {
        all.push(contact.part);
        all.push(match contact.other {
            ContactOther::Ground => u32::MAX,
            ContactOther::Part(part) => part,
        });
    }
    all
}

/// P08's run of `stage`.
pub fn p08(stage: &Stage) -> Played {
    let setup = Setup {
        settings: &standard(),
        commit: "0123456789abcdef0123456789abcdef01234567",
        conditions: None,
    };
    episode::run(stage, &setup, None).expect("an episode")
}

/// Steps `env`, which was just reset, with corrections of 0 and compares every step with P08's in
/// bits. Returns P08's end and that of the environment.
pub fn same_as_p08(
    env: &mut Imitation,
    buffers: &mut Buffers,
    played: &Played,
) -> (EndReason, Option<Ending>) {
    let start = &played.episode.header().start;
    assert_eq!(env.start(), start.as_slice(), "the start");
    let steps = played.episode.steps();
    for (place, expected) in steps.iter().enumerate() {
        let outcome = buffers.step(env, &NO_CORRECTION);
        assert!(
            bits(env.last_step()) == bits(expected),
            "step {place} differs from P08's"
        );
        let last = place + 1 == steps.len();
        assert_eq!(
            outcome != Outcome::Running,
            last,
            "step {place}: {outcome:?}"
        );
    }
    (played.episode.end().reason, env.ending())
}

fn zero_corrections_are_p08(scene: Scene) -> usize {
    let stage = stage(scene);
    let played = p08(&stage);
    let mut env = env(1, |_| ());
    let mut buffers = Buffers::new();
    env.reset_to(stage, &mut buffers.observation)
        .expect("reset");
    let (reason, ending) = same_as_p08(&mut env, &mut buffers, &played);
    let expected = match reason {
        EndReason::Finished => Ending::Survived,
        EndReason::Fell => Ending::Fell,
        EndReason::Stopped => Ending::Broken,
    };
    assert_eq!(ending, Some(expected));
    played.episode.steps().len()
}

/// The synthetic walk on bumps, with a shove on the chest and one on the pelvis.
fn rough_scene() -> Scene {
    let shove = |part: &str, start_step, force| Shove {
        part: part.to_owned(),
        start_step,
        steps: 6,
        force,
    };
    Scene {
        ground: Ground::Bumpy {
            friction: 0.7,
            height: 0.04,
            cell: 0.25,
            size: 48.0,
            seed: 6,
        },
        shoves: Some(vec![
            shove("chest", 40, [300.0, 0.0, -150.0]),
            shove("pelvis", 150, [-250.0, 0.0, 200.0]),
        ]),
        ..walk_scene()
    }
}

// AC: MP-10.1
#[test]
fn a_correction_of_zero_is_the_doll_of_p08_on_flat_ground() {
    let steps = zero_corrections_are_p08(Scene {
        steps: 300,
        ..walk_scene()
    });
    assert_eq!(steps, 300);
}

// AC: MP-10.1
#[test]
fn a_correction_of_zero_is_the_doll_of_p08_on_bumps_with_shoves() {
    let steps = zero_corrections_are_p08(Scene {
        steps: 300,
        ..rough_scene()
    });
    assert_eq!(steps, 300);
}

// AC: MP-10.1
#[test]
fn a_training_episode_without_corrections_is_the_doll_of_p08_on_its_stage() {
    // Level 5: bumps, shoves and a drawn body; only the end differs, since training may lose it.
    let mut env = env(5, |s| s.episode_seconds = 4.0);
    let mut buffers = Buffers::new();
    buffers.reset(&mut env, 11);
    let played = p08(env.stage().expect("a stage"));
    let mut compared = 0;
    for expected in played.episode.steps() {
        let outcome = buffers.step(&mut env, &NO_CORRECTION);
        assert!(bits(env.last_step()) == bits(expected), "step {compared}");
        compared += 1;
        if outcome != Outcome::Running {
            break;
        }
    }
    assert!(compared >= 30, "only {compared} steps were compared");
}

/// The factory's text for `level`, with the synthetic walk of `data` and episodes of 2 s.
fn config(level: usize, data: &Data) -> String {
    let table: toml::Table = CONFIG.parse().expect("the config parses");
    let whole = serde_json::to_value(table).expect("toml to json");
    let mut value = whole["env"]["args"]["settings"].clone();
    let bytes = std::fs::read(data.path().join(WALK_FILE)).expect("the clip");
    value["clip"] = WALK_FILE.into();
    value["clip_sha256"] = sha256_hex(&bytes).into();
    value["data"] = data.path().to_string_lossy().into_owned().into();
    value["episode_seconds"] = 2.into();
    value["curriculum"] = serde_json::json!({"level": level, "levels": 12});
    value.to_string()
}

fn conforms(level: usize) {
    let data = Data::holding(&[(WALK_FILE, &walk(&human()))]);
    let factory = factory_at(&config(level, &data), &root()).expect("the factory builds");
    conformance::check(&factory).expect("the environment keeps its promises");
}

// AC: MP-10.1
#[test]
fn level_1_passes_the_conformance_check() {
    conforms(1);
}

// AC: MP-10.1
#[test]
fn level_5_passes_the_conformance_check() {
    conforms(5);
}

// AC: MP-10.1
#[test]
fn level_12_passes_the_conformance_check() {
    conforms(12);
}

// AC: MP-10.1
#[test]
fn the_factory_names_the_file_and_the_reason_it_refuses() {
    let data = Data::holding(&[(WALK_FILE, &walk(&human()))]);
    // A clip with the right hash that is no clip: the error has the file and what is wrong in it.
    std::fs::write(data.path().join(WALK_FILE), "{}").expect("the clip is broken");
    let error = factory_at(&config(1, &data), &root())
        .err()
        .expect("refused");
    let text = error.to_string();
    assert!(text.contains("walk.clip.json"), "{text}");
    assert!(text.contains("format"), "{text}");
    let error = factory_at("{}", &root()).err().expect("refused");
    assert!(error.to_string().contains("curriculum"), "{error}");
}

const LIMITS: Limits = Limits {
    min: -0.5,
    max: 1.0,
};

fn same(found: f32, expected: f32) {
    assert_eq!(found.to_bits(), expected.to_bits(), "{found} {expected}");
}

// AC: MP-10.1
#[test]
fn a_correction_is_added_and_stops_at_a_limit() {
    same(corrected(0.25, 0.5, &LIMITS), 0.75);
    same(corrected(0.25, -0.5, &LIMITS), -0.25);
    same(corrected(0.75, 0.5, &LIMITS), 1.0);
    same(corrected(-0.25, -0.5, &LIMITS), -0.5);
}

// AC: MP-10.1
#[test]
fn a_clip_angle_beyond_a_limit_is_the_bound_on_that_side() {
    same(corrected(1.25, 0.5, &LIMITS), 1.25);
    same(corrected(1.25, -0.125, &LIMITS), 1.125);
    same(corrected(1.25, -0.5, &LIMITS), 0.75);
    same(corrected(-0.75, -0.5, &LIMITS), -0.75);
    same(corrected(-0.75, 0.125, &LIMITS), -0.625);
}

// AC: MP-10.1
#[test]
fn a_correction_of_zero_gives_the_angle_of_the_clip_in_bits() {
    for clip in [-0.0, 0.0, 0.1, 1.25, -0.75, f32::MIN_POSITIVE] {
        same(corrected(clip, 0.0, &LIMITS), clip);
        same(corrected(clip, -0.0, &LIMITS), clip);
    }
}
