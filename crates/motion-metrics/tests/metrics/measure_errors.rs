//! Tests of measuring files, the errors (task 7): each names the file or the scene. Every scene
//! and episode is synthetic, as in `measure`.

use std::path::{Path, PathBuf};

use motion_formats::episode::Header;
use motion_formats::ground::Ground;
use motion_formats::scene::Shove;
use motion_metrics::measure::{Episodes, MeasureError, Request, run};

use crate::support::{
    Folder, bytes, chest_strikes, header, header_of, helper, index, numbers, still, with_clip,
    with_conditions,
};

/// The error of measuring `episodes` against `scenes`.
fn failure(scenes: &[PathBuf], episodes: &Path, reports: bool) -> MeasureError {
    let request = Request {
        scenes,
        episodes: Episodes::Folder(episodes),
        reference: &|_| Ok(None),
        commit: &header().commit,
        reports,
    };
    run(&request).expect_err("this cannot be measured")
}

/// Checks that the message of `error` holds each of `words`.
fn says(error: &MeasureError, words: &[&str]) {
    let message = error.to_string();
    for word in words {
        assert!(message.contains(word), "`{word}` is not in: {message}");
    }
}

/// A folder with the scene file of [`header`], and its path.
fn flat() -> (Folder, [PathBuf; 1]) {
    let folder = Folder::new();
    let scene = folder.scene("flat.scene.ron", &header().scene);
    (folder, [scene])
}

/// The error of measuring one episode with `header`, `a`, against the scene file of `flat`.
fn failure_of(header: Header) -> MeasureError {
    let (folder, scenes) = flat();
    folder.episode("a", &still(header));
    failure(&scenes, folder.path(), false)
}

/// The error of an episode `a` with the seed 1 and an episode `b` with `second`.
fn failure_of_two(second: Header) -> MeasureError {
    let (folder, scenes) = flat();
    folder.episode("a", &still(header_of("flat", 1)));
    folder.episode("b", &still(second));
    failure(&scenes, folder.path(), false)
}

const A: &str = "a.episode.msgpack";
const B: &str = "b.episode.msgpack";

// AC: MP-07.4
#[test]
fn a_list_without_a_scene_is_refused() {
    let folder = Folder::new();
    folder.episode("a", &still(header()));
    let error = failure(&[], folder.path(), false);
    assert!(matches!(error, MeasureError::NoScene), "{error:?}");
}

// AC: MP-07.4
#[test]
fn a_folder_without_a_scene_is_refused() {
    let folder = Folder::new();
    folder.write("scenes/notes.txt", "no scene");
    let error = failure(&[folder.path().join("scenes")], folder.path(), false);
    assert!(
        matches!(error, MeasureError::FolderWithoutScene { .. }),
        "{error:?}"
    );
    says(&error, &["scenes", "*.scene.ron"]);
}

// AC: MP-07.4
#[test]
fn a_path_that_does_not_exist_is_named() {
    let (folder, scenes) = flat();
    let missing = folder.path().join("missing");
    let scene = failure(std::slice::from_ref(&missing), folder.path(), false);
    let episodes = failure(&scenes, &missing, false);
    for error in [scene, episodes] {
        assert!(matches!(error, MeasureError::Io { .. }), "{error:?}");
        says(&error, &["missing"]);
    }
}

// AC: MP-07.4
#[test]
fn a_broken_scene_file_is_named() {
    let folder = Folder::new();
    let text = folder.write("text.scene.ron", "no scene");
    let mut scene = header().scene;
    scene.steps = 1;
    let saved = motion_formats::scene::save(&scene).expect("a valid scene");
    let invalid = folder.write("invalid.scene.ron", saved.replace("steps: 1", "steps: 0"));
    let binary = folder.write("binary.scene.ron", [0xff, 0xfe]);
    says(&failure(&[text], folder.path(), false), &["text.scene.ron"]);
    says(
        &failure(&[invalid], folder.path(), false),
        &["invalid.scene.ron", "steps", "must be above 0"],
    );
    says(
        &failure(&[binary], folder.path(), false),
        &["binary.scene.ron"],
    );
}

// AC: MP-07.4
#[test]
fn two_scenes_with_one_name_are_refused() {
    let folder = Folder::new();
    let scenes = ["one.scene.ron", "two.scene.ron"].map(|f| folder.scene(f, &header().scene));
    folder.episode("a", &still(header()));
    let error = failure(&scenes, folder.path(), false);
    assert!(
        matches!(error, MeasureError::SceneTwice { .. }),
        "{error:?}"
    );
    says(&error, &["`flat`", "one.scene.ron", "two.scene.ron"]);
}

// AC: MP-07.4
#[test]
fn a_scene_without_an_episode_is_refused() {
    let (folder, [flat]) = flat();
    let walk = folder.scene("walk.scene.ron", &header_of("walk", 0).scene);
    folder.episode("a", &still(header()));
    let error = failure(&[flat, walk], folder.path(), false);
    assert!(
        matches!(error, MeasureError::SceneWithoutEpisode { .. }),
        "{error:?}"
    );
    says(&error, &["`walk`"]);
}

// AC: MP-07.4
#[test]
fn an_episode_that_cannot_be_read_is_named() {
    let whole = bytes(&still(header()));
    let cut_by_one = &whole[..whole.len() - 1];
    let cases = [
        (cut_by_one, "incomplete after 30 steps"),
        // Inside the header, which holds the name of the scene.
        (&whole[..100], "incomplete after 0 steps"),
        (&[][..], "incomplete after 0 steps"),
        (&b"no episode"[..], "cannot read"),
    ];
    for (bytes, what) in cases {
        let (folder, scenes) = flat();
        folder.write(A, bytes);
        let error = failure(&scenes, folder.path(), false);
        assert!(matches!(error, MeasureError::Episode { .. }), "{error:?}");
        says(&error, &[A, what]);
    }
}

// AC: MP-07.4
#[test]
fn a_reserved_condition_is_refused_by_name() {
    for name in ["scene", "controller", "part", "episode_commit"] {
        let error = failure_of(with_conditions(header(), numbers(&[(name, 1.0)])));
        assert!(
            matches!(error, MeasureError::ReservedCondition { .. }),
            "{error:?}"
        );
        says(&error, &[A, &format!("`{name}`")]);
    }
}

// AC: MP-07.4
#[test]
fn a_scene_edited_since_the_run_is_refused() {
    let edited = |change: fn(&mut Header)| {
        let mut header = header();
        change(&mut header);
        header
    };
    let shoved = edited(|h| {
        h.scene.shoves = Some(vec![Shove {
            part: "chest".to_owned(),
            start_step: 10,
            steps: 5,
            force: [100.0, 0.0, 0.0],
        }]);
    });
    let longer = edited(|h| h.scene.steps = 601);
    let slippery = edited(|h| h.scene.ground = Ground::Flat { friction: 0.1 });
    let turned = edited(|h| h.scene.start.yaw = 1.0);
    let bodied = edited(|h| h.scene.body = "data/other.body.ron".to_owned());
    let cases = [
        (shoved, "shoves"),
        (longer, "steps"),
        (slippery, "ground"),
        (turned, "start"),
        (bodied, "body"),
        (with_clip(header(), "a"), "clips"),
    ];
    for (header, key) in cases {
        let error = failure_of(header);
        assert!(
            matches!(&error, MeasureError::SceneChanged { keys, .. } if keys == &[key]),
            "{error:?}"
        );
        says(&error, &[A, "flat.scene.ron", key]);
    }
}

// AC: MP-07.4
#[test]
fn episodes_of_a_point_that_differ_are_refused() {
    let next = || header_of("flat", 2);
    let mut driven = next();
    driven.controller = "another policy".to_owned();
    let mut helped = next();
    helped.scene.helper = Some(helper(300.0));
    let mut heavier = next();
    heavier.body.parts[index("head")].mass = 5.5;
    let cases = [
        (driven, "controller"),
        (helped, "scene.helper"),
        (heavier, "body"),
    ];
    for (header, key) in cases {
        let error = failure_of_two(header);
        assert!(
            matches!(&error, MeasureError::PointDiffers { keys, .. } if keys == &[key]),
            "{error:?}"
        );
        says(&error, &[A, B, key]);
    }
}

// AC: MP-07.4
#[test]
fn a_point_with_another_clip_is_refused() {
    let folder = Folder::new();
    let first = with_clip(header_of("flat", 1), "a");
    let scene = folder.scene("flat.scene.ron", &first.scene);
    folder.episode("a", &still(first));
    folder.episode("b", &still(with_clip(header_of("flat", 2), "b")));
    let error = failure(&[scene], folder.path(), false);
    assert!(
        matches!(&error, MeasureError::PointDiffers { keys, .. } if keys == &["clips"]),
        "{error:?}"
    );
    says(&error, &[A, B, "clips"]);
}

// AC: MP-07.4
#[test]
fn a_run_counted_twice_is_refused() {
    let first = header_of("flat", 1);
    // Empty conditions are no other run than missing ones.
    let empty = with_conditions(first.clone(), numbers(&[]));
    for second in [first, empty] {
        let error = failure_of_two(second);
        assert!(matches!(error, MeasureError::SameRun { .. }), "{error:?}");
        says(&error, &[A, B]);
    }
}

// AC: MP-07.4
#[test]
fn a_copy_of_the_second_episode_is_named_with_it() {
    let (folder, scenes) = flat();
    let second = still(header_of("flat", 2));
    folder.episode("a", &still(header_of("flat", 1)));
    folder.episode("b", &second);
    folder.episode("c", &second);
    let error = failure(&scenes, folder.path(), false);
    assert!(
        matches!(&error, MeasureError::SameRun { first, second } if first == B && second == "c.episode.msgpack"),
        "{error:?}"
    );
}

// AC: MP-07.4
#[test]
fn a_run_that_starts_broken_is_recognised_when_it_is_counted_twice() {
    let mut header = header();
    header.start[0].position[0] = f32::NAN;
    let (folder, scenes) = flat();
    folder.episode("a", &still(header.clone()));
    folder.episode("b", &still(header));
    let error = failure(&scenes, folder.path(), false);
    assert!(matches!(error, MeasureError::SameRun { .. }), "{error:?}");
}

// AC: MP-07.4
#[test]
fn other_physics_are_refused_also_in_another_point() {
    let mut second = with_conditions(header_of("flat", 2), numbers(&[("x", 1.0)]));
    second.physics.solver_iterations = 4;
    second.physics.gravity = [0.0, -9.81, 0.0];
    let error = failure_of_two(second);
    assert!(
        matches!(error, MeasureError::PhysicsDiffer { .. }),
        "{error:?}"
    );
    says(&error, &[A, B, "gravity", "solver_iterations"]);
}

// AC: MP-07.4
#[test]
fn another_commit_is_refused_also_in_another_point() {
    let mut second = with_conditions(header_of("flat", 2), numbers(&[("x", 1.0)]));
    second.commit = "f".repeat(40);
    let error = failure_of_two(second);
    assert!(
        matches!(error, MeasureError::CommitsDiffer { .. }),
        "{error:?}"
    );
    says(&error, &[A, B, &header().commit, &"f".repeat(40)]);
}

// AC: MP-07.4
#[test]
fn reports_for_a_striker_without_a_limb_are_refused() {
    let (folder, scenes) = flat();
    folder.episode("a", &still(chest_strikes(header())));
    let error = failure(&scenes, folder.path(), true);
    assert!(matches!(error, MeasureError::NoReport { .. }), "{error:?}");
    says(&error, &[A, "`chest`"]);
}

// AC: MP-07.4
#[test]
fn an_episode_that_cannot_be_measured_is_named() {
    let mut weightless = header();
    weightless.physics.gravity = [0.0; 3];
    let error = failure_of(weightless);
    assert!(matches!(error, MeasureError::Metrics { .. }), "{error:?}");
    says(&error, &[A, "no weight"]);
}

// Windows and macOS refuse such a name.
// AC: MP-07.4
#[cfg(target_os = "linux")]
#[test]
fn an_episode_whose_name_is_no_text_is_refused() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let (folder, scenes) = flat();
    let name = OsStr::from_bytes(b"\xff.episode.msgpack");
    std::fs::write(folder.path().join(name), bytes(&still(header()))).expect("a file");
    let error = failure(&scenes, folder.path(), false);
    assert!(
        matches!(error, MeasureError::NameNotText { .. }),
        "{error:?}"
    );
    says(&error, &[".episode.msgpack"]);
}

/// The error of measuring scenes with these names by simulation, and how many scenes were played.
fn played_with_names(names: &[&str]) -> (MeasureError, usize) {
    use std::cell::Cell;

    let folder = Folder::new();
    let scenes: Vec<PathBuf> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let mut scene = header().scene;
            scene.name = (*name).to_owned();
            folder.scene(&format!("s{i}.scene.ron"), &scene)
        })
        .collect();
    let played = Cell::new(0);
    let play = |_: &motion_formats::scene::Scene| {
        played.set(played.get() + 1);
        Ok(still(header()))
    };
    let request = Request {
        scenes: &scenes,
        episodes: Episodes::Played(&play),
        reference: &|_| Ok(None),
        commit: &header().commit,
        reports: false,
    };
    let error = run(&request).expect_err("the names are refused");
    (error, played.get())
}

// AC: MP-08.4
#[test]
fn a_scene_name_that_is_no_file_name_is_refused_before_any_scene_is_played() {
    for bad in ["../x", "a/b", "CON"] {
        let (error, played) = played_with_names(&["flat", bad]);
        assert!(
            matches!(error, MeasureError::SceneName(_)),
            "{bad}: {error:?}"
        );
        says(&error, &[bad, "s1.scene.ron"]);
        assert_eq!(played, 0, "{bad}: a scene was played");
    }
}

// AC: MP-08.4
#[test]
fn scene_names_equal_but_for_case_are_refused_before_any_scene_is_played() {
    let (error, played) = played_with_names(&["walk", "Walk"]);
    assert!(matches!(error, MeasureError::SceneName(_)), "{error:?}");
    says(&error, &["Walk", "s0.scene.ron", "s1.scene.ron"]);
    assert_eq!(played, 0);
}
