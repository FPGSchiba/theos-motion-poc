//! The strike detector (spec §5.7): it finds exactly the strikes that `docs/contracts/strikes.md`
//! defines, in the measured steps of an episode.

mod limb;
mod search;

use motion_formats::body::{Body, Part, Role};
use motion_formats::strike::{self, Attempt, Detection, Strike, Strikes};
use motion_formats::{FormatName, FormatVersion};

use crate::episode::Episode;
use crate::error::MetricsError;
use crate::helper::{body_weight, helper_shares};
use crate::measured::Measured;
use crate::number::as_f32;
use limb::Limb;

/// The settings of the detection for 60 steps per second: 3 m/s is between the swing of a walking
/// arm and a punch, 15 steps are 250 ms and 6 steps are 100 ms.
pub const DETECTION: Detection = Detection {
    min_speed: 3.0,
    min_gap: 15,
    window: 6,
};

/// Checks that every striker of `body` has a limb.
///
/// # Errors
/// [`MetricsError::StrikerWithoutLimb`] for the first `Striker` that is also `Chest` or `Pelvis`.
pub fn check_strikers(body: &Body) -> Result<(), MetricsError> {
    match body.parts.iter().find(|p| is_striker(p) && is_trunk(p)) {
        Some(part) => Err(MetricsError::StrikerWithoutLimb {
            part: part.name.clone(),
        }),
        None => Ok(()),
    }
}

/// The strike report of `episode`, which `file_name` names in the report.
///
/// Without `attempts` the strikes are searched and come by step, then in the order of the body's
/// parts. With `attempts` each has at most one strike, in the order of the attempts.
///
/// # Errors
/// - [`MetricsError::Broken`] when the episode holds a number that cannot be measured;
/// - [`MetricsError::StrikerWithoutLimb`] as [`check_strikers`];
/// - [`MetricsError::AttemptPart`] or [`MetricsError::AttemptSteps`] for an attempt that does not
///   fit the body or ends before it starts;
/// - [`MetricsError::NoWeight`] in a world without gravity;
/// - [`MetricsError::Format`] when the report is not valid, as with a `window` of 0.
pub fn report(
    episode: &Episode,
    file_name: &str,
    detection: &Detection,
    attempts: Option<&[Attempt]>,
) -> Result<Strikes, MetricsError> {
    let strikes = Strikes {
        format: FormatName::default(),
        version: FormatVersion::default(),
        episode: file_name.to_owned(),
        detection: *detection,
        attempts: attempts.map(<[Attempt]>::to_vec),
        strikes: find(&Measured::of(episode)?, detection, attempts)?,
    };
    strike::validate(&strikes)?;
    Ok(strikes)
}

/// Checks that every attempt is of a striker of `body` and does not end before it starts.
pub(crate) fn check_attempts(body: &Body, attempts: &[Attempt]) -> Result<(), MetricsError> {
    for (index, attempt) in attempts.iter().enumerate() {
        let known = body
            .parts
            .iter()
            .any(|part| part.name == attempt.part && is_striker(part));
        if !known {
            return Err(MetricsError::AttemptPart {
                attempt: index,
                part: attempt.part.clone(),
            });
        }
        if attempt.last_step < attempt.first_step {
            return Err(MetricsError::AttemptSteps { attempt: index });
        }
    }
    Ok(())
}

/// The strikes in the measured steps: those of `attempts`, or those a search finds.
pub(crate) fn find(
    measured: &Measured<'_>,
    detection: &Detection,
    attempts: Option<&[Attempt]>,
) -> Result<Vec<Strike>, MetricsError> {
    let body = &measured.header().body;
    check_strikers(body)?;
    check_attempts(body, attempts.unwrap_or_default())?;
    let weight = body_weight(measured.header())?;
    let tracks: Vec<Track<'_>> = body
        .parts
        .iter()
        .enumerate()
        .filter(|(_, part)| is_striker(part))
        .filter_map(|(tip, _)| Track::of(measured, detection, weight, tip))
        .collect();
    let strikes = match attempts {
        Some(attempts) => attempted(&tracks, attempts),
        None => searched(&tracks, detection),
    };
    check_finite(&strikes)?;
    Ok(strikes)
}

/// Checks that the numbers of every strike fit single precision.
fn check_finite(strikes: &[Strike]) -> Result<(), MetricsError> {
    let finite = |strike: &Strike| {
        [
            &strike.velocity,
            &strike.relative_velocity,
            &strike.momentum_change,
            &strike.direction,
        ]
        .iter()
        .all(|v| v.iter().all(|x| x.is_finite()))
            && strike.helper_share.is_finite()
    };
    match strikes.iter().find(|strike| !finite(strike)) {
        Some(strike) => Err(MetricsError::StrikeNotFinite {
            part: strike.part.clone(),
            step: strike.step,
        }),
        None => Ok(()),
    }
}

/// The strikes a search finds, by step and then in the order of `tracks`.
fn searched(tracks: &[Track<'_>], detection: &Detection) -> Vec<Strike> {
    let mut strikes: Vec<Strike> = tracks
        .iter()
        .flat_map(|track| {
            search::peaks(&track.speeds, detection)
                .into_iter()
                .filter_map(|n| track.strike(n, None))
        })
        .collect();
    // The sort is stable, so strikes of one step stay in the order of the parts.
    strikes.sort_by_key(|strike| strike.step);
    strikes
}

/// The strikes of `attempts`, in their order; an attempt that missed has none.
fn attempted(tracks: &[Track<'_>], attempts: &[Attempt]) -> Vec<Strike> {
    attempts
        .iter()
        .zip(0_u32..)
        .filter_map(|(attempt, index)| {
            let track = tracks.iter().find(|t| t.part.name == attempt.part)?;
            let step = search::fastest(&track.speeds, attempt.first_step, attempt.last_step)?;
            track.strike(step, Some(index))
        })
        .collect()
}

/// One striker through the measured steps.
struct Track<'a> {
    measured: &'a Measured<'a>,
    part: &'a Part,
    limb: Limb,
    /// The weight of the body, in N.
    weight: f64,
    window: usize,
    /// The speed of the tip in each step that counts, and none in the others.
    speeds: Vec<Option<f64>>,
}

impl<'a> Track<'a> {
    /// The track of the striker at `tip`; none when it has no limb.
    fn of(
        measured: &'a Measured<'a>,
        detection: &Detection,
        weight: f64,
        tip: usize,
    ) -> Option<Self> {
        let body = &measured.header().body;
        let limb = Limb::of(body, tip)?;
        let window = search::place(detection.window);
        let speeds = measured
            .steps()
            .iter()
            .enumerate()
            .map(|(n, step)| {
                (n >= window)
                    .then(|| limb.extension(step))
                    .flatten()
                    .map(|extension| extension.speed)
            })
            .collect();
        Some(Self {
            measured,
            part: &body.parts[tip],
            limb,
            weight,
            window,
            speeds,
        })
    }

    /// The strike in step `n`, which counts.
    fn strike(&self, n: usize, attempt: Option<u32>) -> Option<Strike> {
        let steps = self.measured.steps();
        let (step, before) = (steps.get(n)?, steps.get(n.checked_sub(self.window)?)?);
        let extension = self.limb.extension(step)?;
        Some(Strike {
            attempt,
            part: self.part.name.clone(),
            step: step.step,
            velocity: self.limb.tip_velocity(step),
            relative_velocity: extension.relative_velocity,
            momentum_change: self.limb.momentum_change(before, step),
            direction: extension.direction,
            helper_share: as_f32(helper_shares(step, self.weight).0),
        })
    }
}

/// Whether `part` is a striker: it has the role `Striker`.
#[must_use]
pub fn is_striker(part: &Part) -> bool {
    has_role(part, Role::Striker)
}

/// Whether `part` ends a limb: the chest or the pelvis.
fn is_trunk(part: &Part) -> bool {
    has_role(part, Role::Chest) || has_role(part, Role::Pelvis)
}

fn has_role(part: &Part, role: Role) -> bool {
    part.roles.as_ref().is_some_and(|r| r.contains(&role))
}
