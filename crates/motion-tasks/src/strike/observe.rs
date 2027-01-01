//! What the policy is told of a strike (P12 spec, §5.3), after the numbers every tracking task has.

use motion_clips::rotation::{array3, quat, vec3};
use motion_formats::episode::PartState;

use super::schedule::Strike;
use crate::numbers::narrow;

/// Writes `strike_told`, `strike_seconds` and `strike_target` before step `next` into `out`, which holds
/// five numbers. `pelvis` is the doll's, now. All are 0 while none of `strikes` is told; at most one is.
pub fn write(
    strikes: &[Strike],
    pelvis: &PartState,
    next: u32,
    step_seconds: f64,
    out: &mut [f32],
) {
    out.fill(0.0);
    let told = strikes.iter().find(|strike| {
        let planned = &strike.planned;
        (planned.told_from()..=planned.due + 1).contains(&next)
    });
    if let Some(strike) = told {
        let away = vec3(strike.target) - vec3(pelvis.position);
        out[0] = 1.0;
        out[1] = narrow(f64::from(strike.planned.due + 1 - next) * step_seconds);
        out[2..].copy_from_slice(&array3(quat(pelvis.rotation).inverse() * away));
    }
}
