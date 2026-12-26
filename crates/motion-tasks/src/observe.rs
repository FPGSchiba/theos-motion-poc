//! The observation terms of a body, written into slices. Nothing here is specific to a task.

use glam::{Quat, Vec3};
use motion_formats::angles;
use motion_formats::body::{Body, Joint};
use motion_formats::episode::PartState;

use crate::TaskError;

/// World down, the direction of gravity.
const DOWN: Vec3 = Vec3::NEG_Y;

/// The vector `v` of the world seen from a frame turned by `q` (`[x, y, z, w]`).
fn seen_from(q: Quat, v: [f32; 3]) -> [f32; 3] {
    (q.inverse() * Vec3::from_array(v)).to_array()
}

/// A joint with the places of its two parts in the part list.
#[derive(Clone, Debug)]
struct Link {
    joint: Joint,
    parent: usize,
    child: usize,
    frame: Quat,
}

/// The places of a body's pelvis and joints, found once, so the terms read the part states by index.
///
/// Every method takes the states of all parts in body order and panics on a shorter slice; the
/// caller builds the frame from the body whose states it passes.
#[derive(Clone, Debug)]
pub struct BodyFrame {
    pelvis: usize,
    links: Vec<Link>,
}

impl BodyFrame {
    /// Finds the pelvis and the parent and child part of every joint.
    ///
    /// # Errors
    /// [`TaskError::Observe`] when the body has no pelvis or a joint names a part it does not have.
    pub fn new(body: &Body) -> Result<Self, TaskError> {
        let pelvis = body.pelvis().ok_or_else(|| TaskError::Observe {
            part: String::new(),
            message: "the body has no part with the role pelvis".to_owned(),
        })?;
        let find = |joint: &Joint, name: &str| {
            body.part_index(name).ok_or_else(|| TaskError::Observe {
                part: name.to_owned(),
                message: format!("joint `{}` names a part the body does not have", joint.name),
            })
        };
        let links = body
            .joints
            .iter()
            .map(|joint| {
                Ok(Link {
                    parent: find(joint, &joint.parent)?,
                    child: find(joint, &joint.child)?,
                    frame: joint.frame.map_or(Quat::IDENTITY, Quat::from_array),
                    joint: joint.clone(),
                })
            })
            .collect::<Result<Vec<_>, TaskError>>()?;
        Ok(Self { pelvis, links })
    }

    /// The direction of gravity in the pelvis frame; writes 3 numbers.
    pub fn gravity(&self, parts: &[PartState], out: &mut [f32]) {
        let q = Quat::from_array(parts[self.pelvis].rotation);
        out[..3].copy_from_slice(&(q.inverse() * DOWN).to_array());
    }

    /// The angular velocity of the pelvis in its own frame; writes 3 numbers.
    pub fn pelvis_angular_velocity(&self, parts: &[PartState], out: &mut [f32]) {
        let pelvis = &parts[self.pelvis];
        out[..3].copy_from_slice(&seen_from(
            Quat::from_array(pelvis.rotation),
            pelvis.angular_velocity,
        ));
    }

    /// The velocity of the pelvis in its own frame; writes 3 numbers.
    pub fn pelvis_velocity(&self, parts: &[PartState], out: &mut [f32]) {
        let pelvis = &parts[self.pelvis];
        out[..3].copy_from_slice(&seen_from(
            Quat::from_array(pelvis.rotation),
            pelvis.velocity,
        ));
    }

    /// The height of the pelvis above flat ground at `y = 0`, in m.
    #[must_use]
    pub fn pelvis_height(&self, parts: &[PartState]) -> f32 {
        parts[self.pelvis].position[1]
    }

    /// The angle of every motor axis, in axis-list order (`joint_angles` of the body format).
    pub fn joint_angles(&self, parts: &[PartState], out: &mut [f32]) {
        let mut at = 0;
        for link in &self.links {
            let rotation = Quat::from_array(parts[link.parent].rotation).inverse()
                * Quat::from_array(parts[link.child].rotation);
            for angle in angles::joint_angles(rotation.to_array(), &link.joint) {
                out[at] = angle;
                at += 1;
            }
        }
    }

    /// The angular velocity of every motor axis, in axis-list order: the child's angular velocity
    /// minus the parent's, in the frame `R_parent · f` of the joint, along the axis.
    pub fn joint_velocities(&self, parts: &[PartState], out: &mut [f32]) {
        let mut at = 0;
        for link in &self.links {
            let (parent, child) = (&parts[link.parent], &parts[link.child]);
            let relative = [
                child.angular_velocity[0] - parent.angular_velocity[0],
                child.angular_velocity[1] - parent.angular_velocity[1],
                child.angular_velocity[2] - parent.angular_velocity[2],
            ];
            let joint_frame = Quat::from_array(parent.rotation) * link.frame;
            let seen = (joint_frame.inverse() * Vec3::from_array(relative)).to_array();
            for axis in &link.joint.axes {
                out[at] = seen[axis.axis.index()];
                at += 1;
            }
        }
    }
}
