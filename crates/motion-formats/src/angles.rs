//! What a joint's angles are, and the way back from angles to a rotation. The rules are those of
//! §5.3 of the P01 spec; they are the measure of a Rapier 0.36.1 motor, so a target written in
//! these angles needs no conversion.
//!
//! The rotation of a joint is `r` = inverse(parent) · child. Seen from the joint's frame `f` it
//! is `q = inverse(f) · r · f`. The angle about axis `i` is `2·asin(q_i)`. It is not an Euler
//! angle, and it stops being what a Rapier limit measures when several axes are bent.

use crate::body::Joint;
use crate::quaternion::{IDENTITY, conjugate, multiply, normalise, upper_half};

/// The angle of the joint about each of its axes, in the order of the file.
///
/// A rotation the joint cannot reach is replaced first by one it can: what turns about a locked
/// axis is dropped and the rest scaled back to length 1, or the identity when nothing is left. A
/// rotation of length 0 counts as the identity.
///
/// A failed simulation stays visible: when any part of `rotation` is NaN or infinite, every angle
/// of the joint is NaN.
#[must_use]
pub fn joint_angles(rotation: [f32; 4], joint: &Joint) -> Vec<f32> {
    let Some(reachable) = reachable_in_frame(rotation, joint) else {
        return vec![f32::NAN; joint.axes.len()];
    };
    joint
        .axes
        .iter()
        .map(|axis| 2.0 * reachable[axis.axis.index()].clamp(-1.0, 1.0).asin())
        .collect()
}

/// The nearest rotation `r` that the joint can take: what turns about a locked axis is dropped and
/// the rest scaled back to length 1, or the identity when nothing is left. It is the rule
/// [`joint_angles`] applies, so both rotations have the same angles. Limits are not applied.
///
/// The result has `w ≥ 0`. When any part of `rotation` is NaN or infinite, it is four NaN.
#[must_use]
pub fn reachable_rotation(rotation: [f32; 4], joint: &Joint) -> [f32; 4] {
    let Some(q) = reachable_in_frame(rotation, joint) else {
        return [f32::NAN; 4];
    };
    let frame = frame_of(joint);
    upper_half(normalise(multiply(frame, multiply(q, conjugate(frame)))))
}

/// The nearest rotation the joint can take, seen from its frame and with `w ≥ 0`; `None` when
/// `rotation` is not finite.
fn reachable_in_frame(rotation: [f32; 4], joint: &Joint) -> Option<[f32; 4]> {
    if !rotation.iter().all(|p| p.is_finite()) {
        return None;
    }
    let frame = frame_of(joint);
    let q = upper_half(normalise(multiply(
        conjugate(frame),
        multiply(rotation, frame),
    )));
    let mut reachable = [0.0, 0.0, 0.0, q[3]];
    for axis in &joint.axes {
        reachable[axis.axis.index()] = q[axis.axis.index()];
    }
    Some(upper_half(normalise(reachable)))
}

/// The rotation `r` of a joint that has the given angles about its axes. A missing angle counts
/// as 0 and an extra one is ignored.
///
/// Sets `q_i = sin(angle_i / 2)` and `w = sqrt(1 - Σ q_i²)`. When the sum of squares exceeds 1
/// the three parts are scaled to length 1 and `w` is 0: such targets belong to no rotation, so
/// [`joint_angles`] does not give them back.
///
/// When an angle that is used (one for an axis of the joint) is NaN or infinite, the result is
/// four NaN, so that a failed simulation stays visible.
#[must_use]
pub fn rotation_from_angles(angles: &[f32], joint: &Joint) -> [f32; 4] {
    if joint.axes.iter().zip(angles).any(|(_, a)| !a.is_finite()) {
        return [f32::NAN; 4];
    }
    let mut parts = [0.0_f32; 3];
    for (axis, angle) in joint.axes.iter().zip(angles) {
        parts[axis.axis.index()] = (angle / 2.0).sin();
    }
    let squares: f32 = parts.iter().map(|p| p * p).sum();
    let (parts, w) = if squares > 1.0 {
        let length = squares.sqrt();
        (parts.map(|p| p / length), 0.0)
    } else {
        (parts, (1.0 - squares).sqrt())
    };
    let q = [parts[0], parts[1], parts[2], w];
    let frame = frame_of(joint);
    normalise(multiply(frame, multiply(q, conjugate(frame))))
}

/// The frame of a joint, the identity when it has none.
fn frame_of(joint: &Joint) -> [f32; 4] {
    joint.frame.map_or(IDENTITY, normalise)
}

#[cfg(test)]
mod tests;
