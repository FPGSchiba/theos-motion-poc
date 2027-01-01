//! The files of a strike run: the body, the walk and the punch, held to their hashes and to what the
//! settings say of them, and the peak of the punch where the settings have it. The clips are synthetic;
//! the test of the real ones is ignored without them (`motion fetch-clips`; the data folder is
//! `MOTION_DATA`, or `data` in the repository).

use motion_drive::clips::sha256_hex;
use motion_drive::episode::{self, Setup};
use motion_drive::{Driver, Stage};
use motion_formats::clip::Clip;
use motion_formats::episode::{EndReason, Step};
use motion_formats::scene::{Hold, Scene, SceneClip};
use motion_formats::strike::Attempt;
use motion_metrics::{DETECTION, Episode, report};
use motion_sim::NO_HELPER;
use motion_sim::settings::standard;
use motion_tasks::TaskError;
use motion_tasks::imitation::reference::{moment, targets};
use motion_tasks::strike::files::Files;
use motion_tasks::strike::settings::Settings;

use crate::imitation_settings::key_of;
use crate::strike_settings::committed;
use crate::synthetic::{Data, WALK_FILE, guard_punch, human, root, walk, walk_scene};

const PUNCH_FILE: &str = "clips/guard_punch.clip.json";

/// The committed settings with the synthetic clips `walk` and `punch`, and the folder that has them.
fn setup(walk: &Clip, punch: &Clip) -> (Data, Settings) {
    let data = Data::holding(&[(WALK_FILE, walk), (PUNCH_FILE, punch)]);
    let hash = |file| sha256_hex(&std::fs::read(data.path().join(file)).expect("the clip"));
    let mut settings = committed();
    settings.data = data.path().to_string_lossy().into_owned();
    settings.clip = WALK_FILE.to_owned();
    settings.clip_sha256 = hash(WALK_FILE);
    settings.punch = PUNCH_FILE.to_owned();
    settings.punch_sha256 = hash(PUNCH_FILE);
    (data, settings)
}

fn load(settings: &Settings) -> Result<Files, Box<TaskError>> {
    Files::load(settings, &root()).map_err(Box::new)
}

/// The files of the committed config, with the real clips, and its settings.
pub(crate) fn real() -> (Files, Settings) {
    let mut settings = committed();
    if let Some(data) = std::env::var_os("MOTION_DATA") {
        settings.data = data.to_string_lossy().into_owned();
    }
    (load(&settings).expect("the real files"), settings)
}

/// The key at fault with the synthetic walk and guard punch, after `edit`.
fn refused(edit: impl FnOnce(&mut Settings)) -> String {
    let body = human();
    let (_data, mut settings) = setup(&walk(&body), &guard_punch(&body));
    edit(&mut settings);
    key_of(*load(&settings).expect_err("must be refused"))
}

// AC: MP-12.1
#[test]
fn the_body_and_both_clips_load() {
    let body = human();
    let (_data, settings) = setup(&walk(&body), &guard_punch(&body));
    let files = load(&settings).expect("the files");
    assert_eq!(files.body, body);
    assert_eq!(files.walk.sha256, settings.clip_sha256);
    assert_eq!(files.punch.sha256, settings.punch_sha256);
}

// AC: MP-12.1
#[test]
fn a_changed_clip_names_the_key_of_its_hash() {
    let body = human();
    let (_data, settings) = setup(&walk(&body), &guard_punch(&body));
    let changed = |edit: fn(&mut Settings)| {
        let mut settings = settings.clone();
        edit(&mut settings);
        match *load(&settings).expect_err("must be refused") {
            TaskError::ClipChanged { key, .. } => key,
            other => panic!("not a changed clip: {other}"),
        }
    };
    assert_eq!(changed(|s| s.punch_sha256 = "0".repeat(64)), "punch_sha256");
    assert_eq!(changed(|s| s.clip_sha256 = "0".repeat(64)), "clip_sha256");
}

// AC: MP-12.1
#[test]
fn a_walk_that_ends_and_a_punch_that_does_not_are_refused() {
    let body = human();
    let (_data, settings) = setup(&guard_punch(&body), &guard_punch(&body));
    assert_eq!(key_of(*load(&settings).expect_err("refused")), "clip");
    let (_data, settings) = setup(&walk(&body), &walk(&body));
    assert_eq!(key_of(*load(&settings).expect_err("refused")), "punch");
}

// AC: MP-12.1
#[test]
fn a_punch_needs_half_a_second_after_the_hold() {
    // The guard punch has 144 steps of 1/60 s: 30 are left at frame 114.
    let body = human();
    let (_data, mut settings) = setup(&walk(&body), &guard_punch(&body));
    settings.strike.hold_frame = 114;
    settings.strike.peak_frame = 144;
    load(&settings).expect("half a second is left");
    settings.strike.peak_frame = 145;
    assert_eq!(
        key_of(*load(&settings).expect_err("refused")),
        "strike.peak_frame"
    );
    settings.strike.hold_frame = 115;
    assert_eq!(key_of(*load(&settings).expect_err("refused")), "punch");
}

// AC: MP-12.1
#[test]
fn the_part_that_strikes_is_a_striker() {
    for part in ["right_forearm", "nobody", ""] {
        assert_eq!(
            refused(|s| part.clone_into(&mut s.strike.part)),
            "strike.part"
        );
    }
}

/// The step in which the detector finds the peak of the punch of `files`, laid over the walk and held
/// as `settings` say, so that `peak_frame` falls on the end of step `due`. The reference is played, not
/// a doll.
fn peak(files: &Files, settings: &Settings, due: u32) -> u32 {
    let strike = &settings.strike;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a scene has times in single precision"
    )]
    let at = (f64::from(strike.hold_frame) / 60.0) as f32;
    let clip = |file: &str, from, hold| SceneClip {
        file: file.to_owned(),
        start_step: 0,
        from,
        hold,
    };
    let until_step = due + 1 - (strike.peak_frame - strike.hold_frame);
    let stage = Stage {
        scene: Scene {
            clips: Some(vec![
                clip(&settings.clip, None, None),
                clip(&settings.punch, Some(at), Some(Hold { at, until_step })),
            ]),
            steps: due + 40,
            ..walk_scene()
        },
        body: files.body.clone(),
        clips: vec![files.walk.clone(), files.punch.clone()],
    };
    // As in the evaluation, with the longest notice.
    let attempt = Attempt {
        part: strike.part.clone(),
        first_step: due + 1 - settings.strike.notice_steps.high,
        last_step: due + 15,
    };
    peaks(&stage, &[attempt])[0]
}

/// The step of the peak that the detector finds in each of `attempts` when the reference of `stage` is
/// played, not a doll.
pub(crate) fn peaks(stage: &Stage, attempts: &[Attempt]) -> Vec<u32> {
    let driver = Driver::new(stage, &standard()).expect("a driver");
    let step = |step| Step {
        step,
        parts: moment(&driver, &stage.body, driver.end_of(step))
            .expect("a moment")
            .parts,
        targets: targets(&driver, &stage.body, step),
        helper: NO_HELPER,
        contacts: Vec::new(),
        rewards: Vec::new(),
    };
    let setup = Setup {
        settings: &standard(),
        commit: "0123456789abcdef0123456789abcdef01234567",
        conditions: None,
    };
    let start = driver.start().expect("a start").expect("a clip start");
    let header = episode::header(stage, &setup, &start);
    let steps = (0..stage.scene.steps).map(step).collect();
    let played = Episode::new(header, steps, EndReason::Finished).expect("an episode");
    let found = report(&played, "reference", &DETECTION, Some(attempts)).expect("a report");
    assert_eq!(found.strikes.len(), attempts.len(), "{found:?}");
    found.strikes.iter().map(|strike| strike.step).collect()
}

// AC: MP-12.1
#[test]
fn the_guard_punch_peaks_at_the_frame_of_the_settings() {
    let body = human();
    let (_data, settings) = setup(&walk(&body), &guard_punch(&body));
    let files = load(&settings).expect("the files");
    for due in [81, 100, 133] {
        assert_eq!(peak(&files, &settings, due), due);
    }
}

// AC: MP-12.1
#[test]
#[ignore = "needs data"]
fn the_real_punch_peaks_at_the_frame_of_the_settings() {
    let (files, settings) = real();
    for due in [81, 100, 133] {
        assert_eq!(peak(&files, &settings, due), due);
    }
}
