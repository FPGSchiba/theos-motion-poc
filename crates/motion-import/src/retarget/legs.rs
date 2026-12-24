//! The legs of the body and of the source: how much to scale the root's motion, how high to put
//! it, and which bones are the hips.

use glam::DVec3;
use motion_clips::rotation::vec3;
use motion_formats::body::{Body, Joint, Role};

use super::RetargetError;
use super::bones::Link;
use super::source::{Source, World};

/// What the retargeting needs from the legs.
pub(super) struct Legs {
    /// The body's leg length over the source's.
    pub scale: f64,
    /// Added to the height of the scaled hip centre, in m.
    pub height: f64,
    /// The source bones of the hip joints (the top joint of every leg).
    hips: Vec<usize>,
    /// The middle between the body's hip anchors in the rest pose.
    pub rest_hip_centre: DVec3,
}

impl Legs {
    /// Measures the legs: every part with the role `Foot` has a chain of joints up to the pelvis.
    /// The length of a leg is the sum of the distances between consecutive joint anchors; for the
    /// source, between the bones of the same parts in its zero pose. Both are the mean over the
    /// feet.
    pub fn measure(
        source: &Source<'_>,
        body: &Body,
        links: &[Link],
        ankle_height: f64,
    ) -> Result<Self, RetargetError> {
        let chains: Vec<Vec<&Joint>> = body
            .parts
            .iter()
            .filter(|part| part.roles.as_ref().is_some_and(|r| r.contains(&Role::Foot)))
            .map(|part| chain(body, &part.name))
            .collect();
        if chains.is_empty() || chains.iter().any(|c| c.len() < 2) {
            return Err(RetargetError::NoLegs);
        }
        let rest = source.rest_positions();
        let bone_of = |joint: &Joint| {
            body.part_index(&joint.child)
                .map(|part| links[part].bone)
                .ok_or(RetargetError::NoLegs)
        };
        let mut body_length = 0.0;
        let mut source_length = 0.0;
        let mut hips = Vec::new();
        let mut hip_sum = DVec3::ZERO;
        let mut ankle_sum = 0.0;
        for joints in &chains {
            let anchors: Vec<DVec3> = joints.iter().map(|j| vec3(j.anchor)).collect();
            body_length += anchors.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
            let bones = joints
                .iter()
                .map(|j| bone_of(j))
                .collect::<Result<Vec<_>, _>>()?;
            source_length += bones
                .windows(2)
                .map(|w| rest[w[0]].distance(rest[w[1]]))
                .sum::<f64>();
            hips.push(bones[0]);
            hip_sum += anchors[0];
            ankle_sum += anchors[anchors.len() - 1].y;
        }
        let scale = body_length / source_length;
        if !(body_length > 0.0 && source_length > 0.0 && scale.is_finite()) {
            return Err(RetargetError::NoLegs);
        }
        let feet = usize_to_f64(chains.len());
        Ok(Self {
            scale,
            height: ankle_sum / feet - scale * ankle_height,
            hips,
            rest_hip_centre: hip_sum / feet,
        })
    }

    /// The middle between the source's hip joints in one frame.
    pub fn source_hip_centre(&self, world: &World) -> DVec3 {
        self.hips
            .iter()
            .map(|&bone| world.positions[bone])
            .sum::<DVec3>()
            / usize_to_f64(self.hips.len())
    }
}

/// The joints from the pelvis down to `part`, the top one first.
fn chain<'a>(body: &'a Body, part: &str) -> Vec<&'a Joint> {
    let mut joints = Vec::new();
    let mut at = part;
    while let Some(joint) = body.parent_joint(at) {
        joints.push(joint);
        at = &joint.parent;
        if joints.len() > body.joints.len() {
            break;
        }
    }
    joints.reverse();
    joints
}

#[expect(clippy::cast_precision_loss, reason = "a count of feet is tiny")]
fn usize_to_f64(n: usize) -> f64 {
    n as f64
}
