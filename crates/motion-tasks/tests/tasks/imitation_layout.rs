//! The layout `imitation` v1: names, sizes, units, order, limits and the exported file.

use std::path::Path;

use motion_formats::layout::Unit;
use motion_tasks::imitation::layout::{CORRECTION_SPAN, LAYOUT_NAME, LAYOUT_VERSION, layout};

use crate::synthetic::human;

// AC: MP-10.1
#[test]
fn the_layout_has_183_numbers_in_and_32_out_with_the_terms_of_the_spec() {
    let body = human();
    let layout = layout(&body);
    assert_eq!(
        (layout.name.as_str(), layout.layout_version),
        (LAYOUT_NAME, LAYOUT_VERSION)
    );
    assert_eq!(layout.observation_size(), 183);
    assert_eq!(layout.action_size(), 32);
    let terms: Vec<(&str, u32, Unit)> = layout
        .observations
        .iter()
        .map(|t| (t.name.as_str(), t.size, t.unit))
        .collect();
    assert_eq!(
        terms,
        [
            ("gravity", 3, Unit::One),
            ("pelvis_angular_velocity", 3, Unit::RadianPerSecond),
            ("pelvis_velocity", 3, Unit::MetrePerSecond),
            ("joint_angles", 32, Unit::Radian),
            ("joint_velocities", 32, Unit::RadianPerSecond),
            ("foot_contacts", 2, Unit::One),
            ("last_action", 32, Unit::Radian),
            ("clip_joint_angles", 32, Unit::Radian),
            ("clip_joint_velocities", 32, Unit::RadianPerSecond),
            ("clip_pelvis_offset", 3, Unit::Metre),
            ("clip_pelvis_rotation", 6, Unit::One),
            ("clip_pelvis_velocity", 3, Unit::MetrePerSecond),
        ]
    );
    assert_eq!(layout.actions.len(), 1);
    assert_eq!(layout.actions[0].name, "corrections");
    assert_eq!(layout.actions[0].unit, Unit::Radian);
    motion_formats::layout::validate(&layout).expect("a valid layout");
}

// AC: MP-10.1
#[test]
fn the_components_are_named_by_axis_part_and_column() {
    let layout = layout(&human());
    let components = |name: &str| {
        layout
            .observations
            .iter()
            .find(|t| t.name == name)
            .map(|t| t.components.clone())
            .expect("the term is there")
    };
    assert_eq!(components("foot_contacts"), ["left_foot", "right_foot"]);
    assert_eq!(
        components("joint_angles")[0],
        components("clip_joint_angles")[0]
    );
    assert_eq!(components("last_action"), layout.actions[0].components);
    assert_eq!(
        components("clip_pelvis_rotation"),
        [
            "x_axis_x", "x_axis_y", "x_axis_z", "y_axis_x", "y_axis_y", "y_axis_z"
        ]
    );
    assert_eq!(components("clip_pelvis_offset"), ["x", "y", "z"]);
}

// AC: MP-10.1
#[test]
fn a_correction_is_half_a_radian_on_every_axis_also_where_the_limit_is_nearer() {
    let body = human();
    let layout = layout(&body);
    let action = &layout.actions[0];
    assert!((CORRECTION_SPAN - 0.5).abs() < f32::EPSILON);
    assert!(
        action
            .low
            .iter()
            .all(|&low| (low + 0.5).abs() < f32::EPSILON)
    );
    assert!(
        action
            .high
            .iter()
            .all(|&high| (high - 0.5).abs() < f32::EPSILON)
    );
    // A limit nearer than 0.5 rad exists (the knee starts at 0), so "uncut" is not an accident.
    let nearer = body
        .joints
        .iter()
        .flat_map(|joint| &joint.axes)
        .any(|axis| axis.limits.min > -0.5 || axis.limits.max < 0.5);
    assert!(nearer);
}

// AC: MP-10.1
#[test]
fn the_exported_file_matches_the_layout() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../layouts");
    motion_formats::layout::check_exported(&layout(&human()), &folder)
        .expect("layouts/imitation.v1.json is the layout");
}
