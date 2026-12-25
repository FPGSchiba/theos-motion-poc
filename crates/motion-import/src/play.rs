//! The kinematic check of a retargeted clip (§5.7 of the phase spec): it steps through the clip
//! at 1/60 s, a cyclic one for three cycles, places every part and reports what it saw. It has no
//! Rapier in it and no pass mark.

mod limits;
mod lowest;

use motion_clips::{ClipError, ClipSampler, Pose, part_states};
use motion_formats::body::{Body, Role};
use motion_formats::episode::PartState;

/// Steps of the check per second (G1).
const STEPS_PER_SECOND: f64 = 60.0;
/// How many cycles of a cyclic clip are played.
const CYCLES: f64 = 3.0;
/// Slack when the end of the clip falls on a step, in s; the sampler allows 1 µs.
const END_SLACK: f64 = 1e-9;
/// A joint is reported when it goes beyond a limit by more than this, in degrees: less is the
/// precision of the files.
const EXCESS_FLOOR_DEGREES: f64 = 1e-6;

/// What the check saw.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The joints that went beyond a limit in some step, in the order of the body, with the most
    /// by which they did.
    pub beyond_limits: Vec<JointExcess>,
    /// The least height of the lowest point of the lower foot in any step, in m.
    pub foot_low: f64,
    /// The greatest height of the lowest point of the lower foot in any step, in m.
    pub foot_high: f64,
    /// The peak speed of every part with the role `Striker`, in the order of the parts.
    pub strikers: Vec<StrikerSpeed>,
    /// How many steps were played, the one at time 0 included.
    pub steps: u32,
}

/// A joint that went beyond a limit.
#[derive(Debug, Clone, PartialEq)]
pub struct JointExcess {
    /// The joint.
    pub joint: String,
    /// The most by which an axis went beyond its limit, in degrees. Limits are measured as
    /// Rapier does: `2·atan2(q_i, w)`.
    pub degrees: f64,
}

/// The peak speed of a striker.
#[derive(Debug, Clone, PartialEq)]
pub struct StrikerSpeed {
    /// The part.
    pub part: String,
    /// The greatest length of the velocity of the part's centre in any step, in m/s.
    pub speed: f64,
}

/// Why a clip could not be played.
#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    /// The clip is not valid, or does not fit the body.
    #[error("the clip cannot be played: {0}")]
    Clip(#[from] ClipError),
    /// A pose or a part had a value that is not finite.
    #[error("a value is not finite at {seconds} s")]
    NotFinite {
        /// The time of the step, in s.
        seconds: f64,
    },
    /// The body has no part with the role `Foot`.
    #[error("the body has no part with the role Foot")]
    NoFoot,
}

/// Plays `clip` on `body` kinematically and reports.
///
/// # Errors
/// A [`PlayError`]: a clip that does not fit the body, no foot, or a value that is not finite.
pub fn play(clip: &motion_formats::clip::Clip, body: &Body) -> Result<Report, PlayError> {
    let sampler = ClipSampler::new(clip, body)?;
    let feet = parts_with(body, Role::Foot);
    if feet.is_empty() {
        return Err(PlayError::NoFoot);
    }
    let strikers = parts_with(body, Role::Striker);
    let limits = limits::of(body);
    let total = sampler.duration() * if sampler.is_cyclic() { CYCLES } else { 1.0 };
    let mut worst = vec![0.0_f64; limits.len()];
    let mut speeds = vec![0.0_f64; strikers.len()];
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut steps = 0_u32;
    while f64::from(steps) / STEPS_PER_SECOND <= total + END_SLACK {
        let seconds = f64::from(steps) / STEPS_PER_SECOND;
        let exact = sampler
            .sample_exact(seconds)
            .ok_or(PlayError::NotFinite { seconds })?;
        let pose = Pose::from(&exact);
        let states = part_states(body, &pose)?;
        if !finite(&pose, &states) {
            return Err(PlayError::NotFinite { seconds });
        }
        for ((worst, limit), joint) in worst.iter_mut().zip(&limits).zip(&exact.joints) {
            *worst = worst.max(limit.beyond(joint.rotation));
        }
        for (speed, &part) in speeds.iter_mut().zip(&strikers) {
            *speed = speed.max(length(states[part].velocity));
        }
        let lowest = feet
            .iter()
            .map(|&part| lowest::of(&body.parts[part].shape, &states[part]))
            .fold(f64::INFINITY, f64::min);
        low = low.min(lowest);
        high = high.max(lowest);
        steps += 1;
    }
    Ok(Report {
        beyond_limits: limits
            .iter()
            .zip(&worst)
            .map(|(limit, radians)| (limit.name(), radians.to_degrees()))
            .filter(|&(_, degrees)| degrees > EXCESS_FLOOR_DEGREES)
            .map(|(joint, degrees)| JointExcess {
                joint: joint.to_string(),
                degrees,
            })
            .collect(),
        foot_low: low,
        foot_high: high,
        strikers: strikers
            .iter()
            .zip(speeds)
            .map(|(&part, speed)| StrikerSpeed {
                part: body.parts[part].name.clone(),
                speed,
            })
            .collect(),
        steps,
    })
}

/// The indices of the parts with a role, in the order of the parts.
fn parts_with(body: &Body, role: Role) -> Vec<usize> {
    body.parts
        .iter()
        .enumerate()
        .filter(|(_, part)| {
            part.roles
                .as_ref()
                .is_some_and(|roles| roles.contains(&role))
        })
        .map(|(index, _)| index)
        .collect()
}

fn length(v: [f32; 3]) -> f64 {
    v.iter()
        .map(|c| f64::from(*c) * f64::from(*c))
        .sum::<f64>()
        .sqrt()
}

/// Whether every number of the pose and of the parts is finite.
fn finite(pose: &Pose, states: &[PartState]) -> bool {
    let joints = pose.joints.iter().all(|joint| {
        joint
            .rotation
            .iter()
            .chain(&joint.angular_velocity)
            .all(|v| v.is_finite())
    });
    let parts = states.iter().all(|s| {
        [
            &s.position[..],
            &s.rotation,
            &s.velocity,
            &s.angular_velocity,
        ]
        .iter()
        .all(|group| group.iter().all(|v| v.is_finite()))
    });
    joints && parts
}
