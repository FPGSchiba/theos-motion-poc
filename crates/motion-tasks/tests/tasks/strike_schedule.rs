//! The strikes of an episode: when they are told and due, where their targets are, and how the punch is
//! laid over the walk for them. The clips are synthetic, but for a test that is ignored without the real
//! ones.

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::DVec3;
use motion_clips::ClipSampler;
use motion_clips::rotation::vec3;
use motion_drive::{Driver, LoadedClip, Stage};
use motion_formats::scene::Scene;
use motion_formats::strike::Attempt;
use motion_sim::settings::standard;
use motion_tasks::strike::files::Files;
use motion_tasks::strike::schedule::{
    AFTER_STEPS, Draws, Planned, Punch, Strike, draw, layers, placed,
};
use motion_tasks::strike::settings::{BOX, NOTICE, PAUSE, Settings};
use motion_tasks::tracking::reference::moment;
use motion_tasks::{Range, StepRange, TaskError};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::strike_files::{peaks, real};
use crate::strike_settings::committed;
use crate::synthetic::{guard_punch, human, walk, walk_scene};

const DRAWS: Draws = Draws {
    pause: PAUSE,
    notice: NOTICE,
    r#box: BOX,
};
/// The length of an episode in training, in steps.
const STEPS: u32 = 1200;

/// The human body with the synthetic walk and the synthetic punch from a guard.
pub(crate) fn files() -> Files {
    let body = human();
    let clip = |clip| LoadedClip {
        sampler: Arc::new(ClipSampler::new(&clip, &body).expect("a clip for the body")),
        sha256: "0".repeat(64),
    };
    Files {
        walk: clip(walk(&body)),
        punch: clip(guard_punch(&body)),
        body,
    }
}

pub(crate) fn planned(due: u32, notice: u32, offset: [f64; 3]) -> Planned {
    Planned {
        due,
        notice,
        offset,
    }
}

fn drawn(seed: u64) -> Vec<Planned> {
    draw(&DRAWS, STEPS, &mut ChaCha8Rng::seed_from_u64(seed))
}

/// The punch as `settings` say.
pub(crate) fn punch(settings: &Settings) -> Punch<'_> {
    Punch {
        file: &settings.punch,
        hold_frame: settings.strike.hold_frame,
        peak_frame: settings.strike.peak_frame,
    }
}

/// `base`, which plays the walk of `files` alone, with the punches of `strikes` laid over it, in an
/// episode of `steps`.
pub(crate) fn laid_over(base: Scene, files: &Files, strikes: &[Planned], steps: u32) -> Stage {
    let settings = committed();
    let layers = layers(strikes, &punch(&settings), steps);
    let mut loaded = vec![files.walk.clone()];
    loaded.extend(layers.iter().map(|_| files.punch.clone()));
    let mut clips = base.clips.expect("the walk");
    clips.truncate(1);
    clips.extend(layers);
    Stage {
        scene: Scene {
            clips: Some(clips),
            steps,
            ..base
        },
        body: files.body.clone(),
        clips: loaded,
    }
}

// AC: MP-12.1
#[test]
fn over_many_seeds_every_notice_occurs_and_the_steps_keep_their_ranges() {
    let mut notices = BTreeSet::new();
    let mut count = 0_u32;
    for seed in 0..2000 {
        let strikes = drawn(seed);
        let mut last = 0;
        for strike in &strikes {
            let pause = strike.told_from() - last;
            assert!((75..=150).contains(&pause), "seed {seed}: {strikes:?}");
            assert_eq!(strike.told_from() + strike.notice, strike.due + 1);
            assert!(strike.due + 30 < STEPS, "seed {seed}: {strikes:?}");
            notices.insert(strike.notice);
            last = strike.due;
            count += 1;
        }
        // Another one would have fitted if there were more room than the longest pause and notice take.
        assert!(last + 150 + 36 + 30 > STEPS, "seed {seed}: {strikes:?}");
    }
    assert_eq!(notices, (7..=36).collect());
    let mean = f64::from(count) / 2000.0;
    eprintln!("{mean} strikes in 20 s");
    assert!((7.0..=10.0).contains(&mean), "{mean} strikes in 20 s");
}

// AC: MP-12.1
#[test]
fn the_targets_fill_the_box_and_do_not_leave_it() {
    let offsets: Vec<[f64; 3]> = (0..2000)
        .flat_map(drawn)
        .map(|strike| strike.offset)
        .collect();
    for (axis, side) in BOX.into_iter().enumerate() {
        let along = || offsets.iter().map(|offset| offset[axis]);
        let least = along().fold(f64::INFINITY, f64::min);
        let most = along().fold(f64::NEG_INFINITY, f64::max);
        assert!((-side..=-0.98 * side).contains(&least), "{axis}: {least}");
        assert!((0.98 * side..=side).contains(&most), "{axis}: {most}");
    }
}

// AC: MP-12.1
#[test]
fn a_strike_is_drawn_as_pause_notice_and_offset() {
    let mut rng = ChaCha8Rng::seed_from_u64(8);
    let mut last = 0;
    for strike in drawn(8) {
        let pause = PAUSE.draw(&mut rng);
        let notice = NOTICE.draw(&mut rng);
        let offset = BOX.map(|side| Range::new(-side, side).draw(&mut rng));
        last += pause + notice - 1;
        assert_eq!(strike, planned(last, notice, offset));
    }
}

// AC: MP-12.1
#[test]
fn a_strike_fits_when_30_whole_steps_follow_the_due_one() {
    let draws = Draws {
        pause: StepRange::new(75, 75),
        notice: StepRange::new(7, 7),
        r#box: BOX,
    };
    assert_eq!(AFTER_STEPS, 30);
    let count = |steps| draw(&draws, steps, &mut ChaCha8Rng::seed_from_u64(1)).len();
    // The first is due at step 81, the second at step 162.
    for (steps, strikes) in [(1, 0), (111, 0), (112, 1), (192, 1), (193, 2)] {
        assert_eq!(count(steps), strikes, "{steps} steps");
    }
}

/// The `start_step` and the `until_step` of the punches of `strikes`.
fn times(strikes: &[Planned], steps: u32) -> Vec<(u32, u32)> {
    let settings = committed();
    layers(strikes, &punch(&settings), steps)
        .iter()
        .map(|layer| {
            assert_eq!(layer.file, settings.punch);
            let hold = layer.hold.expect("a hold");
            let from = layer.from.expect("a time");
            assert_eq!(from.to_bits(), hold.at.to_bits());
            assert!((f64::from(from) - 32.0 / 60.0).abs() < 1e-7);
            (layer.start_step, hold.until_step)
        })
        .collect()
}

// AC: MP-12.1
#[test]
fn each_punch_is_held_until_4_steps_before_its_due_step() {
    let strike = |due| planned(due, 7, [0.0; 3]);
    assert_eq!(
        times(&[strike(100), strike(250)], 400),
        [(0, 96), (148, 246), (298, 402)]
    );
    // The guard after the last punch would start at step 408, or just at the end.
    assert_eq!(times(&[strike(360)], 400), [(0, 356)]);
    assert_eq!(times(&[strike(352)], 400), [(0, 348)]);
    assert_eq!(times(&[strike(351)], 400), [(0, 347), (399, 402)]);
    assert_eq!(times(&[], 400), [(0, 402)]);
}

/// The peaks of the reference with `files` are in the due steps of 20 seeds.
fn check_peaks(files: &Files) {
    for seed in 0..20 {
        let strikes = drawn(seed);
        let attempts: Vec<Attempt> = strikes
            .iter()
            .map(|strike| Attempt {
                part: "right_hand".to_owned(),
                first_step: strike.told_from(),
                last_step: strike.due + 15,
            })
            .collect();
        let due: Vec<u32> = strikes.iter().map(|strike| strike.due).collect();
        let stage = laid_over(walk_scene(), files, &strikes, STEPS);
        assert_eq!(peaks(&stage, &attempts), due, "seed {seed}");
    }
}

// AC: MP-12.1
#[test]
fn the_reference_is_fastest_in_every_due_step() {
    check_peaks(&files());
}

// AC: MP-12.1
#[test]
#[ignore = "needs data"]
fn the_reference_of_the_real_clips_is_fastest_in_every_due_step() {
    check_peaks(&real().0);
}

/// The driver of an episode of 400 steps with `strikes` and the synthetic clips.
fn driver(strikes: &[Planned]) -> Driver {
    let stage = laid_over(walk_scene(), &files(), strikes, 400);
    Driver::new(&stage, &standard()).expect("a driver")
}

fn place(strikes: &[Planned]) -> Result<Vec<Strike>, Box<TaskError>> {
    let body = human();
    let hand = body.part_index("right_hand").expect("a hand");
    placed(strikes, &driver(strikes), &body, hand).map_err(Box::new)
}

// AC: MP-12.1
#[test]
fn a_target_is_the_place_of_the_clips_fist_at_the_due_time_plus_the_offset() {
    let body = human();
    let strikes = [
        planned(100, 7, [0.1, -0.2, 0.05]),
        planned(250, 36, [0.0; 3]),
    ];
    let driver = driver(&strikes);
    let hand = body.part_index("right_hand").expect("a hand");
    let pelvis = body.pelvis().expect("a pelvis");
    let found = place(&strikes).expect("strikes");
    assert_eq!(found.len(), 2);
    for (strike, found) in strikes.iter().zip(found) {
        assert_eq!(found.planned, *strike);
        // The end of step `due`.
        let end = f64::from(strike.due + 1) / 60.0;
        let clip = moment(&driver, &body, end).expect("a moment").parts;
        let away = vec3(found.target) - vec3(clip[hand].position);
        let error = (away - DVec3::from(strike.offset)).length();
        assert!(error < 1e-6, "{error} m");
        let speed = (vec3(clip[hand].velocity) - vec3(clip[pelvis].velocity)).length();
        assert!((found.speed - speed).abs() < 1e-6);
        assert!((5.0..9.0).contains(&found.speed), "{} m/s", found.speed);
    }
}

// AC: MP-12.1
#[test]
fn strikes_that_do_not_fit_the_episode_are_refused() {
    let strike = |due, notice| planned(due, notice, [0.0; 3]);
    place(&[strike(399, 7)]).expect("due in the last step");
    // Due after the end, told before the start, and told while the one before still is.
    for strikes in [
        vec![strike(400, 7)],
        vec![strike(100, 102)],
        vec![strike(100, 7), strike(170, 70)],
    ] {
        let error = place(&strikes).expect_err("must be refused");
        assert!(matches!(*error, TaskError::Stage { .. }), "{error}");
    }
    place(&[strike(100, 101), strike(170, 69)]).expect("one after the other");
}
