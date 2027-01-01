//! The reward for a strike (P12 spec, §5.5), after the terms every tracking task has: how near the fist
//! is to the target and how near its speed is to that of the clip, in the due step and the ones beside it
//! only.

use motion_clips::rotation::vec3;
use motion_formats::episode::Step;

use super::schedule::{Strike, relative_speed};
use crate::numbers::narrow;

/// The terms, both tracking terms, in their order after the shared ones.
pub const TERMS: [&str; 2] = ["strike_position", "strike_speed"];

/// The weights and widths of the two terms, and the parts they look at.
#[derive(Clone, Debug)]
pub struct StrikeReward {
    /// `(weight, sigma)` of each term, in the order of [`TERMS`].
    terms: [(f64, f64); 2],
    /// The place of the part that strikes, in body order.
    part: usize,
    /// The place of the pelvis, in body order.
    pelvis: usize,
}

impl StrikeReward {
    /// The reward with the `(weight, sigma)` of each of [`TERMS`] for the parts at the places `part`,
    /// which strikes, and `pelvis`.
    #[must_use]
    pub const fn new(terms: [(f64, f64); 2], part: usize, pelvis: usize) -> Self {
        Self {
            terms,
            part,
            pelvis,
        }
    }

    /// Writes both terms for the step `now` that just ended into `out`; 0 when none of `strikes` is due in
    /// it, the step before or the step after.
    pub fn write(&self, strikes: &[Strike], now: &Step, out: &mut [f32]) {
        out.fill(0.0);
        let near = |strike: &&Strike| strike.planned.due.abs_diff(now.step) <= 1;
        let Some(strike) = strikes.iter().find(near) else {
            return;
        };
        let (fist, pelvis) = (&now.parts[self.part], &now.parts[self.pelvis]);
        let errors = [
            (vec3(fist.position) - vec3(strike.target)).length(),
            relative_speed(fist, pelvis) - strike.speed,
        ];
        for ((slot, (weight, sigma)), error) in out.iter_mut().zip(self.terms).zip(errors) {
            *slot = narrow(weight * (-(error / sigma).powi(2)).exp());
        }
    }
}
