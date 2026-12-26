//! The terms that charge the doll: the helper, sliding, scraping, jerky actions and falling.
//!
//! Each gives its value before the weight; a cost is 0 or below.

use motion_clips::rotation::vec3;
use motion_metrics::{helper_shares, step_slide, touches_ground};

use super::State;

/// The fastest a foot may slide, per foot, before the charge stops growing, in m/s.
const MOST_SLIDE: f64 = 2.0;

/// The horizontal speed above which a clip foot is moving, in m/s.
const SCRAPE_SPEED: f64 = 1.0;

/// `-max(0, F_y) / body weight`: the upward share of the helper.
pub(super) fn helper_up(state: &State<'_>) -> f64 {
    -helper_shares(state.now, state.fixed.weight).0
}

/// `-|horizontal F| / body weight`: the sideways share of the helper.
pub(super) fn helper_side(state: &State<'_>) -> f64 {
    -helper_shares(state.now, state.fixed.weight).1
}

/// `-|torque| / full limit`; 0 when the full limit is 0, as then there is no helper.
pub(super) fn helper_torque(state: &State<'_>) -> f64 {
    let full = state.fixed.full_torque;
    if full > 0.0 {
        -vec3(state.now.helper.torque).length() / full
    } else {
        0.0
    }
}

/// Minus the sum over the feet of the slide of this step over `dt`, at most 2 m/s per foot; 0 in
/// the first step. The slide is P07's ([`step_slide`]), so training and measuring cannot differ.
pub(super) fn foot_slide(state: &State<'_>) -> f64 {
    let Some(before) = state.before else {
        return 0.0;
    };
    let fixed = state.fixed;
    -fixed
        .feet
        .iter()
        .map(|&foot| (step_slide(before, state.now, foot) / fixed.dt).min(MOST_SLIDE))
        .sum::<f64>()
}

/// `-1` for each foot that touches the ground while the clip's foot moves faster than 1 m/s
/// horizontally.
pub(super) fn foot_scrape(state: &State<'_>) -> f64 {
    let scraping = state
        .fixed
        .feet
        .iter()
        .filter(|&&foot| {
            let [x, _, z] = state.clip[foot].velocity;
            f64::from(x).hypot(f64::from(z)) > SCRAPE_SPEED && touches_ground(state.now, foot)
        })
        .count();
    -f64::from(u8::try_from(scraping).unwrap_or(u8::MAX))
}

/// `-Σ (a_t - a_{t-1})²`.
pub(super) fn action_rate(state: &State<'_>) -> f64 {
    -state
        .action
        .iter()
        .zip(state.last_action)
        .map(|(a, b)| (f64::from(*a) - f64::from(*b)).powi(2))
        .sum::<f64>()
}

/// `-1` in the step that terminates the episode, else 0.
pub(super) fn fall(state: &State<'_>) -> f64 {
    if state.terminated { -1.0 } else { 0.0 }
}
