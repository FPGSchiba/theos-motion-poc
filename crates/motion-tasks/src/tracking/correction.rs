//! What the policy does to the motor targets (P10 spec, §5.3): a correction on top of the clip's
//! angles.

use motion_formats::body::{Body, Limits};
use motion_formats::episode::Target;

/// The target of an axis: clip + correction, within the limits or the clip's own angle beyond them.
///
/// A correction of 0 gives the clip's angle bit for bit, wherever it is. A number that is not finite
/// stays one, and the world refuses it.
#[must_use]
pub fn corrected(clip: f32, correction: f32, limits: &Limits) -> f32 {
    // `-0.0 + 0.0` is `0.0`, so adding nothing would not give every angle back in bits.
    if correction == 0.0 {
        return clip;
    }
    (clip + correction).clamp(limits.min.min(clip), limits.max.max(clip))
}

/// Adds one correction to the target of every motor axis of `body`, in axis-list order. The
/// velocities stay the clip's.
pub(super) fn correct(targets: &mut [Target], corrections: &[f32], body: &Body) {
    let axes = body.joints.iter().flat_map(|joint| &joint.axes);
    for ((target, &correction), axis) in targets.iter_mut().zip(corrections).zip(axes) {
        target.angle = corrected(target.angle, correction, &axis.limits);
    }
}
