//! Loading a stage: the scene, its body and its clips, with the hash of every clip file.

use std::error::Error;

use motion_drive::episode::{self, Setup};
use motion_drive::{DriveError, Stage};
use motion_formats::scene::Shove;
use motion_sim::settings::standard;
use sha2::{Digest, Sha256};

use crate::sweeps::{COMMIT, Files, PUNCH_FILE, punching};
use crate::synthetic::{Data, WALK_FILE, human, root, walk, walk_scene};

/// The messages of an error and of everything below it, one after the other.
fn chain(error: &(dyn Error + 'static)) -> String {
    let mut text = error.to_string();
    let mut next = error.source();
    while let Some(cause) = next {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        next = cause.source();
    }
    text
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}"))
}

#[test]
fn the_hash_of_a_clip_is_the_sha256_of_its_file() {
    let data = Data::holding(&[(WALK_FILE, &walk(&human()))]);
    let stage = Stage::of_scene(walk_scene(), &root(), data.path()).expect("a stage");
    let bytes = std::fs::read(data.path().join(WALK_FILE)).expect("the clip file");
    assert_eq!(stage.clips.len(), 1);
    assert_eq!(stage.clips[0].sha256, hex(&bytes));
}

#[test]
fn a_data_folder_with_a_space_works() {
    let data = Data::holding(&[(WALK_FILE, &walk(&human()))]);
    assert!(data.path().to_string_lossy().contains(' '));
    assert!(Stage::of_scene(walk_scene(), &root(), data.path()).is_ok());
}

#[test]
fn a_missing_clip_names_its_path_and_the_command_that_fetches_it() {
    let data = Data::holding(&[]);
    let error = Stage::of_scene(walk_scene(), &root(), data.path()).expect_err("no clip");
    assert!(matches!(error, DriveError::ClipMissing { .. }));
    let text = error.to_string();
    assert!(text.contains("walk.clip.json"), "{text}");
    assert!(text.contains("motion fetch-clips"), "{text}");
}

#[test]
fn a_clip_made_for_another_body_names_the_file() {
    let mut clip = walk(&human());
    clip.body = Some("other".to_owned());
    let data = Data::holding(&[(WALK_FILE, &clip)]);
    let error = Stage::of_scene(walk_scene(), &root(), data.path()).expect_err("wrong body");
    assert!(error.to_string().contains("walk.clip.json"), "{error}");
    assert!(chain(&error).contains("body"), "{}", chain(&error));
}

#[test]
fn a_missing_body_names_the_path_and_says_where_to_run() {
    let nowhere = tempfile::tempdir().expect("a folder");
    let data = Data::holding(&[]);
    let error = Stage::of_scene(walk_scene(), nowhere.path(), data.path()).expect_err("no body");
    let text = error.to_string();
    assert!(text.contains("human.body.ron"), "{text}");
    assert!(text.contains("root of the repository"), "{text}");
}

#[test]
fn a_shove_on_an_unknown_part_is_refused() {
    let mut scene = walk_scene();
    scene.shoves = Some(vec![Shove {
        part: "tail".to_owned(),
        start_step: 0,
        steps: 1,
        force: [0.0, 0.0, 1.0],
    }]);
    let data = Data::holding(&[(WALK_FILE, &walk(&human()))]);
    let error = Stage::of_scene(scene, &root(), data.path()).expect_err("no such part");
    assert!(
        chain(&error).contains("shoves[0].part"),
        "{}",
        chain(&error)
    );
}

#[test]
fn a_scene_file_is_read_with_its_body_and_clips() {
    let data = Data::holding(&[(WALK_FILE, &walk(&human()))]);
    let text = motion_formats::scene::save(&walk_scene()).expect("a scene text");
    let file = data.path().join("walk.scene.ron");
    std::fs::write(&file, text).expect("a scene file");
    let stage = Stage::load(&file, &root(), data.path()).expect("a stage");
    assert_eq!(stage.scene.name, "synthetic walk");
    assert_eq!(stage.body.name, "human");
}

#[test]
fn a_later_clip_that_is_not_the_one_of_an_episode_is_refused_and_named() {
    let mut scene = punching();
    // Just past the start of the punch.
    scene.steps = 125;
    let files = Files::holding(std::slice::from_ref(&scene));
    let stage = Stage::of_scene(scene, files.root(), &files.data()).expect("a stage");
    let settings = standard();
    let setup = Setup {
        settings: &settings,
        commit: COMMIT,
        conditions: None,
    };
    let played = episode::run(&stage, &setup, None).expect("an episode");
    let path = files.data().join(PUNCH_FILE);
    let text = std::fs::read_to_string(&path).expect("the clip");
    let changed = text.replacen("synthetic punch", "synthetic lunge", 1);
    assert_ne!(changed, text);
    std::fs::write(&path, changed).expect("written");
    let error =
        episode::reference(played.episode.header(), &files.data()).expect_err("another clip");
    assert!(
        matches!(&error, DriveError::ClipChanged { path: named, .. } if *named == path),
        "{error}"
    );
}
