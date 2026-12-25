//! Retargeting: a raw clip of a source skeleton becomes a clip of the body (§5.2 of the phase
//! spec).
//!
//! Rotations are copied through the joint map's turns, folded into the body's joints and made
//! reachable for their axes; the root follows the source's hip centre, scaled by leg length.
//! Everything is computed in `f64`; the clip's `f32` is read once at the start and written once
//! at the end.

mod bones;
mod legs;
mod source;

use glam::{DQuat, DVec3};
use motion_clips::rotation::{angle, array, array3, quat, vec3};
use motion_formats::FormatError;
use motion_formats::angles::reachable_rotation;
use motion_formats::body::{self, Body};
use motion_formats::clip::{self, Bone, Clip, JointTrack, RootTrack};
use motion_formats::{FormatName, FormatVersion};

use crate::map::JointMap;
use bones::Link;
use legs::Legs;
use source::Source;

/// A retargeted clip and what retargeting lost.
#[derive(Debug, Clone, PartialEq)]
pub struct Retargeted {
    /// The clip of the body.
    pub clip: Clip,
    /// For every joint of the body, in the order of `body.joints`, the most its rotation was
    /// changed in any frame.
    pub dropped: Vec<JointDrop>,
}

/// How much of a joint's rotation its axes could not take.
#[derive(Debug, Clone, PartialEq)]
pub struct JointDrop {
    /// The joint.
    pub joint: String,
    /// The largest angle in any frame between the rotation the source asked for and the one the
    /// joint can take, in degrees.
    pub degrees: f64,
}

/// Why a clip could not be retargeted.
#[derive(Debug, thiserror::Error)]
pub enum RetargetError {
    /// The map has no entry for a part of the body.
    #[error("the joint map has no entry for part `{part}`")]
    MissingPart {
        /// The part.
        part: String,
    },
    /// The map has an entry for a part the body does not have.
    #[error("the joint map names part `{part}`, which the body does not have")]
    UnknownPart {
        /// The part.
        part: String,
    },
    /// The map names a bone that is not in the clip.
    #[error("part `{part}` is mapped to bone `{bone}`, which the clip does not have")]
    MissingBone {
        /// The part.
        part: String,
        /// The bone.
        bone: String,
    },
    /// The body has no foot with a chain of at least two joints, or a leg has length 0.
    #[error("the body or the source has no legs to measure (a part with the role Foot is needed)")]
    NoLegs,
    /// The clip given is not a valid clip.
    #[error("the clip is not valid: {0}")]
    Clip(#[source] FormatError),
    /// The body given is not a valid body.
    #[error("the body is not valid: {0}")]
    Body(#[source] FormatError),
    /// The clip that came out breaks a rule; the retargeting has a bug.
    #[error("the retargeted clip is not valid: {0}")]
    Result(#[source] FormatError),
}

/// A joint of the body as the places of its two parts.
struct JointEnds {
    parent: usize,
    child: usize,
}

/// What one frame gives.
struct Frame {
    position: DVec3,
    rotation: DQuat,
    joints: Vec<[f32; 4]>,
    degrees: Vec<f64>,
}

/// Retargets `clip` to `body` by `map`.
///
/// # Errors
/// A [`RetargetError`]: a map that does not fit the body and the clip, no legs, or an invalid
/// clip or body.
pub fn retarget(clip: &Clip, map: &JointMap, body: &Body) -> Result<Retargeted, RetargetError> {
    clip::validate(clip).map_err(RetargetError::Clip)?;
    body::validate(body).map_err(RetargetError::Body)?;
    let source = Source::new(clip);
    let links = bones::link(map, &source, body)?;
    let legs = Legs::measure(&source, body, &links, map.ankle_height)?;
    let pelvis = body.pelvis().ok_or(RetargetError::NoLegs)?;
    let ends: Vec<JointEnds> = body
        .joints
        .iter()
        .map(|j| JointEnds {
            parent: body.part_index(&j.parent).unwrap_or(pelvis),
            child: body.part_index(&j.child).unwrap_or(pelvis),
        })
        .collect();
    let frames: Vec<Frame> = (0..source.frames())
        .map(|f| frame(&source, &links, &legs, body, &ends, pelvis, f))
        .collect();
    let dropped = body
        .joints
        .iter()
        .enumerate()
        .map(|(j, joint)| JointDrop {
            joint: joint.name.clone(),
            degrees: frames.iter().map(|f| f.degrees[j]).fold(0.0, f64::max),
        })
        .collect();
    let result = assemble(clip, body, &frames);
    clip::validate(&result).map_err(RetargetError::Result)?;
    clip::check_with_body(&result, body).map_err(RetargetError::Result)?;
    Ok(Retargeted {
        clip: result,
        dropped,
    })
}

/// The root and the joint rotations of one frame.
fn frame(
    source: &Source<'_>,
    links: &[Link],
    legs: &Legs,
    body: &Body,
    ends: &[JointEnds],
    pelvis: usize,
    frame: usize,
) -> Frame {
    let world = source.world(frame);
    let parts: Vec<DQuat> = links
        .iter()
        .map(|l| (world.rotations[l.bone] * l.turn).normalize())
        .collect();
    let mut joints = Vec::with_capacity(ends.len());
    let mut degrees = Vec::with_capacity(ends.len());
    for (joint, end) in body.joints.iter().zip(ends) {
        let asked = (parts[end.parent].inverse() * parts[end.child]).normalize();
        let given = reachable_rotation(array(asked), joint);
        degrees.push(angle(asked.inverse() * quat(given)).to_degrees());
        joints.push(given);
    }
    let hip = legs.source_hip_centre(&world) * legs.scale + DVec3::new(0.0, legs.height, 0.0);
    let to_hip = legs.rest_hip_centre - vec3(body.parts[pelvis].position);
    Frame {
        position: hip - parts[pelvis] * to_hip,
        rotation: parts[pelvis],
        joints,
        degrees,
    }
}

/// The clip of the body from the frames.
fn assemble(clip: &Clip, body: &Body, frames: &[Frame]) -> Clip {
    let order = part_order(body);
    let place = |part: &str| {
        body.parent_joint(part).map_or_else(
            || {
                body.part_index(part)
                    .map_or(DVec3::ZERO, |i| vec3(body.parts[i].position))
            },
            |j| vec3(j.anchor),
        )
    };
    let skeleton = order
        .iter()
        .map(|&i| {
            let name = &body.parts[i].name;
            let parent = body.parent_joint(name).map(|j| j.parent.clone());
            let from = parent.as_deref().map_or(DVec3::ZERO, place);
            Bone {
                name: name.clone(),
                parent,
                offset: array3(place(name) - from),
            }
        })
        .collect();
    let joints = order
        .iter()
        .filter_map(|&i| {
            let at = body
                .joints
                .iter()
                .position(|j| j.child == body.parts[i].name)?;
            Some(JointTrack {
                joint: body.parts[i].name.clone(),
                rotations: frames.iter().map(|f| f.joints[at]).collect(),
            })
        })
        .collect();
    Clip {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: clip.name.clone(),
        source: clip.source.clone(),
        rate: clip.rate,
        body: Some(body.name.clone()),
        cyclic: clip.cyclic,
        skeleton,
        root: RootTrack {
            positions: frames.iter().map(|f| array3(f.position)).collect(),
            rotations: frames.iter().map(|f| array(f.rotation)).collect(),
        },
        joints,
    }
}

/// The parts with every part after its parent, the pelvis first.
fn part_order(body: &Body) -> Vec<usize> {
    let mut order: Vec<usize> = body.pelvis().into_iter().collect();
    let mut next = 0;
    while next < order.len() {
        let name = &body.parts[order[next]].name;
        order.extend(
            body.joints
                .iter()
                .filter(|j| &j.parent == name)
                .filter_map(|j| body.part_index(&j.child)),
        );
        next += 1;
    }
    order
}
