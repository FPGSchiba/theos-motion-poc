//! The arithmetic of laying one clip over another: the weight, the blend of two rotations, the
//! limits of a joint and the velocity of a blended rotation.

use glam::{DQuat, DVec3};
use motion_clips::rotation::{array, exp, log, quat};
use motion_formats::angles::{joint_angles, rotation_from_angles};
use motion_formats::body::Joint;

/// How long a later clip takes to reach its full weight, and to give it back at its end, in s.
pub const BLEND_SECONDS: f64 = 0.25;

/// The weight of a clip that plays for `length` s, `elapsed` s after its start: from 0 to 1 over
/// the first [`BLEND_SECONDS`] and back over the last, smoothed by `3w² - 2w³`.
pub(super) fn weight(elapsed: f64, length: f64) -> f64 {
    let w = (elapsed.min(length - elapsed) / BLEND_SECONDS).clamp(0.0, 1.0);
    w * w * (3.0 - 2.0 * w)
}

/// The rotation the share `w` of the shorter way from `a` to `b`.
pub(super) fn slerp(a: DQuat, b: DQuat, w: f64) -> DQuat {
    (a * exp(w * log(a.inverse() * b))).normalize()
}

/// The rotation of `joint` nearest to `rotation` by its angles: each is clamped to its limits.
pub(super) fn within_limits(rotation: DQuat, joint: &Joint) -> DQuat {
    let angles: Vec<f32> = joint_angles(array(rotation), joint)
        .into_iter()
        .zip(&joint.axes)
        .map(|(angle, axis)| angle.clamp(axis.limits.min, axis.limits.max))
        .collect();
    quat(rotation_from_angles(&angles, joint))
}

/// The angular velocity of a joint that turns from `before` to `after` in `seconds`, in the joint
/// frame on the parent's side.
pub(super) fn angular_velocity(before: DQuat, after: DQuat, seconds: f64, joint: &Joint) -> DVec3 {
    let frame = joint.frame.map_or(DQuat::IDENTITY, quat);
    frame.inverse() * (log(after * before.inverse()) / seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_weight_rises_and_falls_smoothly_over_a_quarter_of_a_second() {
        let expected = [
            (0.0, 0.0),
            (0.0625, 0.15625),
            (0.125, 0.5),
            (0.25, 1.0),
            (0.6, 1.0),
            (0.95, 1.0),
            (1.1375, 0.15625),
            (1.2, 0.0),
        ];
        for (elapsed, want) in expected {
            let got = weight(elapsed, 1.2);
            assert!((got - want).abs() < 1e-12, "{elapsed} s: {got}");
        }
    }

    #[test]
    fn a_blend_goes_the_shorter_way_whatever_the_signs() {
        let about_y = motion_clips::rotation::about_y;
        for b in [about_y(1.0), -about_y(1.0)] {
            let quarter = slerp(about_y(0.2), b, 0.25);
            assert!((motion_clips::rotation::yaw(quarter) - 0.4).abs() < 1e-12);
        }
    }
}
