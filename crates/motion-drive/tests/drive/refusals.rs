//! What a sweep refuses before it runs. Every clip and scene is synthetic.

use motion_drive::DriveError;
use motion_drive::sweep::{Plan, Sweep};
use motion_formats::clip::Clip;
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::{Pose, Scene};
use motion_sim::settings::standard;

use crate::stages::cut;
use crate::sweeps::{
    COMMIT, Files, PUNCH_FILE, punching, scene_file, scenes, shoved, small, walking,
};
use crate::synthetic::{WALK_FILE, human, punch};

fn chain(error: &(dyn std::error::Error + 'static)) -> String {
    std::iter::successors(Some(error), |e| e.source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}

/// Why `plan` is refused in a repository that `change` altered.
fn refusal(plan: Plan, change: impl Fn(&Files)) -> String {
    let files = Files::holding(&scenes());
    change(&files);
    chain(
        &files
            .prepare(plan)
            .map(drop)
            .expect_err("the sweep is refused"),
    )
}

fn assert_says(message: &str, words: &[&str]) {
    for word in words {
        assert!(message.contains(word), "`{word}` is not in: {message}");
    }
}

// AC: MP-08.4
#[test]
fn a_missing_clip_or_scene_is_refused() {
    for clip in [WALK_FILE, PUNCH_FILE] {
        let message = refusal(small(), |files| {
            std::fs::remove_file(files.data().join(clip)).expect("removed");
        });
        assert_says(&message, &["motion fetch-clips", "clip.json"]);
    }
    let message = refusal(small(), |files| {
        std::fs::remove_file(files.root().join(scene_file("shoves"))).expect("removed");
    });
    assert_says(&message, &["shoves.scene.ron"]);
}

// AC: MP-08.4
#[test]
fn a_scene_without_a_helper_is_refused() {
    for scene in scenes() {
        let message = refusal(small(), |files| {
            let helper = None;
            files.write_scene(
                &scene.name,
                &Scene {
                    helper,
                    ..scene.clone()
                },
            );
        });
        assert_says(&message, &[&format!("`{}`", scene.name), "helper"]);
    }
}

// AC: MP-08.4
#[test]
fn scene_names_that_cannot_be_told_apart_are_refused() {
    // As files, `FLAT` and `flat` are one on Windows and macOS; the values of the punches are those
    // of a scene called `punch-starts`.
    for (name, words) in [
        ("flat", ["`flat`", "flat.scene.ron"]),
        ("FLAT", ["`FLAT`", "flat.scene.ron"]),
        ("punch-starts", ["`punch-starts`", "punches"]),
    ] {
        let message = refusal(small(), |files| {
            files.write_scene("shoves", &walking(name, 1, 60));
        });
        assert_says(&message, &words);
        assert_says(&message, &["shoves.scene.ron"]);
    }
}

// AC: MP-08.4
#[test]
fn a_scene_name_that_is_no_plain_file_name_is_refused() {
    for name in [
        "a/b", "a\\b", "..", ".a", "a.", "a ", " a", "a:b", "a\nb", "a?", "nul", "COM1.x",
    ] {
        let message = refusal(small(), |files| {
            files.write_scene("shoves", &walking(name, 1, 60));
        });
        assert_says(&message, &["file name", "shoves.scene.ron"]);
    }
    for name in ["walk punch", "walk-1.b_c", "console", "läufer"] {
        let files = Files::holding(&scenes());
        files.write_scene("shoves", &walking(name, 1, 60));
        let sweep = files.prepare(small()).expect("a plain name");
        assert_eq!(
            sweep.recording_names()[2],
            format!("{name}.episode.msgpack")
        );
    }
}

// AC: MP-08.4
#[test]
fn a_punch_that_cannot_be_judged_is_refused() {
    let scene = |change: &dyn Fn(&mut Scene)| {
        let mut scene = punching();
        change(&mut scene);
        refusal(small(), |files| files.write_scene("punch", &scene))
    };
    let one_clip = scene(&|s| s.clips.as_mut().expect("clips").truncate(1));
    assert_says(&one_clip, &["`punch`", "two clips"]);
    let no_clip = scene(&|s| {
        s.clips = None;
        s.start.pose = Pose::Rest;
    });
    assert_says(&no_clip, &["`punch`", "two clips"]);
    let cyclic = scene(&|s| s.clips.as_mut().expect("clips")[1].file = WALK_FILE.to_owned());
    assert_says(&cyclic, &["cyclic"]);

    for part in ["chest", "tail"] {
        let mut plan = small();
        plan.punch.part = part.to_owned();
        assert_says(&refusal(plan, |_| ()), &[&format!("`{part}`"), "striker"]);
    }

    // The run of start 60 ends after step 131, that of start 62 after step 133.
    let late = scene(&|s| *s = shoved(s.clone(), 132, 6));
    assert_says(&late, &["`punch`", "step 60", "shoves[0].start_step"]);
    let files = Files::holding(&scenes());
    files.write_scene("punch", &shoved(punching(), 131, 6));
    assert!(files.prepare(small()).is_ok());
}

#[test]
fn a_plan_or_settings_that_cannot_run_are_refused() {
    let mut empty = small();
    empty.grid.stiffness.clear();
    assert_says(&refusal(empty, |_| ()), &["grid.stiffness"]);

    let files = Files::holding(&scenes());
    let refused = |settings: PhysicsSettings, commit: &str| {
        let sweep = Sweep::prepare(
            small(),
            files.root(),
            &files.data(),
            settings,
            commit.to_owned(),
        );
        chain(&sweep.map(drop).expect_err("the sweep is refused"))
    };
    let other = PhysicsSettings {
        rapier_version: "0.0.1".to_owned(),
        ..standard()
    };
    assert_says(&refused(other, COMMIT), &["rapier_version"]);
    assert_says(&refused(standard(), "main"), &["commit"]);
    let weightless = PhysicsSettings {
        gravity: [0.0; 3],
        ..standard()
    };
    assert_says(&refused(weightless, COMMIT), &["weight"]);
}

/// Why the small sweep is refused with `clip` as its punch, at `rate` steps per second.
fn refused_punch(clip: &Clip, rate: u32) -> DriveError {
    let files = Files::holding(&scenes());
    files.write_punch(clip);
    let settings = PhysicsSettings {
        steps_per_second: rate,
        ..standard()
    };
    let commit = COMMIT.to_owned();
    Sweep::prepare(small(), files.root(), &files.data(), settings, commit)
        .map(drop)
        .expect_err("the sweep is refused")
}

#[test]
fn a_punch_without_a_step_between_its_blends_is_refused() {
    // 0.5 s are just the two blends. They meet after 0.25 s, where no step ends at 50 steps/s.
    let error = refused_punch(&cut(&punch(&human()), 31), 50);
    assert!(matches!(error, DriveError::PunchShort { start: 60, .. }));
    assert_says(&error.to_string(), &["`punch`", "step 60", "too short"]);
}

#[test]
fn a_punch_clip_that_never_strikes_is_refused() {
    let mut still = punch(&human());
    let rotations = still.joints.iter_mut().map(|track| &mut track.rotations);
    for list in rotations.chain([&mut still.root.rotations]) {
        let first = list[0];
        list.fill(first);
    }
    let error = refused_punch(&still, 60);
    assert!(matches!(error, DriveError::ClipPeak { .. }), "{error}");
    assert_says(&error.to_string(), &["`punch`", "`right_hand`"]);
}

#[test]
fn a_punch_clip_that_falls_is_refused() {
    // The pelvis drops to 0.3 m at 1.1 s, after the attempt, so the strike itself is still found.
    let mut falling = punch(&human());
    for position in &mut falling.root.positions[66..] {
        position[1] = 0.3;
    }
    let error = refused_punch(&falling, 60);
    assert!(matches!(error, DriveError::ClipFalls { .. }), "{error}");
    assert_says(&error.to_string(), &["`punch`", "fall", "step 65"]);
}
