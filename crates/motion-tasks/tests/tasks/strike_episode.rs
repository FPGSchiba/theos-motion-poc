//! The strike environment through `motion_env::Environment`: the conformance check, what a seed and a
//! level decide, a correction of 0, which is P08's doll bit for bit, and what ends an episode. The clips
//! are synthetic: formulas and no motion data.

use std::sync::Arc;

use glam::DVec3;
use motion_clips::rotation::vec3;
use motion_drive::clips::sha256_hex;
use motion_env::{Outcome, conformance};
use motion_formats::episode::EndReason;
use motion_formats::ground::Ground;
use motion_formats::scene::Scene;
use motion_tasks::imitation::reference::moment;
use motion_tasks::randomise::{self, BodyRanges};
use motion_tasks::strike::schedule::{Draws, Planned, draw, layers};
use motion_tasks::strike::settings::Settings;
use motion_tasks::strike::{StrikeEnv, Task, factory_at};
use motion_tasks::tracking::Ending;
use motion_tasks::{Range, TaskError};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::imitation::{Buffers, NO_CORRECTION, bits, p08};
use crate::imitation_episode::{reward, term, wave};
use crate::strike_schedule::{files, laid_over, planned, punch};
use crate::strike_settings::committed;
use crate::synthetic::{Data, WALK_FILE, guard_punch, human, root, walk, walk_scene};

const CONFIG: &str = include_str!("../../../../configs/strike.toml");
const PUNCH_FILE: &str = "clips/guard_punch.clip.json";
const LEVELS: usize = 4;

/// The environment of `level` with the committed settings after `edit`.
pub(crate) fn env(level: usize, edit: impl FnOnce(&mut Settings)) -> StrikeEnv {
    let mut settings = committed();
    edit(&mut settings);
    settings.check().expect("the edited settings are valid");
    let task = Task::new(settings, level, files()).expect("a task");
    StrikeEnv::new(Arc::new(task)).expect("an environment")
}

pub(crate) fn buffers() -> Buffers {
    Buffers {
        observation: vec![f32::NAN; 188],
        rewards: vec![f32::NAN; 16],
    }
}

/// Gives the settings the helper of the synthetic scene, which holds the doll up on the synthetic walk.
fn stiffer(settings: &mut Settings) {
    settings.helper = walk_scene().helper.expect("the scene has a helper");
}

/// The factory's text for `level`, with the synthetic clips of `data` and episodes of 3 s, whose first
/// strike is told before step 63.
fn config(level: usize, data: &Data) -> String {
    let table: toml::Table = CONFIG.parse().expect("the config parses");
    let whole = serde_json::to_value(table).expect("toml to json");
    let mut value = whole["env"]["args"]["settings"].clone();
    for (key, file) in [("clip", WALK_FILE), ("punch", PUNCH_FILE)] {
        let bytes = std::fs::read(data.path().join(file)).expect("the clip");
        value[key] = file.into();
        value[format!("{key}_sha256")] = sha256_hex(&bytes).into();
    }
    value["data"] = data.path().to_string_lossy().into_owned().into();
    value["episode_seconds"] = 3.into();
    value["strike"]["pause_steps"] = serde_json::json!([63, 63]);
    value["curriculum"] = serde_json::json!({"level": level, "levels": LEVELS});
    value.to_string()
}

// AC: MP-12.1
#[test]
fn every_level_passes_the_conformance_check() {
    let body = human();
    let data = Data::holding(&[(WALK_FILE, &walk(&body)), (PUNCH_FILE, &guard_punch(&body))]);
    for level in 1..=LEVELS {
        let factory = factory_at(&config(level, &data), &root()).expect("the factory builds");
        conformance::check(&factory).expect("the environment keeps its promises");
        // The check plays 64 steps, so it sees a strike that is told.
        let mut env = factory(0).expect("an environment");
        let mut buffers = buffers();
        env.reset(0, &mut buffers.observation).expect("reset");
        for _ in 0..63 {
            env.step(
                &NO_CORRECTION,
                &mut buffers.observation,
                &mut buffers.rewards,
            )
            .expect("step");
        }
        assert_eq!(buffers.observation[183].to_bits(), 1.0_f32.to_bits());
    }
}

// AC: MP-12.1
#[test]
fn the_factory_names_what_it_refuses() {
    let error = factory_at("{}", &root()).err().expect("refused");
    assert!(error.to_string().contains("curriculum"), "{error}");
    let refused = |level, edit: fn(&mut Settings)| {
        let mut settings = committed();
        edit(&mut settings);
        match Task::new(settings, level, files()).err() {
            Some(TaskError::Settings { key, .. }) => key,
            other => panic!("not a settings error: {other:?}"),
        }
    };
    assert_eq!(refused(0, |_| ()), "curriculum.level");
    assert_eq!(refused(5, |_| ()), "curriculum.level");
    assert_eq!(refused(1, |s| s.episode_seconds = 0.99), "episode_seconds");
    // 20 s of 1.2 m/s are 24 m, so 12 m to each side, and 4 m to spare.
    assert_eq!(refused(1, |s| s.ground_size = 31.5), "ground_size");
    assert_eq!(
        refused(1, |s| s.strike.part = "head".to_owned()),
        "strike.part"
    );
}

// AC: MP-12.1
#[test]
fn a_level_has_its_share_of_the_helper() {
    let full = committed().helper;
    for (level, factor) in [(1, 1.0_f32), (2, 0.6), (3, 0.3), (4, 0.2)] {
        let task = Task::new(committed(), level, files()).expect("a task");
        let helper = task.helper().expect("a helper");
        let mut env = env(level, |_| ());
        buffers().reset(&mut env, 1);
        assert_eq!(env.stage().expect("a stage").scene.helper, Some(helper));
        for (found, full) in [
            (helper.max_up_force, full.max_up_force),
            (helper.max_side_force, full.max_side_force),
            (helper.max_upright_torque, full.max_upright_torque),
        ] {
            assert!((found - full * factor).abs() < 1e-3, "level {level}");
        }
        assert!((helper.stiffness - full.stiffness).abs() < f32::EPSILON);
    }
}

fn plans(env: &StrikeEnv) -> Vec<Planned> {
    let strikes = env.goal().expect("a goal");
    strikes.iter().map(|strike| strike.planned).collect()
}

// AC: MP-12.1
#[test]
fn the_draws_come_in_the_order_body_delay_time_strikes() {
    let settings = committed();
    let mut env = env(2, |_| ());
    for seed in [3, 12345] {
        buffers().reset(&mut env, seed);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let ranges = BodyRanges {
            friction: settings.friction,
            mass_scale: settings.mass_scale,
            motor_scale: settings.motor_scale,
        };
        let drawn = randomise::body(&human(), &ranges, &mut rng).expect("a body");
        let delay = settings.delay_steps.draw(&mut rng);
        // The synthetic walk lasts 1 s.
        let time = Range::new(0.0, 1.0).draw(&mut rng);
        let strike_draws = Draws {
            pause: settings.strike.pause_steps,
            notice: settings.strike.notice_steps,
            r#box: settings.strike.r#box,
        };
        let strikes = draw(&strike_draws, 1200, &mut rng);

        let stage = env.stage().expect("a stage");
        assert_eq!(stage.body, drawn.body);
        assert_eq!(env.delay_steps(), Some(delay));
        let clips = stage.scene.clips.as_ref().expect("clips");
        assert!((f64::from(clips[0].from.expect("a time")) - time).abs() < 1e-6);
        assert_eq!(plans(&env), strikes);
        // The walk, a punch for each strike and the guard after the last one.
        assert!([1, 2].contains(&(clips.len() - strikes.len())), "{clips:?}");
        assert_eq!(clips[1..], layers(&strikes, &punch(&settings), 1200));
        assert_eq!(clips.len(), stage.clips.len());
        let Ground::Flat { friction } = stage.scene.ground else {
            panic!("the ground is flat")
        };
        assert_eq!(friction.to_bits(), drawn.friction.to_bits());
        assert!(stage.scene.shoves.is_none());
        assert_eq!(
            (stage.scene.name.as_str(), stage.scene.seed),
            ("strike", seed)
        );
        assert_eq!(stage.scene.steps, 1200);
    }
}

// AC: MP-12.1
#[test]
fn the_seed_alone_decides_the_strikes_and_their_targets() {
    let mut one = env(1, |_| ());
    let mut other = env(1, |_| ());
    let [mut a, mut b] = [buffers(), buffers()];
    b.reset(&mut other, 6);
    for step in 0..40 {
        b.step(&mut other, &wave(step));
    }
    a.reset(&mut one, 5);
    assert_ne!(one.goal(), other.goal());
    b.reset(&mut other, 5);
    assert_eq!(one.goal(), other.goal());
    // Whatever the doll does, the targets stay: the fist of the track and the offset.
    for step in 0..40 {
        a.step(&mut one, &wave(step));
        b.step(&mut other, &NO_CORRECTION);
    }
    assert_ne!(one.last_step().parts, other.last_step().parts);
    assert_eq!(one.goal(), other.goal());
    let stage = one.stage().expect("a stage");
    let driver = one.driver().expect("a driver");
    let hand = stage.body.part_index("right_hand").expect("a hand");
    for strike in one.goal().expect("a goal") {
        let clip = moment(driver, &stage.body, driver.end_of(strike.planned.due));
        let fist = clip.expect("a moment").parts[hand].position;
        let away = vec3(strike.target) - vec3(fist);
        let error = (away - DVec3::from(strike.planned.offset)).length();
        assert!(error < 1e-5, "{error} m");
    }
}

/// The five numbers of the strike in an observation.
fn told(observation: &[f32]) -> &[f32] {
    &observation[183..]
}

// AC: MP-12.1
#[test]
fn a_correction_of_zero_is_the_doll_of_p08_over_two_strikes() {
    let strikes = [
        planned(100, 7, [0.1, 0.1, 0.0]),
        planned(240, 36, [-0.2, 0.0, 0.1]),
    ];
    let stage = laid_over(walk_scene(), &files(), &strikes, 300);
    let played = p08(&stage);
    let steps = played.episode.steps();
    assert_eq!(steps.len(), 300);
    let mut env = env(1, |_| ());
    let mut buffers = buffers();
    env.reset_to_plan(stage, strikes.to_vec(), &mut buffers.observation)
        .expect("reset");
    assert_eq!(plans(&env), strikes);
    assert_eq!(env.start(), played.episode.header().start);
    let mut seen = 0;
    for (place, expected) in steps.iter().enumerate() {
        let next = u32::try_from(place).expect("a step");
        let strike = strikes
            .iter()
            .find(|strike| (strike.told_from()..=strike.due + 1).contains(&next));
        let own = term(&env, &buffers.observation, "strike_told")[0];
        assert_eq!(own > 0.0, strike.is_some(), "before step {next}");
        seen += u32::from(strike.is_some());
        let outcome = buffers.step(&mut env, &NO_CORRECTION);
        assert!(bits(env.last_step()) == bits(expected), "step {place}");
        let paid = reward(&env, &buffers.rewards, "strike_speed") > 0.0;
        let near = strikes.iter().any(|strike| next.abs_diff(strike.due) <= 1);
        assert_eq!(paid, near, "step {place}");
        assert_eq!(outcome == Outcome::Running, place < 299, "step {place}");
    }
    assert_eq!(seen, 8 + 37);
    assert_eq!(played.episode.end().reason, EndReason::Finished);
    assert_eq!(env.ending(), Some(Ending::Survived));
}

/// Plays `env`, which was just reset, without corrections to its end; gives the number of steps.
fn to_the_end(env: &mut StrikeEnv, buffers: &mut Buffers) -> u32 {
    for step in 1..=1200 {
        if buffers.step(env, &NO_CORRECTION) != Outcome::Running {
            return step;
        }
    }
    panic!("the episode has no end")
}

/// Limits that a falling doll does not reach.
fn never_lost(settings: &mut Settings) {
    settings.lost.distance = 1e6;
    settings.lost.below = 1e6;
    settings.lost.angle = 10.0;
}

// AC: MP-12.1
#[test]
fn a_fall_and_being_lost_end_an_episode() {
    let mut falling = env(1, |s| {
        never_lost(s);
        s.helper.max_up_force = 0.0;
        s.helper.max_side_force = 0.0;
        s.helper.max_upright_torque = 0.0;
    });
    let mut lost = env(1, |s| s.lost.distance = 1e-6);
    for (env, ending) in [(&mut falling, Ending::Fell), (&mut lost, Ending::Lost)] {
        let mut buffers = buffers();
        buffers.reset(env, 2);
        assert!(to_the_end(env, &mut buffers) < 1200);
        assert_eq!(env.ending(), Some(ending));
        assert!((reward(env, &buffers.rewards, "fall") + 50.0).abs() < 1e-4);
    }
}

// AC: MP-12.1
#[test]
fn a_missed_strike_does_not_end_an_episode_and_its_length_does() {
    let mut env = env(1, |s| {
        stiffer(s);
        s.episode_seconds = 5.0;
    });
    let mut buffers = buffers();
    // The first seed with a target far from the clip's fist, which the doll follows.
    let seed = (0..100).find(|&seed| {
        buffers.reset(&mut env, seed);
        let [x, y, _] = plans(&env)[0].offset;
        x.hypot(y) > 0.3
    });
    buffers.reset(&mut env, seed.expect("a far target"));
    let due = plans(&env)[0].due;
    for step in 0..300 {
        let outcome = buffers.step(&mut env, &NO_CORRECTION);
        if step == due {
            let paid = reward(&env, &buffers.rewards, "strike_position");
            assert!(paid < 20.0 * (-1.0_f32).exp(), "a miss: {paid}");
        }
        assert_eq!(outcome == Outcome::Truncated, step == 299, "step {step}");
        assert_eq!(outcome == Outcome::Running, step < 299, "step {step}");
    }
    assert_eq!(env.ending(), Some(Ending::Survived));
}

/// Plays a second of `env`, which was just reset: no strike is told and none is paid.
fn no_strike(env: &mut StrikeEnv, buffers: &mut Buffers) {
    assert_eq!(env.goal().expect("a goal").as_slice(), []);
    for step in 0..60 {
        assert_eq!(told(&buffers.observation), [0.0; 5], "step {step}");
        let outcome = buffers.step(env, &NO_CORRECTION);
        assert_eq!(buffers.rewards[14..], [0.0; 2], "step {step}");
        assert_eq!(outcome == Outcome::Running, step < 59, "step {step}");
    }
    assert_eq!(told(&buffers.observation), [0.0; 5]);
    assert_eq!(env.ending(), Some(Ending::Survived));
}

// AC: MP-12.1
#[test]
fn an_episode_too_short_for_a_strike_plays_without_one() {
    let mut env = env(1, |s| {
        stiffer(s);
        s.episode_seconds = 1.0;
    });
    let mut buffers = buffers();
    buffers.reset(&mut env, 1);
    let clips = env.stage().expect("a stage").scene.clips.as_ref();
    assert_eq!(clips.expect("clips").len(), 2, "the walk and the guard");
    no_strike(&mut env, &mut buffers);
}

// AC: MP-12.1
#[test]
fn an_episode_whose_last_guard_would_begin_after_the_end_plays_to_it() {
    let strikes = [planned(100, 7, [0.0; 3])];
    let stage = laid_over(walk_scene(), &files(), &strikes, 131);
    assert_eq!(stage.clips.len(), 2);
    let mut env = env(1, |_| ());
    let mut buffers = buffers();
    env.reset_to_plan(stage, strikes.to_vec(), &mut buffers.observation)
        .expect("reset");
    assert_eq!(to_the_end(&mut env, &mut buffers), 131);
    assert_eq!(env.ending(), Some(Ending::Survived));
}

// AC: MP-12.1
#[test]
fn a_plan_that_does_not_fit_its_stage_is_refused() {
    let strikes = vec![planned(100, 7, [0.0; 3])];
    let stage = laid_over(
        Scene {
            name: "short".to_owned(),
            ..walk_scene()
        },
        &files(),
        &strikes,
        100,
    );
    let mut env = env(1, |_| ());
    let error = env
        .reset_to_plan(stage, strikes, &mut buffers().observation)
        .expect_err("due after the end");
    assert!(error.to_string().contains("`short`"), "{error}");
}
