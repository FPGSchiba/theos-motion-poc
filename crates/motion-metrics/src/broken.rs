//! Broken episodes (spec §5.1): an episode with a number the metrics read that is NaN or
//! infinite, or with a rotation that is no rotation.

use std::fmt;

use motion_formats::episode::{PartState, Step};

use crate::episode::Episode;
use crate::geometry::is_rotation;

/// Where the first number that cannot be measured is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrokenAt {
    /// In the `start` of the header.
    Start,
    /// In the step with this number.
    Step(u32),
}

impl fmt::Display for BrokenAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start => f.write_str("the start"),
            Self::Step(n) => write!(f, "step {n}"),
        }
    }
}

/// The first place in `episode` with a number that cannot be measured: the `start` first, then
/// the steps in order, by the rule of [`is_broken`].
#[must_use]
pub fn first_broken(episode: &Episode) -> Option<BrokenAt> {
    if episode.header().start.iter().any(part_is_broken) {
        return Some(BrokenAt::Start);
    }
    episode
        .steps()
        .iter()
        .find(|step| is_broken(step))
        .map(|step| BrokenAt::Step(step.step))
}

/// Whether `step` holds a number that cannot be measured. Read are `parts`, the `helper` and
/// `contacts`; `targets` and `rewards` are not. A rotation is broken when its length differs from 1
/// by more than 1e-2.
#[must_use]
pub fn is_broken(step: &Step) -> bool {
    step.parts.iter().any(part_is_broken)
        || !all_finite(&step.helper.force)
        || !all_finite(&step.helper.torque)
        || step.contacts.iter().any(|contact| {
            !all_finite(&contact.point)
                || !all_finite(&contact.normal)
                || !contact.impulse.is_finite()
        })
}

fn part_is_broken(state: &PartState) -> bool {
    !all_finite(&state.position)
        || !all_finite(&state.velocity)
        || !all_finite(&state.angular_velocity)
        || !is_rotation(&state.rotation)
}

fn all_finite(values: &[f32]) -> bool {
    values.iter().all(|v| v.is_finite())
}
