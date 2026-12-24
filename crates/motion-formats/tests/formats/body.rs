//! The body format: the example loads, and each rejection of §6.1 names its path. Every test
//! changes the example in one place and compares the paths of the problems.

use motion_formats::body::{self, Body, Role, Shape};

use crate::support::{change, example, parse_path, paths};

const EXAMPLE: &str = "doll.body.ron";

fn doll() -> String {
    example(EXAMPLE)
}

fn load_paths(text: &str) -> Vec<String> {
    paths(body::load(text).map(|_| ()))
}

/// Loads the example with one change and returns the paths of what it complains about.
fn paths_after(from: &str, to: &str) -> Vec<String> {
    load_paths(&change(&doll(), from, to))
}

/// The example without its last joint, `wrist`, so the hand is a tree of its own.
fn without_wrist() -> String {
    let text = doll();
    let start = text
        .find("        (\n            name: \"wrist\"")
        .expect("the wrist joint");
    format!("{}    ],\n)\n", &text[..start])
}

/// The next `f32` away from zero.
fn next_away(value: f32) -> f32 {
    f32::from_bits(value.to_bits() + 1)
}

// AC: MP-01.1, MP-01.8
#[test]
fn the_example_loads_and_has_the_documented_shape() {
    let body = body::load(&doll()).expect("the example loads");
    assert_eq!(body.parts.len(), 5);
    assert_eq!(body.joints.len(), 4);
    assert_eq!(body.axis_count(), 7);
    assert_eq!(body.part_index("hand"), Some(4));
    assert_eq!(body.part_index("nobody"), None);
    assert_eq!(body.pelvis(), Some(0));
    assert_eq!(
        body.parent_joint("arm").map(|j| j.name.as_str()),
        Some("shoulder")
    );
    assert!(body.parent_joint("pelvis").is_none());
    assert!(body.joints[2].frame.is_some());
    assert_eq!(body.parts[4].roles, Some(vec![Role::Striker]));
}

// AC: MP-01.1, MP-01.8
#[test]
fn the_example_lies_on_the_ground() {
    let body = body::load(&doll()).expect("the example loads");
    let lowest = body
        .parts
        .iter()
        .map(|part| {
            let below = match &part.shape {
                Shape::Capsule {
                    axis,
                    half_length,
                    radius,
                } => radius + if axis.index() == 1 { *half_length } else { 0.0 },
                Shape::Box { half_extents } => half_extents[1],
                Shape::Ball { radius } => *radius,
            };
            part.position[1] - below
        })
        .fold(f32::INFINITY, f32::min);
    assert!(lowest.abs() < 1e-6, "the lowest point is at {lowest}");
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_file_may_start_with_the_name_of_the_struct() {
    let text = change(&doll(), "(\n    format", "Body(\n    format");
    assert!(body::load(&text).is_ok());
}

// AC: MP-01.1, MP-01.8
#[test]
fn an_unknown_key_is_rejected_where_it_stands() {
    let parse =
        |from: &str, to: &str| parse_path(body::load(&change(&doll(), from, to)).map(|_| ()));
    assert_eq!(parse("version: 1,", "version: 1,\n    extra: 1,"), "extra");
    assert_eq!(
        parse(
            "friction: 0.8,\n            roles: [Pelvis]",
            "friction: 0.8,\n            extra: 1,\n            roles: [Pelvis]"
        ),
        "parts[0].extra"
    );
    assert_eq!(
        parse("Ball(radius: 0.1)", "Ball(radius: 0.1, extra: 1)"),
        "parts[2].shape.Ball.extra"
    );
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_joint_naming_a_missing_part_is_rejected() {
    assert_eq!(
        paths_after("parent: \"pelvis\"", "parent: \"nobody\""),
        ["joints[0].parent"]
    );
    assert_eq!(
        paths_after(
            "child: \"chest\",\n            anchor: (0.0, 0.2",
            "child: \"nobody\",\n            anchor: (0.0, 0.2"
        ),
        ["joints[0].child"]
    );
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_mass_that_is_not_positive_and_finite_is_rejected() {
    for bad in ["0.0", "-1.0", "NaN", "inf"] {
        assert_eq!(
            paths_after("mass: 10.0", &format!("mass: {bad}")),
            ["parts[0].mass"],
            "{bad}"
        );
    }
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_limit_is_accepted_at_pi_and_rejected_beyond() {
    let pi = std::f32::consts::PI;
    let max = |value: f32| paths_after("max: 0.5)", &format!("max: {value:?})"));
    let min = |value: f32| paths_after("min: -0.5,", &format!("min: {value:?},"));
    assert_eq!(max(pi), Vec::<String>::new());
    assert_eq!(max(next_away(pi)), ["joints[0].axes[0].limits.max"]);
    assert_eq!(min(-pi), Vec::<String>::new());
    assert_eq!(min(-next_away(pi)), ["joints[0].axes[0].limits.min"]);
    assert_eq!(max(f32::INFINITY), ["joints[0].axes[0].limits.max"]);
    assert_eq!(max(f32::NAN), ["joints[0].axes[0].limits.max"]);
}

// AC: MP-01.1, MP-01.8
#[test]
fn limits_with_no_room_are_rejected() {
    let at = "joints[0].axes[0].limits";
    assert_eq!(
        paths_after("(min: -0.5, max: 0.5)", "(min: 0.5, max: 0.5)"),
        [at]
    );
    assert_eq!(
        paths_after("(min: -0.5, max: 0.5)", "(min: 0.6, max: 0.5)"),
        [at]
    );
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_size_that_is_not_positive_is_rejected() {
    assert_eq!(
        paths_after(
            "half_extents: (0.15, 0.1, 0.1)",
            "half_extents: (0.0, -1.0, 0.1)"
        ),
        [
            "parts[0].shape.Box.half_extents[0]",
            "parts[0].shape.Box.half_extents[1]"
        ]
    );
    assert_eq!(
        paths_after(
            "half_length: 0.15, radius: 0.12",
            "half_length: 0.0, radius: 0.0"
        ),
        [
            "parts[1].shape.Capsule.half_length",
            "parts[1].shape.Capsule.radius"
        ]
    );
    assert_eq!(
        paths_after("Ball(radius: 0.1)", "Ball(radius: 0.0)"),
        ["parts[2].shape.Ball.radius"]
    );
}

// AC: MP-01.1, MP-01.8
#[test]
fn negative_friction_gains_and_torque_are_rejected() {
    assert_eq!(
        paths_after(
            "friction: 0.8,\n            roles: [Pelvis]",
            "friction: -0.1,\n            roles: [Pelvis]"
        ),
        ["parts[0].friction"]
    );
    assert_eq!(
        paths_after(
            "stiffness: 300.0, damping: 30.0, max_torque: 150.0",
            "stiffness: -1.0, damping: -1.0, max_torque: -1.0"
        ),
        [
            "joints[0].axes[0].motor.stiffness",
            "joints[0].axes[0].motor.damping",
            "joints[0].axes[0].motor.max_torque"
        ]
    );
    // Zero is allowed: a motor that only damps or only holds.
    assert_eq!(
        paths_after(
            "stiffness: 300.0, damping: 30.0",
            "stiffness: 0.0, damping: 0.0"
        ),
        Vec::<String>::new()
    );
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_joint_needs_at_least_one_axis_and_no_axis_twice() {
    let neck_axes = "axes: [\n                (axis: X, limits: (min: -0.7, max: 0.7), motor: (stiffness: 60.0, damping: 6.0, max_torque: 30.0)),\n            ],";
    assert_eq!(paths_after(neck_axes, "axes: [],"), ["joints[1].axes"]);
    assert_eq!(
        paths_after(
            "(axis: Z, limits: (min: -1.0, max: 1.0)",
            "(axis: X, limits: (min: -1.0, max: 1.0)"
        ),
        ["joints[2].axes[1].axis"]
    );
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_joint_from_a_part_to_itself_is_rejected() {
    assert_eq!(
        paths_after("child: \"head\"", "child: \"chest\""),
        ["joints[1].child"]
    );
    // Only the rule against a joint to itself catches this one: the hand has no other parent.
    let text = change(
        &doll(),
        "parent: \"arm\",\n            child: \"hand\"",
        "parent: \"hand\",\n            child: \"hand\"",
    );
    match body::load(&text) {
        Err(motion_formats::FormatError::Invalid(problems)) => {
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert_eq!(problems[0].path, "joints[3].child");
            assert_eq!(problems[0].message, "must be another part than the parent");
        }
        other => panic!("unexpected {other:?}"),
    }
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_part_with_two_parent_joints_is_rejected() {
    assert_eq!(
        paths_after(
            "parent: \"arm\",\n            child: \"hand\"",
            "parent: \"arm\",\n            child: \"head\""
        ),
        ["joints[3].child"]
    );
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_bad_no_contact_pair_is_rejected() {
    assert_eq!(
        paths_after("(\"head\", \"arm\")", "(\"head\", \"nobody\")"),
        ["no_contact[0].1"]
    );
    assert_eq!(
        paths_after("(\"head\", \"arm\")", "(\"nobody\", \"arm\")"),
        ["no_contact[0].0"]
    );
    assert_eq!(
        paths_after("(\"head\", \"arm\")", "(\"arm\", \"arm\")"),
        ["no_contact[0].1"]
    );
    assert_eq!(
        paths_after(
            "[(\"head\", \"arm\")]",
            "[(\"head\", \"arm\"), (\"head\", \"arm\")]"
        ),
        ["no_contact[1]"]
    );
    assert_eq!(
        paths_after(
            "[(\"head\", \"arm\")]",
            "[(\"head\", \"arm\"), (\"arm\", \"head\")]"
        ),
        ["no_contact[1]"]
    );
}

// AC: MP-01.1, MP-01.8
#[test]
fn parts_that_are_not_one_tree_are_rejected() {
    // A cycle: the chest hangs from the hand, which hangs from the arm, which hangs from the chest.
    assert_eq!(
        paths_after(
            "parent: \"pelvis\",\n            child: \"chest\"",
            "parent: \"hand\",\n            child: \"chest\""
        ),
        ["joints"]
    );
    assert_eq!(load_paths(&without_wrist()), ["joints"]);
}

// AC: MP-01.1, MP-01.8
#[test]
fn exactly_one_pelvis_at_the_root_is_required() {
    assert_eq!(paths_after("roles: [Pelvis]", "roles: []"), ["parts"]);
    assert_eq!(
        paths_after("roles: [Chest]", "roles: [Pelvis]"),
        ["parts[1].roles"]
    );
    let moved = change(
        &change(&doll(), "roles: [Pelvis]", "roles: []"),
        "roles: [Chest]",
        "roles: [Pelvis]",
    );
    assert_eq!(load_paths(&moved), ["parts[1].roles"]);
}

// AC: MP-01.1, MP-01.8
#[test]
fn names_are_unique_and_not_empty() {
    assert_eq!(
        paths_after("name: \"neck\"", "name: \"spine\""),
        ["joints[1].name"]
    );
    // The joint that names the renamed part now names a part that is missing.
    assert_eq!(
        load_paths(&change(&doll(), "name: \"hand\"", "name: \"arm\"")),
        ["parts[4].name", "joints[3].child"]
    );
    assert_eq!(paths_after("name: \"doll\"", "name: \"\""), ["name"]);
    assert_eq!(
        paths_after("name: \"head\"", "name: \"\""),
        ["parts[2].name", "joints[1].child", "no_contact[0].0"]
    );
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_frame_must_be_a_unit_quaternion() {
    assert_eq!(
        paths_after(
            "frame: (0.0, 0.0, 0.70710677, 0.70710677)",
            "frame: (0.0, 0.0, 0.0, 0.0)"
        ),
        ["joints[2].frame"]
    );
    // The length may be off by 1e-3 and no more.
    let with_w = |w: &str| paths_after("0.70710677, 0.70710677)", &format!("0.0, {w})"));
    assert_eq!(with_w("1.0009"), Vec::<String>::new());
    assert_eq!(with_w("0.9991"), Vec::<String>::new());
    assert_eq!(with_w("1.0011"), ["joints[2].frame"]);
    assert_eq!(with_w("0.9989"), ["joints[2].frame"]);
}

// AC: MP-01.1, MP-01.8
#[test]
fn every_broken_rule_is_reported_at_once() {
    let text = change(
        &change(&doll(), "mass: 10.0", "mass: 0.0"),
        "name: \"doll\"",
        "name: \"\"",
    );
    let text = change(&text, "radius: 0.05", "radius: -1.0");
    assert_eq!(
        load_paths(&text),
        ["name", "parts[0].mass", "parts[3].shape.Capsule.radius"]
    );
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_missing_key_names_its_parent_and_the_key() {
    let text = change(&doll(), "    name: \"doll\",\n", "");
    match body::load(&text) {
        Err(motion_formats::FormatError::Parse { path, message, .. }) => {
            assert_eq!(path, "");
            assert!(message.contains("name"), "{message}");
        }
        other => panic!("unexpected {other:?}"),
    }
    let text = change(&doll(), "            mass: 10.0,\n", "");
    match body::load(&text) {
        Err(motion_formats::FormatError::Parse { path, message, .. }) => {
            assert_eq!(path, "parts[0]");
            assert!(message.contains("mass"), "{message}");
        }
        other => panic!("unexpected {other:?}"),
    }
}

// AC: MP-01.1, MP-01.8
#[test]
fn a_value_built_in_code_is_validated_and_saving_refuses_a_bad_one() {
    let mut bad: Body = body::load(&doll()).expect("the example loads");
    bad.parts[0].mass = f32::NAN;
    assert_eq!(paths(body::validate(&bad)), ["parts[0].mass"]);
    assert_eq!(paths(body::save(&bad).map(|_| ())), ["parts[0].mass"]);
}

// AC: MP-01.1, MP-01.8
#[test]
fn saving_and_loading_gives_the_same_value() {
    let body = body::load(&doll()).expect("the example loads");
    let saved = body::save(&body).expect("a valid body saves");
    assert!(
        !saved.contains("Some("),
        "optional keys are written without Some"
    );
    assert_eq!(body::load(&saved).expect("the saved text loads"), body);
}
