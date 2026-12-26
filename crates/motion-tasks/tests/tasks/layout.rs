//! The layout `standing` v1: sizes, names, units, limits and the exported file.

use std::path::Path;

use motion_formats::body::{self, Body};
use motion_formats::layout::Unit;
use motion_tasks::standing::layout::{self, ACTION_SPAN};

const HUMAN: &str = include_str!("../../../../bodies/human.body.ron");

fn human() -> Body {
    body::load(HUMAN).expect("the human body loads")
}

// AC: MP-09.1
#[test]
fn the_layout_has_106_numbers_in_and_32_out_with_the_names_and_units_of_the_spec() {
    let body = human();
    let layout = layout::layout(&body);
    assert_eq!(layout.observation_size(), 106);
    assert_eq!(layout.action_size(), 32);
    assert_eq!(layout.action_size(), body.axis_count());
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
            ("pelvis_height", 1, Unit::Metre),
            ("joint_angles", 32, Unit::Radian),
            ("joint_velocities", 32, Unit::RadianPerSecond),
            ("last_action", 32, Unit::Radian),
        ]
    );
    assert_eq!(layout.actions[0].name, "targets");
    assert_eq!(layout.actions[0].unit, Unit::Radian);
    motion_formats::layout::validate(&layout).expect("a valid layout");
}

// AC: MP-09.1
#[test]
fn the_action_range_is_half_a_radian_cut_to_each_limit() {
    let body = human();
    let layout = layout::layout(&body);
    let action = &layout.actions[0];
    let axes = body
        .joints
        .iter()
        .flat_map(|j| j.axes.iter().map(move |a| (j, a)));
    for (i, (joint, axis)) in axes.enumerate() {
        let (low, high) = (action.low[i], action.high[i]);
        assert!(
            low >= axis.limits.min && high <= axis.limits.max,
            "axis {i}"
        );
        assert!(low >= -ACTION_SPAN && high <= ACTION_SPAN, "axis {i}");
        if joint.name.contains("knee") {
            assert!(
                low.abs() < f32::EPSILON,
                "the knee {} starts at 0",
                joint.name
            );
        }
    }
    assert!(
        action
            .low
            .iter()
            .any(|&l| (l + ACTION_SPAN).abs() < f32::EPSILON)
    );
}

// AC: MP-09.1
#[test]
fn the_exported_file_matches_the_layout() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../layouts");
    motion_formats::layout::check_exported(&layout::layout(&human()), &folder)
        .expect("layouts/standing.v1.json is the layout");
}
