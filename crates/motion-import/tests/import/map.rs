//! The joint map file: what loads, and what is refused with the part or the line.

use motion_import::map::{JointMap, MapError};
use motion_import::retarget::{RetargetError, retarget};

use crate::rig::{Rig, Target, standin};

fn text(version: u32, parts: &[&str]) -> String {
    format!(
        "(\n    version: {version},\n    ankle_height: 0.073,\n    parts: [\n{}\n    ],\n)\n",
        parts.join("\n")
    )
}

fn part(name: &str, x: &str, y: &str) -> String {
    format!("        (part: \"{name}\", bone: \"B_{name}\", x: {x}, y: {y}),")
}

const X: &str = "(1.0, 0.0, 0.0)";
const Y: &str = "(0.0, 1.0, 0.0)";

fn good() -> String {
    text(1, &[&part("pelvis", X, Y), &part("chest", X, Y)])
}

// AC: MP-03.2
#[test]
fn a_good_map_loads() {
    let map = JointMap::load(&good()).expect("loads");
    assert_eq!(map.version, 1);
    assert!((map.ankle_height - 0.073).abs() < 1e-12);
    assert_eq!(map.parts.len(), 2);
    assert_eq!(map.parts[1].part, "chest");
    assert_eq!(map.parts[1].bone, "B_chest");
    assert_eq!(map.parts[1].x, [1.0, 0.0, 0.0]);
}

// AC: MP-03.2
#[test]
fn an_unknown_key_is_refused_with_its_line() {
    let bad = good().replace("ankle_height", "ankle_hight");
    match JointMap::load(&bad) {
        Err(MapError::File(e)) => {
            assert_eq!(e.line, Some(3));
            assert!(e.message.contains("ankle_hight"), "{e}");
        }
        other => panic!("{other:?}"),
    }
}

// AC: MP-03.2
#[test]
fn a_wrong_version_is_refused() {
    let bad = text(2, &[&part("pelvis", X, Y)]);
    assert!(matches!(
        JointMap::load(&bad),
        Err(MapError::Version { found: 2, .. })
    ));
}

// AC: MP-03.2
#[test]
fn axes_two_degrees_off_are_refused_naming_the_part() {
    // 88 degrees between x and y.
    let tilted = "(0.034899497, 0.999390827, 0.0)";
    let bad = text(1, &[&part("pelvis", X, Y), &part("chest", X, tilted)]);
    match JointMap::load(&bad) {
        Err(MapError::NotPerpendicular {
            part,
            degrees,
            line,
        }) => {
            assert_eq!(part, "chest");
            assert!((degrees - 88.0).abs() < 1e-6, "{degrees}");
            assert_eq!(line, Some(6));
        }
        other => panic!("{other:?}"),
    }
}

// AC: MP-03.2
#[test]
fn axes_within_a_degree_are_accepted() {
    // 89.5 degrees.
    let tilted = "(0.008726535, 0.999961923, 0.0)";
    JointMap::load(&text(1, &[&part("pelvis", X, tilted)])).expect("loads");
}

// AC: MP-03.2
#[test]
fn a_zero_vector_is_refused() {
    let bad = text(1, &[&part("pelvis", "(0.0, 0.0, 0.0)", Y)]);
    assert!(matches!(
        JointMap::load(&bad),
        Err(MapError::ZeroVector { part, key: "x", .. }) if part == "pelvis"
    ));
}

// AC: MP-03.2
#[test]
fn nan_is_refused() {
    let bad = text(1, &[&part("pelvis", X, "(NaN, 1.0, 0.0)")]);
    assert!(matches!(
        JointMap::load(&bad),
        Err(MapError::NotFinite { part, .. }) if part == "pelvis"
    ));
}

// AC: MP-03.2
#[test]
fn a_part_twice_is_refused_at_the_second() {
    let bad = text(
        1,
        &[
            &part("pelvis", X, Y),
            &part("chest", X, Y),
            &part("pelvis", X, Y),
        ],
    );
    match JointMap::load(&bad) {
        Err(MapError::Duplicate { part, line }) => {
            assert_eq!(part, "pelvis");
            assert_eq!(line, Some(7));
        }
        other => panic!("{other:?}"),
    }
}

fn rig_with(map: &JointMap) -> Result<(), RetargetError> {
    let rig = Rig::new(standin());
    let clip = rig.clip(&Target::at_rest(&rig.body, 2));
    retarget(&clip, map, &rig.body).map(|_| ())
}

// AC: MP-03.2
#[test]
fn a_part_missing_from_the_map_is_refused() {
    let mut map = Rig::new(standin()).map(0.08);
    map.parts.retain(|p| p.part != "head");
    assert!(matches!(rig_with(&map), Err(RetargetError::MissingPart { part }) if part == "head"));
}

// AC: MP-03.2
#[test]
fn a_part_the_body_lacks_is_refused() {
    let mut map = Rig::new(standin()).map(0.08);
    let mut extra = map.parts[0].clone();
    extra.part = "tail".into();
    map.parts.push(extra);
    assert!(matches!(rig_with(&map), Err(RetargetError::UnknownPart { part }) if part == "tail"));
}

// AC: MP-03.2
#[test]
fn a_bone_the_clip_lacks_is_refused() {
    let mut map = Rig::new(standin()).map(0.08);
    map.parts[3].bone = "Nowhere".into();
    assert!(matches!(
        rig_with(&map),
        Err(RetargetError::MissingBone { bone, .. }) if bone == "Nowhere"
    ));
}

const ACCAD: &str = include_str!("../../../../clips/accad-male2.map.ron");

// AC: MP-03.2
#[test]
fn the_accad_map_covers_every_part_of_the_stand_in() {
    let map = JointMap::load(ACCAD).expect("the committed map loads");
    let body = standin();
    assert_eq!(map.parts.len(), body.parts.len());
    for part in &body.parts {
        assert!(
            map.parts.iter().any(|p| p.part == part.name),
            "no entry for {}",
            part.name
        );
    }
    assert!((map.ankle_height - 0.073).abs() < 1e-12);
}

// AC: MP-03.2
#[test]
fn a_bad_ankle_height_names_its_key_line_not_a_comment() {
    let bad = "// ankle_height: the height of the ankle\n(\n    version: 1,\n    ankle_height: NaN,\n    parts: [],\n)\n";
    assert!(matches!(
        JointMap::load(bad),
        Err(MapError::AnkleHeight { line: Some(4) })
    ));
}

// AC: MP-03.2
#[test]
fn a_slash_pair_inside_a_bone_name_is_no_comment() {
    let bad = text(
        1,
        &[
            "        (bone: \"http://B\", part: \"pelvis\", x: (1.0, 0.0, 0.0), y: (0.0, 1.0, 0.0)),",
            &part("chest", X, Y),
            &part("pelvis", X, Y),
        ],
    );
    assert!(matches!(
        JointMap::load(&bad),
        Err(MapError::Duplicate { line: Some(7), .. })
    ));
}

// AC: MP-03.2
#[test]
fn a_part_name_in_a_comment_is_not_its_line() {
    let bad = text(
        1,
        &[
            "        // \"pelvis\" again",
            &part("pelvis", X, Y),
            "        (part:   \"pelvis\" , bone: \"B\", x: (1.0, 0.0, 0.0), y: (0.0, 1.0, 0.0)),",
        ],
    );
    assert!(matches!(
        JointMap::load(&bad),
        Err(MapError::Duplicate { line: Some(7), .. })
    ));
}

// AC: MP-03.2
#[test]
fn a_huge_vector_is_refused() {
    let bad = text(1, &[&part("pelvis", "(1e200, 0.0, 0.0)", Y)]);
    assert!(matches!(
        JointMap::load(&bad),
        Err(MapError::NotFinite { part, .. }) if part == "pelvis"
    ));
}
