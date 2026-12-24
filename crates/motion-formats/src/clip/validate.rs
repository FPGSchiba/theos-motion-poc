//! The rules of a clip that a parser cannot see, apart from the body.

use std::collections::{HashMap, HashSet};

use super::{Clip, JointTrack};
use crate::checks::{Checks, is_unit};
use crate::error::FormatError;
use crate::quaternion::{conjugate, multiply, normalise};

/// How far the rotations of a closing frame may be from the first frame's: the length of the
/// vector part of their difference.
const ROTATION_TOLERANCE: f32 = 1e-3;
/// How far the closing frame's height may be from the first frame's, in m.
const HEIGHT_TOLERANCE: f64 = 1e-3;

/// Checks every rule of §6.2 that needs no body and reports every broken one.
///
/// # Errors
/// [`FormatError::Invalid`] with one problem per broken rule.
pub fn validate(clip: &Clip) -> Result<(), FormatError> {
    let mut checks = Checks::new();
    checks.not_empty("name", &clip.name);
    checks.not_empty("source.title", &clip.source.title);
    checks.not_empty("source.url", &clip.source.url);
    checks.not_empty("source.licence", &clip.source.licence);
    if let Some(file) = &clip.source.file {
        checks.relative_path("source.file", file);
    }
    if let Some(body) = &clip.body {
        checks.not_empty("body", body);
    }
    checks.positive("rate", clip.rate);
    skeleton_rules(&mut checks, clip);
    track_rules(&mut checks, clip);
    if clip.cyclic {
        closing_rules(&mut checks, clip);
    }
    checks.finish()
}

fn skeleton_rules(checks: &mut Checks, clip: &Clip) {
    checks.names(
        "skeleton",
        "name",
        clip.skeleton.iter().map(|b| b.name.as_str()),
    );
    checks.require(
        !clip.skeleton.is_empty(),
        "skeleton",
        "must have a root bone",
    );
    let mut first_place: HashMap<&str, usize> = HashMap::new();
    for (index, bone) in clip.skeleton.iter().enumerate() {
        first_place.entry(bone.name.as_str()).or_insert(index);
    }
    let mut has_root = false;
    for (index, bone) in clip.skeleton.iter().enumerate() {
        checks.finite(format_args!("skeleton[{index}].offset"), &bone.offset);
        let at = format_args!("skeleton[{index}].parent");
        match bone.parent.as_deref() {
            None => {
                checks.require(
                    !has_root,
                    at,
                    "must name a parent: only one bone is the root",
                );
                has_root = true;
            }
            Some(parent) => match first_place.get(parent) {
                None => checks.require(false, at, "must name a bone of the skeleton"),
                Some(&place) => {
                    checks.require(place < index, at, "must name a bone listed before this one");
                }
            },
        }
    }
}

fn track_rules(checks: &mut Checks, clip: &Clip) {
    let frames = clip.frames();
    checks.require(frames >= 2, "root.positions", "must have at least 2 frames");
    for (index, position) in clip.root.positions.iter().enumerate() {
        checks.finite(format_args!("root.positions[{index}]"), position);
    }
    for (index, rotation) in clip.root.rotations.iter().enumerate() {
        checks.unit_quaternion(format_args!("root.rotations[{index}]"), rotation);
    }
    let root_agrees = clip.root.rotations.len() == frames;
    checks.require(
        root_agrees,
        "root.rotations",
        "must have as many entries as the positions",
    );
    let root = clip.skeleton.iter().find(|b| b.parent.is_none());
    let bones: HashSet<&str> = clip.skeleton.iter().map(|b| b.name.as_str()).collect();
    let mut seen = HashSet::new();
    for (index, track) in clip.joints.iter().enumerate() {
        let at = format_args!("joints[{index}].joint");
        if track.joint.is_empty() {
            checks.not_empty(at, &track.joint);
        } else if !seen.insert(track.joint.as_str()) {
            checks.require(false, at, "must have only one track");
        } else if !bones.contains(track.joint.as_str()) {
            checks.require(false, at, "must name a bone of the skeleton");
        } else {
            checks.require(
                root.is_none_or(|r| r.name != track.joint),
                at,
                "must not be the root, which has its own track",
            );
        }
        for (frame, rotation) in track.rotations.iter().enumerate() {
            checks.unit_quaternion(format_args!("joints[{index}].rotations[{frame}]"), rotation);
        }
        checks.require(
            !root_agrees || track.rotations.len() == frames,
            format_args!("joints[{index}].rotations"),
            "must have as many entries as the root's positions",
        );
    }
}

/// A cyclic clip's last frame is the first frame of the next cycle (§6.2). Rules that would only
/// repeat another broken rule (a wrong length, a value that is no rotation) are left out.
fn closing_rules(checks: &mut Checks, clip: &Clip) {
    let frames = clip.frames();
    if frames < 2 || clip.root.rotations.len() != frames {
        return;
    }
    let last = frames - 1;
    let (first_at, last_at) = (clip.root.positions[0], clip.root.positions[last]);
    checks.require(
        !(first_at[1].is_finite() && last_at[1].is_finite())
            || (f64::from(last_at[1]) - f64::from(first_at[1])).abs() <= HEIGHT_TOLERANCE,
        format_args!("root.positions[{last}]"),
        "must close the cycle at the first frame's height",
    );
    let (first, last_rotation) = (clip.root.rotations[0], clip.root.rotations[last]);
    if is_unit(&first) && is_unit(&last_rotation) {
        let turn = multiply(normalise(last_rotation), conjugate(normalise(first)));
        checks.require(
            f32::hypot(turn[0], turn[2]) <= ROTATION_TOLERANCE,
            format_args!("root.rotations[{last}]"),
            "must close the cycle with the first frame's tilt",
        );
    }
    for (index, track) in clip.joints.iter().enumerate() {
        if let Some(path) = closing_joint(track, frames) {
            checks.require(
                false,
                format_args!("joints[{index}].rotations[{path}]"),
                "must close the cycle with the first frame's rotation",
            );
        }
    }
}

/// The place of the closing frame of a track when it does not match the first frame.
fn closing_joint(track: &JointTrack, frames: usize) -> Option<usize> {
    let (first, last) = (track.rotations.first()?, track.rotations.last()?);
    if track.rotations.len() != frames || !is_unit(first) || !is_unit(last) {
        return None;
    }
    let difference = multiply(conjugate(normalise(*first)), normalise(*last));
    let vector = f32::hypot(f32::hypot(difference[0], difference[1]), difference[2]);
    (vector > ROTATION_TOLERANCE).then_some(frames - 1)
}
