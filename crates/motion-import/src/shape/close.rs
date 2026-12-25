//! Closing a loop: the gap between the first and the last frame is spread evenly over the cycle,
//! so that the last frame is the first frame of the next cycle (§5.5 of the phase spec).
//!
//! For frame `k` of `n` and `s = k / n`: a joint's rotation `q` becomes
//! `q · exp(s · log(inverse(q_n) · q_0))`, the root's rotation becomes
//! `exp(s · log(q_0 · inverse(q_n))) · q`, and its height gains `s · (y_0 - y_n)`. Then every
//! joint is made reachable for its axes again, since a joint with two axes can leave them by the
//! product. The closing frame is copied from frame 0.

use glam::DQuat;
use motion_clips::rotation::{angle, array, exp, log, quat};
use motion_formats::angles::reachable_rotation;
use motion_formats::body::{Body, Joint};
use motion_formats::clip::{Clip, JointTrack, RootTrack};

use super::{MAX_HEIGHT_GAP, MAX_ROTATION_GAP_DEGREES, ShapeError};

/// Whether `value` is beyond `limit`: a value of exactly the limit passes.
fn beyond(value: f64, limit: f64) -> bool {
    value > limit
}

/// A count of frames as `f64`.
#[expect(
    clippy::cast_precision_loss,
    reason = "a clip has far fewer than 2^52 frames"
)]
fn count(n: usize) -> f64 {
    n as f64
}

/// The clip closed to a loop, with `cyclic` set.
pub(super) fn close(clip: &Clip, body: &Body) -> Result<Clip, ShapeError> {
    let last = clip.frames() - 1;
    check_gaps(clip, body, last)?;
    let n = count(last);
    let roots = clip
        .root
        .rotations
        .iter()
        .map(|q| quat(*q))
        .collect::<Vec<_>>();
    let drift = log(roots[0] * roots[last].inverse());
    let mut turned: Vec<DQuat> = Vec::with_capacity(roots.len());
    for (k, q) in roots.iter().enumerate() {
        let mut next = (exp(drift * (count(k) / n)) * *q).normalize();
        if turned.last().is_some_and(|before| before.dot(next) < 0.0) {
            next = -next;
        }
        turned.push(next);
    }
    let rise = f64::from(clip.root.positions[0][1]) - f64::from(clip.root.positions[last][1]);
    let mut positions = clip.root.positions.clone();
    for (k, p) in positions.iter_mut().enumerate() {
        p[1] = narrow_height(f64::from(p[1]) + rise * (count(k) / n));
    }
    let mut rotations: Vec<[f32; 4]> = turned.into_iter().map(array).collect();
    positions[last][1] = clip.root.positions[0][1];
    rotations[last] = clip.root.rotations[0];
    Ok(Clip {
        cyclic: true,
        root: RootTrack {
            positions,
            rotations,
        },
        joints: clip
            .joints
            .iter()
            .map(|track| closed_track(track, body, n))
            .collect(),
        ..clip.clone()
    })
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the height of a file is f32; this is where it is narrowed"
)]
fn narrow_height(y: f64) -> f32 {
    y as f32
}

/// The body's joint whose child is the part of this track.
fn joint_of<'a>(body: &'a Body, track: &JointTrack) -> Option<&'a Joint> {
    body.joints.iter().find(|j| j.child == track.joint)
}

/// One joint's track, closed.
fn closed_track(track: &JointTrack, body: &Body, n: f64) -> JointTrack {
    let rotations: Vec<DQuat> = track.rotations.iter().map(|q| quat(*q)).collect();
    let (first, last) = (rotations[0], rotations[rotations.len() - 1]);
    let drift = log(last.inverse() * first);
    let joint = joint_of(body, track);
    let mut closed: Vec<[f32; 4]> = rotations
        .iter()
        .enumerate()
        .map(|(k, q)| {
            let spread = array((*q * exp(drift * (count(k) / n))).normalize());
            joint.map_or(spread, |j| reachable_rotation(spread, j))
        })
        .collect();
    let end = closed.len() - 1;
    closed[end] = closed[0];
    JointTrack {
        joint: track.joint.clone(),
        rotations: closed,
    }
}

/// Refuses a clip whose first and last frame are too far apart: first by a joint, then by the
/// root's rotation, then by the height.
fn check_gaps(clip: &Clip, body: &Body, last: usize) -> Result<(), ShapeError> {
    for track in &clip.joints {
        let gap =
            angle(quat(track.rotations[last]).inverse() * quat(track.rotations[0])).to_degrees();
        if beyond(gap, MAX_ROTATION_GAP_DEGREES) {
            let name = joint_of(body, track).map_or(&track.joint, |j| &j.name);
            return Err(ShapeError::JointGap {
                joint: name.clone(),
                degrees: gap,
            });
        }
    }
    let gap = angle(quat(clip.root.rotations[0]) * quat(clip.root.rotations[last]).inverse())
        .to_degrees();
    if beyond(gap, MAX_ROTATION_GAP_DEGREES) {
        let pelvis = body
            .pelvis()
            .map_or_else(String::new, |i| body.parts[i].name.clone());
        return Err(ShapeError::JointGap {
            joint: pelvis,
            degrees: gap,
        });
    }
    let metres =
        (f64::from(clip.root.positions[0][1]) - f64::from(clip.root.positions[last][1])).abs();
    if beyond(metres, MAX_HEIGHT_GAP) {
        return Err(ShapeError::HeightGap { metres });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gap_of_exactly_the_limit_passes() {
        assert!(!beyond(6.0, MAX_ROTATION_GAP_DEGREES));
        assert!(!beyond(0.03, MAX_HEIGHT_GAP));
        assert!(beyond(6.000_000_000_000_001, MAX_ROTATION_GAP_DEGREES));
        assert!(beyond(0.030_000_000_000_000_002, MAX_HEIGHT_GAP));
    }
}
