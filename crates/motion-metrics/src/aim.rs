//! How a strike did against its target (P12 spec, §5.8): was the fist at the target at the end of the
//! due step, and was its peak in time.
//!
//! The steps that count are those before the fall and before a broken step. A strike that did not
//! reach its due step in them misses the target and is not on time; the peak of such a strike is
//! still given when the detector finds one. A broken episode has no peak.

use motion_formats::conditions::Conditions;
use motion_formats::episode::Step;
use motion_formats::results::Measure;
use motion_formats::strike::Attempt;

use crate::broken::BrokenAt;
use crate::episode::Episode;
use crate::error::MetricsError;
use crate::fall::FallRule;
use crate::geometry::vec3;
use crate::measured::Measured;
use crate::number::{as_f32, as_f64};
use crate::stats::{mean, sample_deviation};
use crate::strikes::{self, DETECTION};

/// How far from the target a fist may be to be on it, in m.
const REACH: f32 = 0.2;
/// How many steps a peak may be from the due step to be on time.
const ON_TIME: i64 = 1;
/// How many steps after the due step the attempt lasts.
const LATE: u32 = 15;

/// What a strike was asked to do.
#[derive(Debug, Clone, PartialEq)]
pub struct Aim {
    /// The name of the striker.
    pub part: String,
    /// The step at the end of which the fist is to be at the target.
    pub due_step: u32,
    /// How many steps before the due step the strike was announced.
    pub notice_steps: u32,
    /// The target in the world, in m.
    pub target: [f32; 3],
}

impl Aim {
    /// The attempt that looks for the peak: from the step of the notice, `due + 1 - notice`, to
    /// `due + 15`.
    #[must_use]
    pub fn attempt(&self) -> Attempt {
        Attempt {
            part: self.part.clone(),
            first_step: self
                .due_step
                .saturating_add(1)
                .saturating_sub(self.notice_steps),
            last_step: self.due_step.saturating_add(LATE),
        }
    }
}

/// How a strike did; none where the episode has no such number.
#[derive(Debug, Clone, PartialEq)]
pub struct Aimed {
    /// How many steps ahead the strike was announced.
    pub notice_steps: u32,
    /// The distance of the fist's centre from the target at the end of the due step, in m.
    pub distance: Option<f64>,
    /// The smallest such distance over the steps of the attempt, in m.
    pub closest: Option<f64>,
    /// The step of the peak minus the due step.
    pub peak_delay_steps: Option<i64>,
    /// Whether the due step is among the steps that count.
    pub reached_due: bool,
}

impl Aimed {
    /// How the strike of `aim` did in `episode`. The peak is the one of the detector, with one
    /// attempt; a broken episode has no peak.
    ///
    /// # Errors
    /// - [`MetricsError::AttemptPart`] for a part that the body lacks or that is no striker;
    /// - [`MetricsError::StrikerWithoutLimb`] as [`check_strikers`](crate::check_strikers);
    /// - [`MetricsError::Format`] when the ground or body breaks a rule of the format, and the
    ///   errors of the detector for a body without weight.
    pub fn of(episode: &Episode, aim: &Aim) -> Result<Self, MetricsError> {
        let attempt = aim.attempt();
        let body = &episode.header().body;
        strikes::check_strikers(body)?;
        strikes::check_attempts(body, std::slice::from_ref(&attempt))?;
        let part = body
            .part_index(&aim.part)
            .ok_or_else(|| MetricsError::AttemptPart {
                attempt: 0,
                part: aim.part.clone(),
            })?;
        let (steps, peak) = match Measured::of(episode) {
            Ok(measured) => {
                let found =
                    strikes::find(&measured, &DETECTION, Some(std::slice::from_ref(&attempt)))?;
                (measured.steps(), found.first().map(|strike| strike.step))
            }
            Err(MetricsError::Broken { at }) => (counted_before_break(episode, at)?, None),
            Err(error) => return Err(error),
        };
        let distance = |step: &Step| {
            let place = vec3(&step.parts[part].position);
            (place - vec3(&aim.target)).length()
        };
        let closest = steps
            .iter()
            .filter(|step| (attempt.first_step..=attempt.last_step).contains(&step.step))
            .map(distance)
            .reduce(f64::min);
        let at_due = steps.iter().find(|step| step.step == aim.due_step);
        Ok(Self {
            notice_steps: aim.notice_steps,
            distance: at_due.map(distance),
            closest,
            peak_delay_steps: peak.map(|step| i64::from(step) - i64::from(aim.due_step)),
            reached_due: at_due.is_some(),
        })
    }

    /// Whether the fist was at most 0.2 m from the target at the end of the due step, compared
    /// in single precision as positions are recorded.
    #[must_use]
    pub fn on_target(&self) -> bool {
        self.distance.is_some_and(reaches)
    }

    /// Whether the due step was reached and the peak was in the step before it, in it or in the
    /// step after it.
    #[must_use]
    pub fn on_time(&self) -> bool {
        self.reached_due
            && self
                .peak_delay_steps
                .is_some_and(|delay| delay.abs() <= ON_TIME)
    }

    /// Whether the fist came at most 0.2 m close to the target in the attempt (the rule of
    /// `DeepMimic`).
    #[must_use]
    pub fn past_target(&self) -> bool {
        self.closest.is_some_and(reaches)
    }
}

/// Whether a distance in m is within reach, in single precision.
fn reaches(distance: f64) -> bool {
    as_f32(distance) <= REACH
}

/// The steps of a broken episode that count: those before the broken step and before a fall.
fn counted_before_break(episode: &Episode, at: BrokenAt) -> Result<&[Step], MetricsError> {
    let steps = episode.steps();
    let header = episode.header();
    let before = match at {
        BrokenAt::Start => 0,
        BrokenAt::Step(broken) => steps
            .iter()
            .position(|step| step.step == broken)
            .unwrap_or(steps.len()),
    };
    let rule = FallRule::new(&header.body, &header.scene.ground)?;
    let steps = &steps[..before];
    let fallen = steps.iter().position(|step| rule.is_fallen(step));
    Ok(&steps[..fallen.unwrap_or(steps.len())])
}

/// The three counts of `aimed`: how many were due, on target and on time, each with `conditions`.
#[must_use]
pub fn aim_counts(aimed: &[Aimed], conditions: &Conditions) -> Vec<Measure> {
    let count = |name: &str, hits: usize| measure(name, as_f64(hits), "count", conditions);
    let hits = |test: fn(&Aimed) -> bool| aimed.iter().filter(|a| test(a)).count();
    vec![
        count("strikes_due", aimed.len()),
        count("strikes_on_target", hits(Aimed::on_target)),
        count("strikes_on_time", hits(Aimed::on_time)),
    ]
}

/// Every value of `aimed`: the counts of [`aim_counts`], `strikes_past_target`, the mean
/// `target_distance` in cm, and the mean `peak_delay` and its sample deviation `peak_delay_spread`
/// in ms. A mean of no numbers is left out.
#[must_use]
pub fn aim_measures(
    aimed: &[Aimed],
    steps_per_second: u32,
    conditions: &Conditions,
) -> Vec<Measure> {
    let mut measures = aim_counts(aimed, conditions);
    let past = aimed.iter().filter(|a| a.past_target()).count();
    measures.push(measure(
        "strikes_past_target",
        as_f64(past),
        "count",
        conditions,
    ));
    let distances: Vec<f64> = aimed
        .iter()
        .filter_map(|a| a.distance)
        .map(|metres| metres * 100.0)
        .collect();
    let delays: Vec<f64> = aimed
        .iter()
        .filter_map(|a| a.peak_delay_steps)
        .map(|steps| milliseconds(steps, steps_per_second))
        .collect();
    let optional = [
        ("target_distance", mean(&distances), "cm"),
        ("peak_delay", mean(&delays), "ms"),
        ("peak_delay_spread", sample_deviation(&delays), "ms"),
    ];
    measures.extend(
        optional
            .into_iter()
            .filter_map(|(name, number, unit)| Some(measure(name, number?, unit, conditions))),
    );
    measures
}

/// `steps` at `steps_per_second`, in ms.
fn milliseconds(steps: i64, steps_per_second: u32) -> f64 {
    let steps = i32::try_from(steps).unwrap_or(if steps < 0 { i32::MIN } else { i32::MAX });
    f64::from(steps) * 1000.0 / f64::from(steps_per_second)
}

fn measure(name: &str, value: f64, unit: &str, conditions: &Conditions) -> Measure {
    Measure {
        name: name.to_owned(),
        value,
        unit: unit.to_owned(),
        conditions: (!conditions.is_empty()).then(|| conditions.clone()),
    }
}
