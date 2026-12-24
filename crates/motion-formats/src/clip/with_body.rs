//! The rules of a retargeted clip: it fits the body it names.

use std::collections::HashSet;

use super::Clip;
use crate::body::Body;
use crate::checks::Checks;
use crate::error::FormatError;

/// How far a bone's offset may be from the body's, in m.
const OFFSET_TOLERANCE: f64 = 1e-3;

/// Checks that `clip` is a clip retargeted to `body` (§6.2): it names the body, its bones are the
/// body's parts with the pelvis as root and the body's parents, and its offsets match the body
/// within 1 mm. It does not repeat the rules of [`super::validate`].
///
/// # Errors
/// [`FormatError::Invalid`] with one problem per broken rule.
pub fn check_with_body(clip: &Clip, body: &Body) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    match clip.body.as_deref() {
        None => checks.require(
            false,
            "body",
            "must name the body the clip was retargeted to",
        ),
        Some(name) => checks.require(name == body.name, "body", "must be the name of this body"),
    }
    let bones: HashSet<&str> = clip.skeleton.iter().map(|b| b.name.as_str()).collect();
    checks.require(
        body.parts.iter().all(|p| bones.contains(p.name.as_str())),
        "skeleton",
        "must have a bone for every part of the body",
    );
    root_rule(&mut checks, clip, body);
    for (index, bone) in clip.skeleton.iter().enumerate() {
        let known = body.part_index(&bone.name).is_some();
        checks.require(
            known,
            format_args!("skeleton[{index}].name"),
            "must be a part of the body",
        );
        if known {
            bone_rules(&mut checks, index, clip, body);
        }
    }
    checks.finish()
}

/// The root of the skeleton is the part with the role `Pelvis`.
fn root_rule(checks: &mut Checks, clip: &Clip, body: &Body) {
    let pelvis = body.pelvis().and_then(|i| body.parts.get(i));
    let root = clip
        .skeleton
        .iter()
        .enumerate()
        .find(|(_, bone)| bone.parent.is_none());
    if let (Some(pelvis), Some((index, bone))) = (pelvis, root) {
        checks.require(
            bone.name == pelvis.name,
            format_args!("skeleton[{index}].name"),
            "must be the part with the role Pelvis",
        );
    }
}

/// The parent and the offset of a bone that is a part of the body.
fn bone_rules(checks: &mut Checks, index: usize, clip: &Clip, body: &Body) {
    let bone = &clip.skeleton[index];
    let expected = body.parent_joint(&bone.name).map(|j| j.parent.as_str());
    if let (Some(parent), Some(wanted)) = (bone.parent.as_deref(), expected) {
        checks.require(
            parent == wanted,
            format_args!("skeleton[{index}].parent"),
            "must be the parent part of the body",
        );
    }
    let (Some(here), Some(parent_place)) = (
        place(body, &bone.name),
        expected.map_or(Some([0.0; 3]), |p| place(body, p)),
    ) else {
        return;
    };
    let distance = (0..3)
        .map(|i| {
            let wanted = f64::from(here[i]) - f64::from(parent_place[i]);
            let delta = f64::from(bone.offset[i]) - wanted;
            delta * delta
        })
        .sum::<f64>()
        .sqrt();
    checks.require(
        distance <= OFFSET_TOLERANCE,
        format_args!("skeleton[{index}].offset"),
        "must match the body's rest pose within 1 mm",
    );
}

/// Where a part sits in the skeleton's rest pose: the anchor of the joint to its parent, for the
/// pelvis its centre.
fn place(body: &Body, part: &str) -> Option<[f32; 3]> {
    match body.parent_joint(part) {
        Some(joint) => Some(joint.anchor),
        None => body.part_index(part).map(|i| body.parts[i].position),
    }
}
