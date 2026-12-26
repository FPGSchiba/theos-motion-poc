//! The pieces every layout is built from.

use motion_formats::body::{Axis, Body};
use motion_formats::layout::{Observation, Unit};

/// The components of a vector.
#[must_use]
pub fn xyz() -> Vec<String> {
    ["x", "y", "z"].map(str::to_owned).to_vec()
}

fn letter(axis: Axis) -> &'static str {
    match axis {
        Axis::X => "x",
        Axis::Y => "y",
        Axis::Z => "z",
    }
}

/// The size of a term with `components`, as the layout writes it.
#[must_use]
pub fn size(components: &[String]) -> u32 {
    u32::try_from(components.len()).unwrap_or(u32::MAX)
}

/// One term of an observation.
#[must_use]
pub fn term(name: &str, unit: Unit, components: Vec<String>, description: &str) -> Observation {
    Observation {
        name: name.to_owned(),
        size: size(&components),
        unit,
        components,
        description: description.to_owned(),
    }
}

/// The name of every motor axis in axis-list order, such as `left_knee_x`.
#[must_use]
pub fn axis_names(body: &Body) -> Vec<String> {
    body.joints
        .iter()
        .flat_map(|joint| {
            joint
                .axes
                .iter()
                .map(move |axis| format!("{}_{}", joint.name, letter(axis.axis)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use motion_formats::body;

    use super::*;

    const HUMAN: &str = include_str!("../../../bodies/human.body.ron");

    // AC: MP-10.1
    #[test]
    fn a_term_knows_its_size() {
        let term = term("gravity", Unit::One, xyz(), "d");
        assert_eq!(term.size, 3);
        assert_eq!(term.components, ["x", "y", "z"]);
    }

    // AC: MP-10.1
    #[test]
    fn axes_are_named_by_joint_and_letter() {
        let body = body::load(HUMAN).expect("the human body loads");
        let names = axis_names(&body);
        assert_eq!(names.len(), body.axis_count());
        assert!(names.iter().any(|n| n == "left_knee_x"), "{names:?}");
    }
}
