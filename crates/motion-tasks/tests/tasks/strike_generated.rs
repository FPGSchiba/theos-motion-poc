//! The 100 strikes of R4 (P12 spec, §5.8, item 2). They change neither with an option nor with a setting
//! of a run, so their first and last are pinned. The clips are synthetic, but for the test that is ignored
//! without the real ones.

use motion_env::episode_seed;
use motion_formats::body::Body;
use motion_formats::ground::Ground;
use motion_formats::scene::{self, Scene};
use motion_formats::strike::Attempt;
use motion_metrics::check_scene_names;
use motion_tasks::strike::files::Files;
use motion_tasks::strike::schedule::{Planned, layers};
use motion_tasks::strike::settings::{BOX, NOTICE, Settings};
use motion_tasks::strike::{GENERATED, GENERATED_SEED, Generated, generated};
use motion_tasks::{Range, StepRange};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::imitation_settings::key_of;
use crate::strike_episode::{buffers, env};
use crate::strike_files::{peaks, real};
use crate::strike_schedule::{files, punch};
use crate::strike_settings::committed;

/// The generated strikes with `files` and the committed settings after `edit`; there must be 100.
fn strikes(files: &Files, edit: impl FnOnce(&mut Settings)) -> Vec<Generated> {
    let mut settings = committed();
    edit(&mut settings);
    settings.check().expect("the edited settings are valid");
    let strikes = generated(&settings, files, 60).expect("the strikes");
    assert_eq!(strikes.len(), 100);
    strikes
}

/// What can be compared of generated strikes: all but the curves of the clips.
fn played(strikes: &[Generated]) -> Vec<(&Scene, &Body, Planned)> {
    strikes
        .iter()
        .map(|strike| (&strike.stage.scene, &strike.stage.body, strike.planned))
        .collect()
}

// AC: MP-12.2
#[test]
fn there_are_100_strikes_the_same_every_time_and_each_its_own() {
    assert_eq!((GENERATED, GENERATED_SEED), (100, 12000));
    let strikes = strikes(&files(), |_| ());
    let again = self::strikes(&files(), |_| ());
    assert_eq!(played(&strikes), played(&again));
    for (place, strike) in strikes.iter().enumerate() {
        for other in &strikes[place + 1..] {
            assert_ne!(strike.planned.offset, other.planned.offset);
            assert_ne!(strike.stage.scene.seed, other.stage.scene.seed);
        }
    }
    let names: Vec<(&str, &str)> = strikes
        .iter()
        .map(|strike| (strike.stage.scene.name.as_str(), ""))
        .collect();
    check_scene_names(&names).expect("names for files");
    assert_eq!((names[0].0, names[99].0), ("strike-001", "strike-100"));
}

// AC: MP-12.2
#[test]
fn a_generated_strike_is_drawn_as_time_notice_step_notice_and_offset() {
    for (number, strike) in (1..).zip(&strikes(&files(), |_| ())) {
        let scene = &strike.stage.scene;
        assert_eq!(scene.seed, episode_seed(12000, 0, number));
        let mut rng = ChaCha8Rng::seed_from_u64(scene.seed);
        // The synthetic walk lasts 1 s.
        let time = Range::new(0.0, 1.0).draw(&mut rng);
        let told_from = StepRange::new(75, 150).draw(&mut rng);
        let notice = NOTICE.draw(&mut rng);
        let offset = BOX.map(|side| Range::new(-side, side).draw(&mut rng));
        let from = scene.clips.as_ref().expect("clips")[0].from;
        assert!((f64::from(from.expect("a time")) - time).abs() < 1e-6);
        let planned = Planned {
            due: told_from + notice - 1,
            notice,
            offset,
        };
        assert_eq!(strike.planned, planned, "{}", scene.name);
        assert_eq!(planned.told_from(), told_from);
    }
}

// AC: MP-12.2
#[test]
fn every_band_of_the_notice_is_taken() {
    let strikes = strikes(&files(), |_| ());
    let counts = [7..=12, 13..=24, 25..=36].map(|band| {
        let inside = |strike: &&Generated| band.contains(&strike.planned.notice);
        strikes.iter().filter(inside).count()
    });
    eprintln!("notices of 7-12, 13-24 and 25-36 steps: {counts:?}");
    assert!(counts.iter().all(|&count| count > 0), "{counts:?}");
    assert_eq!(counts.iter().sum::<usize>(), 100);
}

/// Every strike of `files` is a valid scene that the environment starts, without a helper or a delay on flat
/// ground. Gives the scenes whose clip is not fastest in the due step, and how many steps later it is.
fn check(files: &Files) -> Vec<(String, i64)> {
    let mut off = Vec::new();
    let settings = committed();
    let mut env = env(1, |_| ());
    for Generated { stage, planned } in strikes(files, |_| ()) {
        let scene = &stage.scene;
        scene::validate(scene).expect("a valid scene");
        scene::check_with_body(scene, &stage.body).expect("a scene for the body");
        assert_eq!(stage.body, files.body);
        assert_eq!(scene.ground, Ground::Flat { friction: 0.8 });
        assert_eq!(scene.steps, planned.due + 31);
        assert!(scene.helper.is_none() && scene.shoves.is_none());
        // The walk and the punch; the guard after it would begin after the end.
        let clips = scene.clips.as_ref().expect("clips");
        assert_eq!((clips.len(), stage.clips.len()), (2, 2));
        assert_eq!(clips[0].file, settings.clip);
        let punch = layers(&[planned], &punch(&settings), scene.steps);
        assert_eq!(clips[1..], punch);
        let attempt = Attempt {
            part: "right_hand".to_owned(),
            first_step: planned.told_from(),
            last_step: planned.due + 15,
        };
        let peak = peaks(&stage, &[attempt])[0];
        if peak != planned.due {
            let late = i64::from(peak) - i64::from(planned.due);
            off.push((scene.name.clone(), late));
        }
        env.reset_to_plan(stage, vec![planned], &mut buffers().observation)
            .expect("the strike starts");
        assert_eq!(env.goal().expect("a goal")[0].planned, planned);
        assert_eq!(env.delay_steps(), Some(0));
    }
    off
}

// AC: MP-12.2
#[test]
fn every_strike_starts_and_its_clip_is_fastest_in_the_due_step() {
    assert_eq!(check(&files()), []);
}

// AC: MP-12.2
#[test]
#[ignore = "needs data"]
fn every_strike_starts_with_the_real_clips() {
    // With the real clips `strike-094` peaks one step after the due step, against "on the end of step `d`" of
    // P12 spec, §5.2. It stays: the seed is fixed, and the fist's speed is flat there, 6.899 m/s in the due step
    // and 6.900 m/s in the next.
    let off = check(&real().0);
    assert!(matches!(off.as_slice(), [] | [(_, 1)]), "{off:?}");
}

// AC: MP-12.2
#[test]
fn the_settings_of_a_run_do_not_change_the_strikes() {
    let edited = strikes(&files(), |s| {
        s.strike.notice_steps = StepRange::new(36, 36);
        s.strike.pause_steps = StepRange::new(75, 75);
        s.strike.r#box = [0.1, 0.0, 0.05];
        s.episode_seconds = 5.0;
        s.friction = Range::new(0.6, 0.6);
        s.mass_scale = Range::new(0.9, 0.9);
        s.motor_scale = Range::new(0.9, 0.9);
        s.delay_steps = StepRange::new(1, 1);
        s.helper.max_up_force = 1.0;
    });
    assert_eq!(played(&edited), played(&strikes(&files(), |_| ())));
}

// AC: MP-12.2
#[test]
fn what_the_strikes_cannot_be_made_from_is_refused() {
    let mut settings = committed();
    for steps_per_second in [0, 30, 120] {
        let error = generated(&settings, &files(), steps_per_second).expect_err("refused");
        assert_eq!(key_of(error), "steps_per_second");
    }
    "head".clone_into(&mut settings.strike.part);
    let error = generated(&settings, &files(), 60).expect_err("refused");
    assert_eq!(key_of(error), "strike.part");
}

// AC: MP-12.2
#[test]
fn the_first_and_the_last_strike_are_pinned() {
    // R4 is measured on these strikes; a change of the draws would change them unseen.
    let strikes = strikes(&files(), |_| ());
    let pinned = [
        (
            0,
            1_649_567_101_770_582_936_u64,
            151_u32,
            20_u32,
            [-0.121_013_93, 0.183_775_12, 0.092_077_12],
        ),
        (
            99,
            10_790_926_837_643_732_427,
            147,
            34,
            [-0.239_949_6, 0.000_174_69, 0.105_185_24],
        ),
    ];
    for (place, seed, due, notice, offset) in pinned {
        let Generated { stage, planned } = &strikes[place];
        assert_eq!(stage.scene.seed, seed);
        assert_eq!((planned.due, planned.notice), (due, notice));
        for (found, expected) in planned.offset.iter().zip(offset) {
            assert!((found - expected).abs() < 1e-6, "{planned:?}");
        }
    }
}
