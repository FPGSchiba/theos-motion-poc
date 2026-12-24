//! The rules of a body that a parser cannot see.

use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;

use super::{Body, Joint, Role, Shape};
use crate::checks::Checks;
use crate::error::FormatError;

/// Checks every rule of §6.1 and reports every broken one.
///
/// # Errors
/// [`FormatError::Invalid`] with one problem per broken rule.
pub fn validate(body: &Body) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    checks.not_empty("name", &body.name);
    checks.names("parts", "name", body.parts.iter().map(|p| p.name.as_str()));
    checks.names(
        "joints",
        "name",
        body.joints.iter().map(|j| j.name.as_str()),
    );
    for (index, part) in body.parts.iter().enumerate() {
        part_rules(&mut checks, index, part);
    }
    let sound = joint_links(&mut checks, body);
    for (index, joint) in body.joints.iter().enumerate() {
        joint_rules(&mut checks, index, joint);
    }
    no_contact_rules(&mut checks, body);
    if sound {
        tree_and_pelvis(&mut checks, body);
    }
    checks.finish()
}

fn part_rules(checks: &mut Checks, index: usize, part: &super::Part) {
    let at = format_args!("parts[{index}]");
    checks.positive(format_args!("{at}.mass"), part.mass);
    checks.finite(format_args!("{at}.position"), &part.position);
    checks.not_negative(format_args!("{at}.friction"), part.friction);
    match &part.shape {
        Shape::Capsule {
            half_length,
            radius,
            ..
        } => {
            let shape = format_args!("{at}.shape.Capsule");
            checks.positive(format_args!("{shape}.half_length"), *half_length);
            checks.positive(format_args!("{shape}.radius"), *radius);
        }
        Shape::Box { half_extents } => {
            for (i, size) in half_extents.iter().enumerate() {
                checks.positive(format_args!("{at}.shape.Box.half_extents[{i}]"), *size);
            }
        }
        Shape::Ball { radius } => {
            checks.positive(format_args!("{at}.shape.Ball.radius"), *radius);
        }
    }
}

/// Parents and children name parts, no joint joins a part to itself, and no part has two parent
/// joints. Returns whether all of that holds, so the tree can be walked.
fn joint_links(checks: &mut Checks, body: &Body) -> bool {
    let names: HashSet<&str> = body.parts.iter().map(|p| p.name.as_str()).collect();
    let mut with_parent = HashSet::new();
    let mut sound = true;
    for (index, joint) in body.joints.iter().enumerate() {
        let parent_known = names.contains(joint.parent.as_str());
        let child_known = names.contains(joint.child.as_str());
        checks.require(
            parent_known,
            format_args!("joints[{index}].parent"),
            "must name a part",
        );
        checks.require(
            child_known,
            format_args!("joints[{index}].child"),
            "must name a part",
        );
        let own = joint.parent != joint.child;
        checks.require(
            own,
            format_args!("joints[{index}].child"),
            "must be another part than the parent",
        );
        let first = child_known && with_parent.insert(joint.child.as_str());
        checks.require(
            first || !child_known || !own,
            format_args!("joints[{index}].child"),
            "must not have another parent joint",
        );
        sound &= parent_known && child_known && own && first;
    }
    sound
}

fn joint_rules(checks: &mut Checks, index: usize, joint: &Joint) {
    let at = format_args!("joints[{index}]");
    checks.finite(format_args!("{at}.anchor"), &joint.anchor);
    if let Some(frame) = &joint.frame {
        checks.unit_quaternion(format_args!("{at}.frame"), frame);
    }
    checks.require(
        !joint.axes.is_empty(),
        format_args!("{at}.axes"),
        "must not be empty",
    );
    let mut seen = HashSet::new();
    for (i, axis) in joint.axes.iter().enumerate() {
        let at = format_args!("{at}.axes[{i}]");
        checks.require(
            seen.insert(axis.axis.index()),
            format_args!("{at}.axis"),
            "must not repeat an axis of the joint",
        );
        let (min, max) = (axis.limits.min, axis.limits.max);
        checks.require(
            min.is_finite() && min >= -PI,
            format_args!("{at}.limits.min"),
            "must be finite and at least -π",
        );
        checks.require(
            max.is_finite() && max <= PI,
            format_args!("{at}.limits.max"),
            "must be finite and at most π",
        );
        checks.require(
            !(min.is_finite() && max.is_finite()) || min < max,
            format_args!("{at}.limits"),
            "must have min below max",
        );
        checks.not_negative(format_args!("{at}.motor.stiffness"), axis.motor.stiffness);
        checks.not_negative(format_args!("{at}.motor.damping"), axis.motor.damping);
        checks.not_negative(format_args!("{at}.motor.max_torque"), axis.motor.max_torque);
    }
}

fn no_contact_rules(checks: &mut Checks, body: &Body) {
    let Some(pairs) = &body.no_contact else {
        return;
    };
    let names: HashSet<&str> = body.parts.iter().map(|p| p.name.as_str()).collect();
    let mut seen = HashSet::new();
    for (index, (a, b)) in pairs.iter().enumerate() {
        let at = format_args!("no_contact[{index}]");
        checks.require(
            names.contains(a.as_str()),
            format_args!("{at}.0"),
            "must name a part",
        );
        checks.require(
            names.contains(b.as_str()),
            format_args!("{at}.1"),
            "must name a part",
        );
        checks.require(
            a != b,
            format_args!("{at}.1"),
            "must be another part than the first",
        );
        let key = if a <= b {
            (a.as_str(), b.as_str())
        } else {
            (b.as_str(), a.as_str())
        };
        checks.require(a == b || seen.insert(key), at, "must not repeat a pair");
    }
}

/// The parts form one tree, and exactly one part, the root, has the role `Pelvis`.
fn tree_and_pelvis(checks: &mut Checks, body: &Body) {
    let children: HashMap<&str, Vec<&str>> =
        body.joints.iter().fold(HashMap::new(), |mut map, joint| {
            map.entry(joint.parent.as_str())
                .or_default()
                .push(joint.child.as_str());
            map.entry(joint.child.as_str()).or_default();
            map
        });
    let roots: Vec<&str> = body
        .parts
        .iter()
        .map(|p| p.name.as_str())
        .filter(|name| body.parent_joint(name).is_none())
        .collect();
    let mut reached = HashSet::new();
    let mut open = roots.clone();
    while let Some(name) = open.pop() {
        if reached.insert(name) {
            open.extend(children.get(name).into_iter().flatten());
        }
    }
    let all: HashSet<&str> = body.parts.iter().map(|p| p.name.as_str()).collect();
    let one_tree = roots.len() == 1 && reached.len() == all.len();
    checks.require(one_tree, "joints", "must join the parts into one tree");

    let pelvises: Vec<usize> = body
        .parts
        .iter()
        .enumerate()
        .filter(|(_, p)| p.roles.as_ref().is_some_and(|r| r.contains(&Role::Pelvis)))
        .map(|(i, _)| i)
        .collect();
    checks.require(
        !pelvises.is_empty(),
        "parts",
        "must have a part with the role Pelvis",
    );
    for &later in pelvises.iter().skip(1) {
        checks.require(
            false,
            format_args!("parts[{later}].roles"),
            "must not be a second Pelvis",
        );
    }
    if let ([first], [root]) = (pelvises.as_slice(), roots.as_slice()) {
        checks.require(
            body.parts[*first].name == *root,
            format_args!("parts[{first}].roles"),
            "must be the root of the tree",
        );
    }
}
