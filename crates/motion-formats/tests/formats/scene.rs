//! The scene format: the example loads, and each rejection of §6.6 names its path. Every test
//! changes the example in one place and compares the paths of the problems.

use motion_formats::ground;
use motion_formats::scene::{self, Ground, Pose, Scene};
use motion_formats::{FormatError, body};

use crate::support::{change, example, parse_path, paths};

const EXAMPLE: &str = "bumps.scene.ron";

fn text() -> String {
    example(EXAMPLE)
}

fn load_paths(text: &str) -> Vec<String> {
    paths(scene::load(text).map(|_| ()))
}

/// Loads the example with one change and returns the paths of what it complains about.
fn after(from: &str, to: &str) -> Vec<String> {
    load_paths(&change(&text(), from, to))
}

/// The paths of the problems of the example, changed in code.
fn edited(edit: impl FnOnce(&mut Scene)) -> Vec<String> {
    let mut scene = scene::load(&text()).expect("the example loads");
    edit(&mut scene);
    paths(scene::validate(&scene))
}

/// `text` as it is written inside a RON string: a backslash is doubled, so it is a backslash of the
/// value and not an escape.
fn ron_text(text: &str) -> String {
    text.replace('\\', "\\\\")
}

/// The path of the parse error of the example with one change.
fn parse(from: &str, to: &str) -> String {
    parse_path(scene::load(&change(&text(), from, to)).map(|_| ()))
}

fn none() -> Vec<String> {
    Vec::new()
}

// AC: MP-01.6, MP-01.8
#[test]
fn the_example_loads_and_has_the_documented_shape() {
    let scene = scene::load(&text()).expect("the example loads");
    assert_eq!(scene.name, "bumps");
    assert_eq!(scene.start.pose, Pose::Clip);
    assert_eq!(scene.clips.as_ref().map(Vec::len), Some(2));
    assert_eq!(scene.shoves.as_ref().map(Vec::len), Some(1));
    assert!(scene.helper.is_some());
    assert_eq!(scene.steps, 600);
    let grid = ground::heights(&scene.ground)
        .expect("a valid ground")
        .expect("bumpy");
    assert_eq!(grid.cells, 32);
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_scene_without_the_optional_keys_loads() {
    let minimal = r#"(format: "scene", version: 2, name: "flat", body: "a/b.body.ron",
        ground: Flat(friction: 0.8), start: (position: (0.0, 0.0), yaw: 0.0, pose: Rest),
        seed: 0, steps: 1)"#;
    let scene = scene::load(minimal).expect("a minimal scene loads");
    assert!(scene.clips.is_none() && scene.shoves.is_none() && scene.helper.is_none());
}

// AC: MP-01.6, MP-01.8
#[test]
fn the_example_fits_the_example_doll() {
    let doll = body::load(&example("doll.body.ron")).expect("the doll loads");
    let scene = scene::load(&text()).expect("the example loads");
    assert_eq!(paths(scene::check_with_body(&scene, &doll)), none());
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_shove_on_a_missing_part_is_rejected() {
    let doll = body::load(&example("doll.body.ron")).expect("the doll loads");
    let scene = scene::load(&change(&text(), "part: \"chest\"", "part: \"tail\"")).expect("loads");
    assert_eq!(
        paths(scene::check_with_body(&scene, &doll)),
        ["shoves[0].part"]
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_duration_of_zero_is_rejected() {
    // The start steps are no longer compared with a duration that is itself refused.
    assert_eq!(after("steps: 600", "steps: 0"), ["steps"]);
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_shove_that_starts_at_or_after_the_end_is_rejected() {
    assert_eq!(
        after("start_step: 120", "start_step: 600"),
        ["shoves[0].start_step"]
    );
    assert_eq!(
        after("start_step: 120", "start_step: 601"),
        ["shoves[0].start_step"]
    );
    assert_eq!(after("start_step: 120", "start_step: 599"), none());
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_clip_that_starts_at_or_after_the_end_is_rejected() {
    assert_eq!(
        after("start_step: 240", "start_step: 600"),
        ["clips[1].start_step"]
    );
    assert_eq!(after("start_step: 240", "start_step: 599"), none());
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_shove_of_zero_steps_is_rejected() {
    assert_eq!(after("steps: 6,", "steps: 0,"), ["shoves[0].steps"]);
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_first_clip_that_does_not_start_at_zero_is_rejected() {
    assert_eq!(
        after("start_step: 0, from", "start_step: 1, from"),
        ["clips[0].start_step"]
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_clip_that_starts_before_the_one_ahead_is_rejected() {
    assert_eq!(
        edited(|s| {
            let clips = s.clips.as_mut().expect("clips");
            clips.push(clips[1].clone());
            clips[1].start_step = 300;
            clips[2].start_step = 200;
        }),
        ["clips[2].start_step"]
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn clips_may_start_at_the_same_step() {
    // A punch may start at any step of a walk, step 0 included.
    assert_eq!(after("start_step: 240", "start_step: 0"), none());
    assert_eq!(
        edited(|s| {
            let clips = s.clips.as_mut().expect("clips");
            clips[1].start_step = 300;
            clips.push(clips[1].clone());
        }),
        none()
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn the_pose_clip_needs_a_clip() {
    assert_eq!(edited(|s| s.clips = None), ["start.pose"]);
    assert_eq!(edited(|s| s.clips = Some(Vec::new())), ["start.pose"]);
    assert_eq!(
        edited(|s| {
            s.clips = None;
            s.start.pose = Pose::Rest;
        }),
        none()
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_body_path_that_is_not_plain_is_rejected() {
    let body = "docs/contracts/examples/doll.body.ron";
    for bad in ["/a", "C:/a", "a/../b", "a\\b", ""] {
        assert_eq!(after(body, &ron_text(bad)), ["body"], "body {bad:?}");
    }
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_clip_file_that_is_not_plain_is_rejected() {
    for bad in ["/a", "C:/a", "a/../b", "a\\b", ""] {
        assert_eq!(
            after("walk.clip.json", &ron_text(bad)),
            ["clips[0].file"],
            "file {bad:?}"
        );
    }
}

// AC: MP-01.6, MP-01.8
#[test]
fn empty_names_are_rejected() {
    assert_eq!(after("name: \"bumps\"", "name: \"\""), ["name"]);
    assert_eq!(after("part: \"chest\"", "part: \"\""), ["shoves[0].part"]);
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_negative_friction_height_or_helper_value_is_rejected() {
    assert_eq!(
        after("friction: 0.8", "friction: -0.1"),
        ["ground.Bumpy.friction"]
    );
    assert_eq!(
        after("height: 0.05", "height: -0.05"),
        ["ground.Bumpy.height"]
    );
    for key in [
        "hip_height",
        "stiffness",
        "damping",
        "side_stiffness",
        "side_damping",
        "upright_stiffness",
        "upright_damping",
        "max_up_force",
        "max_side_force",
        "max_upright_torque",
    ] {
        let from = format!("        {key}: ");
        let text = text();
        let line = text
            .lines()
            .find(|l| l.starts_with(&from))
            .expect("the helper key");
        let negative = line.replacen(": ", ": -", 1);
        assert_eq!(
            load_paths(&text.replacen(line, &negative, 1)),
            [format!("helper.{key}")],
            "{key}"
        );
    }
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_flat_ground_with_negative_friction_is_rejected() {
    assert_eq!(
        edited(|s| s.ground = Ground::Flat { friction: -1.0 }),
        ["ground.Flat.friction"]
    );
    assert_eq!(
        edited(|s| s.ground = Ground::Flat { friction: 0.0 }),
        none()
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_cell_or_size_that_is_not_positive_is_rejected() {
    assert_eq!(after("cell: 0.25", "cell: 0.0"), ["ground.Bumpy.cell"]);
    assert_eq!(after("cell: 0.25", "cell: -0.25"), ["ground.Bumpy.cell"]);
    assert_eq!(after("size: 8.0", "size: 0.0"), ["ground.Bumpy.size"]);
    assert_eq!(after("size: 8.0", "size: -8.0"), ["ground.Bumpy.size"]);
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_size_that_is_not_a_whole_number_of_cells_is_rejected() {
    assert_eq!(after("size: 8.0", "size: 8.1"), ["ground.Bumpy.size"]);
    assert_eq!(after("size: 8.0", "size: 0.1"), ["ground.Bumpy.size"]);
    assert_eq!(after("size: 8.0", "size: 0.25"), none());
}

// AC: MP-01.6, MP-01.8
#[test]
fn more_than_4096_cells_along_a_side_are_rejected() {
    assert_eq!(after("size: 8.0", "size: 1024.0"), none());
    assert_eq!(after("size: 8.0", "size: 1024.25"), ["ground.Bumpy.size"]);
    assert_eq!(
        load_paths(&change(
            &change(&text(), "cell: 0.25", "cell: 1.0"),
            "size: 8.0",
            "size: 4097.0"
        )),
        ["ground.Bumpy.size"]
    );
    assert_eq!(
        load_paths(&change(
            &change(&text(), "cell: 0.25", "cell: 1.0"),
            "size: 8.0",
            "size: 4096.0"
        )),
        none()
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_negative_from_is_rejected() {
    assert_eq!(after("from: 0.4", "from: -0.4"), ["clips[0].from"]);
    assert_eq!(after("from: 0.4", "from: 0.0"), none());
}

// AC: MP-01.6, MP-01.8
#[test]
fn nan_and_infinity_written_in_the_text_are_rejected() {
    assert_eq!(
        after("height: 0.05", "height: NaN"),
        ["ground.Bumpy.height"]
    );
    assert_eq!(
        after("height: 0.05", "height: inf"),
        ["ground.Bumpy.height"]
    );
    assert_eq!(after("cell: 0.25", "cell: inf"), ["ground.Bumpy.cell"]);
    assert_eq!(after("from: 0.4", "from: NaN"), ["clips[0].from"]);
    assert_eq!(after("yaw: 1.5708", "yaw: NaN"), ["start.yaw"]);
    assert_eq!(
        after("position: (0.5, -1.0)", "position: (inf, 0.0)"),
        ["start.position"]
    );
    assert_eq!(
        after("force: (0.0, 0.0, 300.0)", "force: (0.0, inf, 300.0)"),
        ["shoves[0].force"]
    );
    assert_eq!(
        after("hip_height: 0.9", "hip_height: NaN"),
        ["helper.hip_height"]
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn an_unknown_key_inside_the_ground_is_rejected() {
    assert_eq!(
        parse("seed: 7,", "seed: 7,\n        roughness: 1.0,"),
        "ground.Bumpy.roughness"
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn unknown_keys_elsewhere_and_a_wrong_format_are_rejected() {
    assert_eq!(parse("steps: 600", "steps: 600, gravity: 1.0"), "gravity");
    assert_eq!(
        parse("yaw: 1.5708,", "yaw: 1.5708, roll: 0.0,"),
        "start.roll"
    );
    assert_eq!(
        parse("steps: 6,", "steps: 6, torque: 1.0,"),
        "shoves[0].torque"
    );
    let load = |from: &str, to: &str| scene::load(&change(&text(), from, to)).map(|_| ());
    assert!(matches!(
        load("\"scene\"", "\"body\""),
        Err(FormatError::WrongFormat { .. })
    ));
    assert!(matches!(
        load("version: 2", "version: 1"),
        Err(FormatError::UnsupportedVersion { version: 1, .. })
    ));
    assert!(matches!(
        scene::load(&format!("{}extra", text())),
        Err(FormatError::Parse { .. })
    ));
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_scene_survives_a_save_and_a_load() {
    let scene = scene::load(&text()).expect("the example loads");
    let saved = scene::save(&scene).expect("a valid scene saves");
    assert_eq!(scene::load(&saved).expect("the saved text loads"), scene);
}

// AC: MP-01.6, MP-01.8
#[test]
fn saving_an_invalid_scene_is_refused() {
    let mut scene = scene::load(&text()).expect("the example loads");
    scene.steps = 0;
    assert_eq!(paths(scene::save(&scene).map(|_| ())), ["steps"]);
}

// AC: MP-01.6, MP-01.8
#[test]
fn start_steps_near_the_top_of_u32_do_not_overflow() {
    assert_eq!(
        edited(|s| {
            s.steps = u32::MAX;
            let shoves = s.shoves.as_mut().expect("shoves");
            shoves[0].start_step = u32::MAX - 1;
            shoves[0].steps = u32::MAX;
        }),
        none()
    );
}
