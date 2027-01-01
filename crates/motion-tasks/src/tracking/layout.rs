//! What the layout of every tracking task has in common (P10 spec, §5.3): the terms its observation
//! begins with, and its action.

use motion_formats::body::{Body, Role};
use motion_formats::layout::{Action, Observation, Unit};

use crate::layout_terms::{axis_names, size, term, xyz};
use crate::parts::with_role;

/// How far a correction may move a motor axis from the clip's angle, in rad, on every axis. The
/// limits of an axis do not cut it: the environment keeps the target inside them. A constant of
/// the layouts: another value is another layout version.
pub const CORRECTION_SPAN: f32 = 0.5;

/// The components of `clip_pelvis_rotation`: the first two columns of a rotation matrix.
fn columns() -> Vec<String> {
    ["x_axis", "y_axis"]
        .iter()
        .flat_map(|column| ["x", "y", "z"].map(|row| format!("{column}_{row}")))
        .collect()
}

/// The terms every tracking task observes first, for `body`: 183 numbers for the human body. Some have
/// a number per motor axis; the foot contacts have one per foot, named by part.
#[must_use]
pub fn observations(body: &Body) -> Vec<Observation> {
    let per_axis = axis_names(body);
    let axes = || per_axis.clone();
    let feet = with_role(body, Role::Foot)
        .into_iter()
        .map(|place| body.parts[place].name.clone())
        .collect();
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
            "joint_angles",
            Unit::Radian,
            axes(),
            "The angle of every motor axis, in axis-list order.",
        ),
        term(
            "joint_velocities",
            Unit::RadianPerSecond,
            axes(),
            "The child's minus the parent's angular velocity, in the joint's frame, along each axis.",
        ),
        term(
            "foot_contacts",
            Unit::One,
            feet,
            "1 when the foot touched the ground in the last step, else 0; 0 after reset. One per foot, in body order.",
        ),
        term(
            "last_action",
            Unit::Radian,
            axes(),
            "The last correction, before the delay; 0 after reset.",
        ),
        term(
            "clip_joint_angles",
            Unit::Radian,
            axes(),
            "The clip's angle of every motor axis at the end of the step to come.",
        ),
        term(
            "clip_joint_velocities",
            Unit::RadianPerSecond,
            axes(),
            "The clip's angular velocity along every motor axis at the end of the step to come.",
        ),
        term(
            "clip_pelvis_offset",
            Unit::Metre,
            xyz(),
            "The clip's pelvis position minus the doll's, now, in the doll's pelvis frame.",
        ),
        term(
            "clip_pelvis_rotation",
            Unit::One,
            columns(),
            "The first two columns of the rotation matrix of inverse(doll pelvis) * clip pelvis, now, \
             column by column: the clip pelvis's x axis (x_axis_*) and y axis (y_axis_*) in the doll's \
             pelvis frame. No rotation between them is [1,0,0,0,1,0].",
        ),
        term(
            "clip_pelvis_velocity",
            Unit::MetrePerSecond,
            xyz(),
            "The clip's pelvis velocity, now, in the doll's pelvis frame.",
        ),
    ]
}

/// The action: a correction for every motor axis of `body`, with `low` and `high` of
/// ±[`CORRECTION_SPAN`] on every axis, uncut.
#[must_use]
pub fn corrections(body: &Body) -> Action {
    let per_axis = axis_names(body);
    let count = per_axis.len();
    Action {
        name: "corrections".to_owned(),
        size: size(&per_axis),
        unit: Unit::Radian,
        components: per_axis,
        low: vec![-CORRECTION_SPAN; count],
        high: vec![CORRECTION_SPAN; count],
        description: "Added to the clip's angle of every motor axis; the target is kept inside the axis's limits unless the clip's own angle lies outside them."
            .to_owned(),
    }
}
