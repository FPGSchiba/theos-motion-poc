//! The stages of the imitation task: what a seed and a level put into the scene (spec §5.2, §5.6),
//! and a reset to a given stage (§5.8). The clip is the synthetic walk.

use motion_env::Outcome;
use motion_formats::ground::Ground;
use motion_formats::scene::{HelperSettings, Pose, Scene, Start};
use motion_tasks::imitation::Ending;
use motion_tasks::imitation::settings::CELL;
use motion_tasks::randomise::{self, BodyRanges, total_mass};
use motion_tasks::{Range, StepRange};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::imitation::{Buffers, NO_CORRECTION, env, settings, stage};
use crate::synthetic::{human, walk_scene};

const SEEDS: u64 = 100;
/// The length of the synthetic walk, in s.
const CYCLE: f64 = 1.0;

/// The time in the clip the scene begins at, in s.
fn from(scene: &Scene) -> f64 {
    let clip = &scene.clips.as_ref().expect("a clip")[0];
    f64::from(clip.from.expect("a time"))
}

// AC: MP-10.1
#[test]
fn the_draws_come_in_the_order_of_the_plan() {
    // Decision 3: body, delay, ground height, ground seed, time in the clip, shoves.
    let mut env = env(5, |_| ());
    let mut buffers = Buffers::new();
    buffers.reset(&mut env, 12345);
    let settings = settings(|_| ());
    let mut rng = ChaCha8Rng::seed_from_u64(12345);
    let ranges = BodyRanges {
        friction: settings.friction,
        mass_scale: settings.mass_scale,
        motor_scale: settings.motor_scale,
    };
    let body = randomise::body(&human(), &ranges, &mut rng).expect("a body");
    let delay = settings.delay_steps.draw(&mut rng);
    let height = settings.levels[4].ground_height.draw(&mut rng);
    let ground_seed: u64 = rng.random();
    let time = Range::new(0.0, CYCLE).draw(&mut rng);
    let gap = settings.shove_interval.draw(&mut rng);

    let stage = env.stage().expect("a stage");
    assert_eq!(stage.body, body.body);
    assert_eq!(env.delay_steps(), Some(delay));
    let Ground::Bumpy {
        height: found,
        seed,
        ..
    } = stage.scene.ground
    else {
        panic!("level 5 has bumps")
    };
    assert_eq!(seed, ground_seed);
    assert!((f64::from(found) - height).abs() < 1e-6);
    assert!((from(&stage.scene) - time).abs() < 1e-6);
    let first = &stage.scene.shoves.as_ref().expect("shoves")[0];
    assert!((f64::from(first.start_step) - (gap * 60.0).floor()).abs() < 1e-9);
}

// AC: MP-10.1
#[test]
fn the_time_in_the_clip_is_spread_over_the_whole_cycle() {
    let mut env = env(1, |_| ());
    let mut buffers = Buffers::new();
    let times: Vec<f64> = (0..500)
        .map(|seed| {
            buffers.reset(&mut env, seed);
            from(&env.stage().expect("a stage").scene)
        })
        .collect();
    let least = times.iter().copied().fold(f64::INFINITY, f64::min);
    let most = times.iter().copied().fold(0.0, f64::max);
    assert!((0.0..0.02 * CYCLE).contains(&least), "{least}");
    assert!(most > 0.98 * CYCLE && most <= CYCLE, "{most}");
}

/// Checks the ground of `scene` and gives its friction.
fn check_ground(scene: &Scene, heights: [f64; 2]) -> f32 {
    match scene.ground {
        Ground::Flat { friction } => {
            assert!(heights[0] <= 0.0, "seed {} is flat", scene.seed);
            friction
        }
        Ground::Bumpy {
            friction,
            height,
            cell,
            size,
            ..
        } => {
            assert!(height > 0.0, "a height of 0 is flat ground");
            let height = f64::from(height);
            assert!(height >= heights[0] - 1e-6 && height <= heights[1] + 1e-6);
            assert_eq!(cell.to_bits(), CELL.to_bits());
            assert_eq!(cell.to_bits(), 0.25_f32.to_bits());
            assert_eq!(size.to_bits(), 48.0_f32.to_bits());
            friction
        }
    }
}

/// The helper of `scene` is `full` with its three limits times `factor`, and none at 0.
fn check_helper(scene: &Scene, full: &HelperSettings, factor: f32) {
    let Some(helper) = &scene.helper else {
        assert!(factor <= 0.0, "a helper is missing");
        return;
    };
    assert!(factor > 0.0, "a helper at factor 0");
    let close = |a: f32, b: f32| assert!((a - b).abs() < 1e-3, "{a} {b}");
    close(helper.max_up_force, full.max_up_force * factor);
    close(helper.max_side_force, full.max_side_force * factor);
    close(helper.max_upright_torque, full.max_upright_torque * factor);
    let springs = HelperSettings {
        max_up_force: full.max_up_force,
        max_side_force: full.max_side_force,
        max_upright_torque: full.max_upright_torque,
        ..*helper
    };
    assert_eq!(&springs, full);
}

/// Checks the scenes of 100 seeds of `level` against its row of §5.6: heights, shoves, factor.
fn check_level(level: usize, heights: [f64; 2], speeds: Option<[f64; 2]>, factor: f32) {
    let mut env = env(level, |_| ());
    let full = settings(|_| ()).helper;
    let mut buffers = Buffers::new();
    let mut fastest: f64 = 0.0;
    for seed in 0..SEEDS {
        buffers.reset(&mut env, seed);
        let stage = env.stage().expect("a stage");
        let friction = check_ground(&stage.scene, heights);
        assert!((0.6..=1.0).contains(&friction), "{friction}");
        for part in &stage.body.parts {
            assert_eq!(part.friction.to_bits(), friction.to_bits(), "{}", part.name);
        }
        check_helper(&stage.scene, &full, factor);
        let Some([low, high]) = speeds else {
            assert!(stage.scene.shoves.is_none(), "level {level} has no shoves");
            continue;
        };
        let mass = total_mass(&stage.body);
        for shove in stage.scene.shoves.as_ref().expect("20 s have a shove") {
            let [x, y, z] = shove.force.map(f64::from);
            let speed = x.hypot(z) * f64::from(shove.steps) / 60.0 / mass;
            assert!(speed >= low - 1e-4 && speed <= high + 1e-4, "{speed}");
            assert!(y == 0.0 && shove.part == "chest");
            fastest = fastest.max(speed);
        }
    }
    if let Some([_, high]) = speeds {
        assert!(fastest > 0.9 * high, "the fastest shove had {fastest} m/s");
    }
}

// AC: MP-10.2
#[test]
fn level_1_is_flat_with_the_whole_helper_and_no_shoves() {
    check_level(1, [0.0, 0.0], None, 1.0);
}

// AC: MP-10.2
#[test]
fn level_2_has_low_bumps() {
    check_level(2, [0.0, 0.025], None, 1.0);
}

// AC: MP-10.2
#[test]
fn level_3_has_the_bumps_of_r3() {
    check_level(3, [0.02, 0.05], None, 1.0);
}

// AC: MP-10.2
#[test]
fn level_4_has_soft_shoves() {
    check_level(4, [0.02, 0.05], Some([0.3, 0.8]), 1.0);
}

// AC: MP-10.2
#[test]
fn level_5_has_the_shoves_of_r3() {
    check_level(5, [0.02, 0.05], Some([0.3, 1.5]), 1.0);
}

// AC: MP-10.2
#[test]
fn levels_6_to_8_take_the_helper_down() {
    for (level, factor) in [(6, 0.8), (7, 0.6), (8, 0.45)] {
        check_level(level, [0.02, 0.05], Some([0.3, 1.5]), factor);
    }
}

// AC: MP-10.2
#[test]
fn levels_9_to_12_take_the_helper_away() {
    for (level, factor) in [(9, 0.3), (10, 0.2), (11, 0.1), (12, 0.0)] {
        check_level(level, [0.02, 0.05], Some([0.3, 1.5]), factor);
    }
}

// AC: MP-10.3
#[test]
fn a_given_stage_is_played_as_it_is_without_delay() {
    let mut env = env(12, |s| s.delay_steps = StepRange::new(1, 1));
    let mut buffers = Buffers::new();
    buffers.reset(&mut env, 4);
    assert_eq!(env.delay_steps(), Some(1));
    let given = stage(Scene {
        steps: 5,
        ..walk_scene()
    });
    env.reset_to(given.clone(), &mut buffers.observation)
        .expect("reset");
    let played = env.stage().expect("a stage");
    assert_eq!(played.scene, given.scene, "level 12 took the helper");
    assert_eq!(played.body, given.body);
    assert_eq!(env.delay_steps(), Some(0));
    assert!(buffers.observation.iter().all(|x| x.is_finite()));
    let outcomes: Vec<Outcome> = (0..5)
        .map(|_| buffers.step(&mut env, &NO_CORRECTION))
        .collect();
    assert!(env.last_step().helper.force[1] > 0.0, "the helper lifts");
    assert_eq!(outcomes[..4], [Outcome::Running; 4]);
    assert_eq!(outcomes[4], Outcome::Truncated, "the scene has 5 steps");
    assert_eq!(env.ending(), Some(Ending::Survived));
}

// AC: MP-10.3
#[test]
fn a_stage_without_a_clip_or_with_another_body_is_refused() {
    let mut env = env(1, |_| ());
    let mut buffers = Buffers::new();
    let observation = &mut buffers.observation;
    let walk = walk_scene();
    let mut empty = stage(Scene {
        clips: None,
        start: Start {
            pose: Pose::Rest,
            ..walk.start.clone()
        },
        ..walk_scene()
    });
    empty.clips.clear();
    let error = env.reset_to(empty, observation).expect_err("no clip");
    assert!(error.to_string().contains("clip"), "{error}");
    let mut other = stage(walk_scene());
    let joints = &mut other.body.joints;
    let joint = joints.iter_mut().find(|joint| joint.axes.len() > 1);
    joint.expect("a joint with two axes").axes.pop();
    let error = env.reset_to(other, observation).expect_err("another body");
    assert!(error.to_string().contains("axes"), "{error}");
    assert!(env.reset_to(stage(walk_scene()), &mut [0.0; 3]).is_err());
    env.reset_to(stage(walk_scene()), observation)
        .expect("the walk itself is fine");
}
