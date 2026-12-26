//! The layout `standing`, version 1 (spec §5.3): what the policy reads and writes.

use motion_formats::body::{Axis, Body};
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::layout::{Action, Layout, Observation, Unit};

/// How far from the rest pose a target may go, in rad. A constant of layout version 1: another
/// value is another layout.
pub const ACTION_SPAN: f32 = 0.5;
/// The name of the layout.
pub const LAYOUT_NAME: &str = "standing";
/// The version of the layout.
pub const LAYOUT_VERSION: u32 = 1;

fn xyz() -> Vec<String> {
    ["x", "y", "z"].map(str::to_owned).to_vec()
}

fn letter(axis: Axis) -> &'static str {
    match axis {
        Axis::X => "x",
        Axis::Y => "y",
        Axis::Z => "z",
    }
}

fn size(components: &[String]) -> u32 {
    u32::try_from(components.len()).unwrap_or(u32::MAX)
}

fn term(name: &str, unit: Unit, components: Vec<String>, description: &str) -> Observation {
    Observation {
        name: name.to_owned(),
        size: size(&components),
        unit,
        components,
        description: description.to_owned(),
    }
}

/// The seven terms of the observation; three of them have a number per motor axis.
fn observations(per_axis: &[String]) -> Vec<Observation> {
    vec![
        term(
            "gravity",
            Unit::One,
            xyz(),
            "The direction of gravity in the pelvis frame.",
        ),
        term(
            "pelvis_angular_velocity",
            Unit::RadianPerSecond,
            xyz(),
            "The angular velocity of the pelvis, in the pelvis frame.",
        ),
        term(
            "pelvis_velocity",
            Unit::MetrePerSecond,
            xyz(),
            "The velocity of the pelvis, in the pelvis frame.",
        ),
        term(
            "pelvis_height",
            Unit::Metre,
            vec!["height".to_owned()],
            "The height of the pelvis above the ground.",
        ),
        term(
            "joint_angles",
            Unit::Radian,
            per_axis.to_vec(),
            "The angle of every motor axis, in axis-list order.",
        ),
        term(
            "joint_velocities",
            Unit::RadianPerSecond,
            per_axis.to_vec(),
            "The child's minus the parent's angular velocity, in the joint's frame, along each axis.",
        ),
        term(
            "last_action",
            Unit::Radian,
            per_axis.to_vec(),
            "The targets the policy gave last, before the delay; 0 after reset.",
        ),
    ]
}

/// The layout of §5.3 for `body`: `low` and `high` are ±[`ACTION_SPAN`] cut to the limits of each
/// axis.
#[must_use]
pub fn layout(body: &Body) -> Layout {
    let axes: Vec<_> = body
        .joints
        .iter()
        .flat_map(|joint| joint.axes.iter().map(move |axis| (joint, axis)))
        .collect();
    let per_axis: Vec<String> = axes
        .iter()
        .map(|(joint, axis)| format!("{}_{}", joint.name, letter(axis.axis)))
        .collect();
    let observations = observations(&per_axis);
    let low = axes
        .iter()
        .map(|(_, axis)| (-ACTION_SPAN).max(axis.limits.min))
        .collect();
    let high = axes
        .iter()
        .map(|(_, axis)| ACTION_SPAN.min(axis.limits.max))
        .collect();
    let targets = Action {
        name: "targets".to_owned(),
        size: size(&per_axis),
        unit: Unit::Radian,
        components: per_axis,
        low,
        high,
        description: "The target angle of every motor axis, relative to the rest pose, where every angle is 0."
            .to_owned(),
    };
    Layout {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: LAYOUT_NAME.to_owned(),
        layout_version: LAYOUT_VERSION,
        observations,
        actions: vec![targets],
    }
}
