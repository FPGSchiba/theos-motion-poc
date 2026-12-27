//! The six values of each fixed scene, for both sides, from the results files.

use motion_formats::results::Measure;

use super::{measure, text};
use crate::error::CompareError;
use crate::find::at_most_one;
use crate::inputs::{Inputs, Source};
use crate::recordings::{FIXED_SCENES, Side};

/// The values that stand beside every scene.
const NAMES: [&str; 6] = [
    "helper_share",
    "helper_side_share",
    "joint_error",
    "foot_sliding",
    "falls",
    "measured_time",
];

/// The values of every scene, P08 first. One that a file does not have, such as the sliding of a
/// scene without footsteps, is left out.
pub(super) fn values(inputs: &Inputs) -> Result<Vec<Measure>, CompareError> {
    let mut values = Vec::new();
    for scene in FIXED_SCENES {
        for side in [Side::P08, Side::P10] {
            let source = side.source(inputs.sides());
            values.extend(of_scene(source, &side.point(scene), scene, side.name())?);
        }
    }
    Ok(values)
}

fn of_scene(
    source: &Source,
    point: &[(&str, &str)],
    scene: &str,
    controller: &str,
) -> Result<Vec<Measure>, CompareError> {
    let mut found = Vec::new();
    for name in NAMES {
        if let Some(value) = at_most_one(source, name, point)? {
            found.push(measure(
                name,
                value.value,
                &value.unit,
                [("scene", text(scene)), ("controller", text(controller))],
            ));
        }
    }
    Ok(found)
}
