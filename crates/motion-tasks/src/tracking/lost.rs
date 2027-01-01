//! The early end of P10's spec, §5.2: the doll is lost.

use motion_clips::rotation::{angle, quat, vec3};
use motion_formats::episode::PartState;

use super::settings::LostLimits;

/// Whether the doll is lost: its pelvis is strictly more than `distance` from the clip's
/// horizontally, strictly more than `below` under it, or turned strictly more than `angle` away
/// from it. A doll above the clip is not lost for that. A number that is not finite is beyond no
/// limit here; the environment ends such an episode as broken.
#[must_use]
pub fn is_lost(limits: &LostLimits, doll: &PartState, clip: &PartState) -> bool {
    let apart = vec3(doll.position) - vec3(clip.position);
    let turn = angle(quat(doll.rotation).inverse() * quat(clip.rotation));
    apart.x.hypot(apart.z) > limits.distance || -apart.y > limits.below || turn > limits.angle
}
