//! How far the joints of a pose are beyond their limits.

use glam::DQuat;
use motion_clips::rotation::quat;
use motion_formats::body::{Body, Joint};

/// The limits of one joint of the body.
pub(super) struct JointLimits {
    name: String,
    frame: DQuat,
    /// Per axis: the index of x, y or z, and the lowest and the highest angle, in rad.
    axes: Vec<(usize, f64, f64)>,
}

/// The limits of every joint, in the order of `body.joints`.
pub(super) fn of(body: &Body) -> Vec<JointLimits> {
    body.joints.iter().map(JointLimits::new).collect()
}

impl JointLimits {
    fn new(joint: &Joint) -> Self {
        Self {
            name: joint.name.clone(),
            frame: joint.frame.map_or(DQuat::IDENTITY, quat),
            axes: joint
                .axes
                .iter()
                .map(|a| {
                    (
                        a.axis.index(),
                        f64::from(a.limits.min),
                        f64::from(a.limits.max),
                    )
                })
                .collect(),
        }
    }

    /// The joint's name.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// The most by which an axis of `rotation` is beyond its limit, in rad; 0 when none is.
    ///
    /// The angle about axis `i` is `2·atan2(q_i, w)` of the rotation in the joint's frame, taken
    /// with `w ≥ 0`: the measure of a Rapier limit.
    pub(super) fn beyond(&self, rotation: DQuat) -> f64 {
        let seen = (self.frame.inverse() * rotation * self.frame).normalize();
        let seen = if seen.w < 0.0 { -seen } else { seen };
        let parts = seen.to_array();
        self.axes
            .iter()
            .map(|&(index, min, max)| {
                let angle = 2.0 * libm::atan2(parts[index], seen.w);
                (min - angle).max(angle - max).max(0.0)
            })
            .fold(0.0, f64::max)
    }
}
