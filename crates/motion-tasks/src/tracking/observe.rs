//! The observation every tracking task begins with (P10 spec, §5.3): the doll and the clip side by
//! side.
//!
//! The terms the doll shares with `standing` come from [`BodyFrame`]; the clip's pelvis is seen from
//! the doll's pelvis in `f64`, so nothing in it depends on the place or the heading in the world.

use glam::{DMat3, DQuat, DVec3};
use motion_clips::rotation::{quat, vec3};
use motion_formats::body::{Body, Role};
use motion_formats::episode::{PartState, Step, Target};
use motion_metrics::touches_ground;

use crate::TaskError;
use crate::observe::BodyFrame;
use crate::parts::{first_with_role, with_role};

/// What the observation is written from.
pub struct View<'a> {
    /// The last step: the doll's parts and contacts at its end.
    pub now: &'a Step,
    /// The last correction, before the delay.
    pub last_action: &'a [f32],
    /// The state of every part of the clip at the end of the last step.
    pub clip_now: &'a [PartState],
    /// The clip's targets for the step to come.
    pub clip_next: &'a [Target],
}

/// Writes the 183 numbers of a tracking task into a slice, in the order of its layout.
#[derive(Clone, Debug)]
pub struct Observer {
    frame: BodyFrame,
    pelvis: usize,
    feet: [usize; 2],
    axes: usize,
}

fn write_vec3(v: DVec3, out: &mut [f32]) {
    let narrowed = motion_clips::rotation::array3(v);
    out[..3].copy_from_slice(&narrowed);
}

impl Observer {
    /// The observer of `body`.
    ///
    /// # Errors
    /// [`TaskError::Observe`] when the body has no pelvis, a joint names a part it lacks, or it
    /// does not have exactly two parts with the role `Foot`.
    pub fn new(body: &Body) -> Result<Self, TaskError> {
        let frame = BodyFrame::new(body)?;
        let pelvis = first_with_role(body, Role::Pelvis, "Pelvis")?;
        let feet: [usize; 2] =
            with_role(body, Role::Foot)
                .try_into()
                .map_err(|found: Vec<usize>| TaskError::Observe {
                    part: String::new(),
                    message: format!(
                        "the layout has two foot contacts, but the body has {} parts with the role Foot",
                        found.len()
                    ),
                })?;
        Ok(Self {
            frame,
            pelvis,
            feet,
            axes: body.axis_count(),
        })
    }

    /// The number of numbers [`Observer::write`] writes: 183 for the human body.
    #[must_use]
    pub fn size(&self) -> usize {
        // Three body vectors, five terms per axis, two foot contacts, and the clip's pelvis (12).
        9 + 5 * self.axes + 2 + 12
    }

    /// Writes the observation in layout order; `out` must hold [`Observer::size`] numbers and the
    /// view's slices at least the lengths of the body: a shorter slice panics, as in `BodyFrame` (the
    /// caller checks the lengths).
    pub fn write(&self, view: &View<'_>, out: &mut [f32]) {
        let (frame, parts, axes) = (&self.frame, &view.now.parts, self.axes);
        frame.gravity(parts, &mut out[0..3]);
        frame.pelvis_angular_velocity(parts, &mut out[3..6]);
        frame.pelvis_velocity(parts, &mut out[6..9]);
        let mut at = 9;
        frame.joint_angles(parts, &mut out[at..at + axes]);
        at += axes;
        frame.joint_velocities(parts, &mut out[at..at + axes]);
        at += axes;
        for (slot, &foot) in out[at..at + 2].iter_mut().zip(&self.feet) {
            *slot = f32::from(u8::from(touches_ground(view.now, foot)));
        }
        at += 2;
        out[at..at + axes].copy_from_slice(&view.last_action[..axes]);
        at += axes;
        for (slot, target) in out[at..at + axes].iter_mut().zip(&view.clip_next[..axes]) {
            *slot = target.angle;
        }
        at += axes;
        for (slot, target) in out[at..at + axes].iter_mut().zip(&view.clip_next[..axes]) {
            *slot = target.velocity;
        }
        at += axes;
        clip_pelvis(
            &parts[self.pelvis],
            &view.clip_now[self.pelvis],
            &mut out[at..at + 12],
        );
    }
}

/// The clip's pelvis seen from the doll's: offset (3), the first two columns of the relative
/// rotation (6) and velocity (3).
fn clip_pelvis(doll: &PartState, clip: &PartState, out: &mut [f32]) {
    let to_doll: DQuat = quat(doll.rotation).inverse();
    write_vec3(
        to_doll * (vec3(clip.position) - vec3(doll.position)),
        &mut out[0..3],
    );
    let relative = DMat3::from_quat((to_doll * quat(clip.rotation)).normalize());
    write_vec3(relative.x_axis, &mut out[3..6]);
    write_vec3(relative.y_axis, &mut out[6..9]);
    write_vec3(to_doll * vec3(clip.velocity), &mut out[9..12]);
}
