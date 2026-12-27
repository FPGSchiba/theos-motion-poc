//! Scene version 3 and the version 2 that is still read: the `hold` of a clip, what is refused
//! with which key, and the versions of a scene alone and inside an episode. The fixtures of
//! version 2 are synthetic and say so in their README.

use motion_formats::scene::{self, Hold, Scene};
use motion_formats::{FormatError, body, clip, layout, results, strike};

use crate::episode::{check, header_value, run, set, step_values, stream};
use crate::support::{change, example, paths};

const V2_SCENE: &str = include_str!("../fixtures/bumps-v2.scene.ron");
const V2_EPISODE: &[u8] = include_bytes!("../fixtures/fall-scene-v2.episode.msgpack");

fn text() -> String {
    example("bumps.scene.ron")
}

fn after(from: &str, to: &str) -> Vec<String> {
    paths(scene::load(&change(&text(), from, to)).map(|_| ()))
}

fn edited(edit: impl FnOnce(&mut Scene)) -> Vec<String> {
    let mut scene = scene::load(&text()).expect("the example loads");
    edit(&mut scene);
    paths(scene::validate(&scene))
}

fn none() -> Vec<String> {
    Vec::new()
}

fn hold_of(scene: &Scene, clip: usize) -> Option<Hold> {
    scene.clips.as_ref().and_then(|clips| clips[clip].hold)
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_hold_on_a_later_clip_loads_and_survives_a_save() {
    let scene = scene::load(&text()).expect("the example loads");
    assert_eq!(
        hold_of(&scene, 1),
        Some(Hold {
            at: 0.5333,
            until_step: 600
        })
    );
    assert_eq!(hold_of(&scene, 0), None);
    let saved = scene::save(&scene).expect("a valid scene saves");
    assert!(saved.contains("version: 3"), "{saved}");
    assert!(saved.contains("hold: ("), "{saved}");
    assert_eq!(scene::load(&saved).expect("the saved text loads"), scene);
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_scene_of_version_two_is_read_and_saved_as_version_three() {
    let old = scene::load(V2_SCENE).expect("version 2 is still read");
    assert!(old.clips.iter().flatten().all(|clip| clip.hold.is_none()));
    let saved = scene::save(&old).expect("a valid scene saves");
    assert!(saved.contains("version: 3"), "{saved}");
    assert!(!saved.contains("hold"), "{saved}");
    assert_eq!(scene::load(&saved).expect("the saved text loads"), old);
    // Everything but the hold of the new example is what version 2 had.
    let mut new = scene::load(&text()).expect("the example loads");
    new.clips.as_mut().expect("clips")[1].hold = None;
    assert_eq!(new, old);
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_scene_of_version_two_with_a_hold_is_read() {
    let text = change(&text(), "version: 3", "version: 2");
    let scene = scene::load(&text).expect("the key means the same in both versions");
    assert!(hold_of(&scene, 1).is_some());
}

// AC: MP-01.6, MP-01.8
#[test]
fn versions_one_and_four_are_refused_and_the_text_names_the_versions_read() {
    for version in [0, 1, 4] {
        let broken = change(&text(), "version: 3", &format!("version: {version}"));
        let refused = scene::load(&broken).expect_err("refused");
        assert!(
            matches!(&refused, FormatError::UnsupportedVersion { version: v, .. } if *v == version),
            "{refused:?}"
        );
        let said = refused.to_string();
        assert!(said.contains(&format!("version {version} of")), "{said}");
        assert!(said.contains("versions 2 to 3"), "{said}");
    }
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_hold_is_refused_on_the_base_clip() {
    assert_eq!(
        after("from: 0.4)", "from: 0.4, hold: (at: 0.5, until_step: 10))"),
        ["clips[0].hold"]
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn at_below_from_or_below_zero_is_refused() {
    // The second clip of the example, with `clip` as its keys after the file.
    let load = |keys: String| {
        let held = "start_step: 240, hold: (at: 0.5333, until_step: 600)";
        paths(scene::load(&change(&text(), held, &keys)).map(|_| ()))
    };
    let with = |at: &str| format!("start_step: 240, from: 0.25, hold: (at: {at}, until_step: 300)");
    assert_eq!(load(with("0.2")), ["clips[1].hold.at"]);
    assert_eq!(load(with("0.25")), none());
    let without = |at: &str| format!("start_step: 240, hold: (at: {at}, until_step: 300)");
    assert_eq!(load(without("-0.1")), ["clips[1].hold.at"]);
    assert_eq!(load(without("0.0")), none());
}

// AC: MP-01.6, MP-01.8
#[test]
fn a_hold_at_nan_or_infinity_is_refused() {
    for at in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let broken = edited(|s| {
            s.clips.as_mut().expect("clips")[1].hold = Some(Hold {
                at,
                until_step: 600,
            });
        });
        assert_eq!(broken, ["clips[1].hold.at"]);
    }
    assert_eq!(after("at: 0.5333", "at: inf"), ["clips[1].hold.at"]);
}

// AC: MP-01.6, MP-01.8
#[test]
fn until_step_before_the_start_is_refused_and_beyond_the_scene_is_not() {
    assert_eq!(
        after("until_step: 600", "until_step: 239"),
        ["clips[1].hold.until_step"]
    );
    assert_eq!(after("until_step: 600", "until_step: 240"), none());
    assert_eq!(after("until_step: 600", "until_step: 100000"), none());
}

// AC: MP-01.6, MP-01.8
#[test]
fn an_unknown_key_in_a_hold_is_refused() {
    let broken = change(&text(), "until_step: 600", "until_step: 600, speed: 1.0");
    match scene::load(&broken) {
        Err(FormatError::Parse { path, .. }) => assert_eq!(path, "clips[1].hold.speed"),
        other => panic!("expected a parse error, got: {other:?}"),
    }
}

// AC: MP-01.4, MP-01.8
#[test]
fn an_episode_with_a_scene_of_version_two_is_read_as_it_was_written() {
    let done = run(V2_EPISODE).expect("the old episode loads");
    let old = scene::load(V2_SCENE).expect("the old scene loads");
    assert_eq!(done.header.scene, old);
    assert_eq!(done.steps.len(), 3);
}

// AC: MP-01.4, MP-01.8
#[test]
fn an_episode_with_a_scene_of_version_one_or_four_is_refused_naming_the_versions() {
    for version in [1, 4] {
        let mut header = header_value();
        set(&mut header, "/scene/version", serde_json::json!(version));
        let bytes = stream(&header, step_values(), None);
        let said = check(&bytes).expect_err("refused").to_string();
        assert!(
            said.contains(&format!("version {version} of `scene`")),
            "{said}"
        );
        assert!(said.contains("versions 2 to 3"), "{said}");
    }
}

// AC: MP-01.1, MP-01.8
#[test]
fn every_other_format_refuses_each_version_but_its_own() {
    for version in [0, 2, 3] {
        let json = |name: &str| {
            change(
                &example(name),
                "\"version\": 1",
                &format!("\"version\": {version}"),
            )
        };
        let ron = change(
            &example("doll.body.ron"),
            "version: 1",
            &format!("version: {version}"),
        );
        let refused = [
            body::load(&ron).map(|_| ()),
            clip::load(&json("step.clip.json")).map(|_| ()),
            layout::load(&json("reach.layout.json")).map(|_| ()),
            strike::load(&json("punch.strikes.json")).map(|_| ()),
            results::load(&json("sweep.results.json")).map(|_| ()),
        ];
        for result in refused {
            assert!(
                matches!(result, Err(FormatError::UnsupportedVersion { .. })),
                "version {version}: {result:?}"
            );
        }
    }
}
