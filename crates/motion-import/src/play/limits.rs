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

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use motion_clips::rotation::exp;
    use motion_formats::body::{Axis, JointAxis, Limits, Motor};

    use super::*;

    const MOTOR: Motor = Motor {
        stiffness: 0.0,
        damping: 0.0,
        max_torque: 0.0,
    };

    fn axis(axis: Axis, min: f32, max: f32) -> JointAxis {
        JointAxis {
            axis,
            limits: Limits { min, max },
            motor: MOTOR,
        }
    }

    fn joint(frame: Option<[f32; 4]>, axes: Vec<JointAxis>) -> JointLimits {
        JointLimits::new(&Joint {
            name: "limits".into(),
            parent: "a".into(),
            child: "b".into(),
            anchor: [0.0; 3],
            frame,
            axes,
        })
    }

    #[test]
    fn nothing_is_beyond_inside_the_limits_and_at_a_limit() {
        let limits = joint(None, vec![axis(Axis::Y, -1.0, 0.5)]);
        assert_eq!(limits.beyond(exp(DVec3::Y * 0.2)), 0.0);
        assert!(limits.beyond(exp(DVec3::Y * 0.5)) < 1e-12);
        assert_eq!(limits.beyond(DQuat::IDENTITY), 0.0);
    }

    #[test]
    fn the_excess_is_measured_from_the_nearer_end() {
        let limits = joint(None, vec![axis(Axis::Y, -1.0, 0.5)]);
        assert!((limits.beyond(exp(DVec3::Y * 0.8)) - 0.3).abs() < 1e-12);
        assert!((limits.beyond(exp(DVec3::Y * -1.25)) - 0.25).abs() < 1e-12);
        // The same rotation as -q gives the same excess.
        assert!((limits.beyond(-exp(DVec3::Y * 0.8)) - 0.3).abs() < 1e-12);
    }

    #[test]
    fn a_joint_with_several_axes_reports_the_worst_axis() {
        let limits = joint(
            None,
            vec![
                axis(Axis::X, -0.5, 0.5),
                axis(Axis::Y, -0.5, 0.5),
                axis(Axis::Z, -0.5, 0.5),
            ],
        );
        let turn = exp(DVec3::new(0.7, 0.1, -0.9));
        // Rapier's measure of one axis is 2·atan2(q_i, w) of the whole rotation.
        let (about_x, about_z) = (
            2.0 * libm::atan2(turn.x, turn.w),
            2.0 * libm::atan2(turn.z, turn.w),
        );
        let want = (about_x - 0.5).max(-0.5 - about_z);
        assert!(want > 0.0);
        assert!(
            (limits.beyond(turn) - want).abs() < 1e-12,
            "{} {want}",
            limits.beyond(turn)
        );
    }

    #[test]
    fn a_locked_axis_has_no_limit() {
        let limits = joint(None, vec![axis(Axis::Y, -0.5, 0.5)]);
        assert_eq!(limits.beyond(exp(DVec3::X * 2.0)), 0.0);
    }

    #[test]
    fn the_axes_of_a_joint_with_a_frame_are_turned_by_it() {
        // The frame turns the joint's Y axis onto the world's -X axis (a quarter turn about Z).
        let frame = exp(DVec3::Z * std::f64::consts::FRAC_PI_2);
        let limits = joint(
            Some(motion_clips::rotation::array(frame)),
            vec![axis(Axis::Y, -0.5, 0.5)],
        );
        assert!((limits.beyond(exp(DVec3::X * -0.8)) - 0.3).abs() < 1e-6);
        assert!(limits.beyond(exp(DVec3::Y * 0.8)) < 1e-6);
    }
}
