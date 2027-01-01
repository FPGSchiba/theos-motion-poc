//! The reward for following the clip (P10 spec, §5.5): one function per term, one line in [`TERMS`].
//!
//! A tracking term is `exp(-e²/σ²)`: its function gives `e²`, the mean of the squared errors over
//! the parts it names. The other terms give their value. [`Weighted`] holds the weights and the
//! σ of the settings and writes `weight × value` of every term, in the order of [`TERMS`].
//!
//! A state may hold numbers that are not finite (a broken simulation). Nothing here panics on
//! them; the environment replaces such a reward.

mod costs;
mod tracking;

use std::collections::BTreeMap;

use motion_formats::body::{Body, Role};
use motion_formats::episode::{PartState, Step};
use motion_formats::physics::PhysicsSettings;
use motion_formats::scene::HelperSettings;
use motion_metrics::{JointPlaces, weight_of};

use super::settings::{TermSettings, number};
use crate::TaskError;
use crate::config::refuse;
use crate::parts::{first_with_role, with_role};

/// What stays the same over an episode.
#[derive(Clone, Debug)]
pub struct Fixed {
    pelvis: usize,
    hands: Vec<usize>,
    feet: [usize; 2],
    places: JointPlaces,
    weight: f64,
    full_torque: f64,
    dt: f64,
}

fn observe(message: String) -> TaskError {
    TaskError::Observe {
        part: String::new(),
        message,
    }
}

impl Fixed {
    /// What the reward needs of `body`; `full` is the helper at full strength.
    ///
    /// # Errors
    /// [`TaskError::Observe`] when the body has no pelvis, no part with the role `Striker` (a
    /// hand), not exactly two with the role `Foot`, or no weight.
    pub fn new(
        body: &Body,
        full: &HelperSettings,
        physics: &PhysicsSettings,
    ) -> Result<Self, TaskError> {
        let pelvis = first_with_role(body, Role::Pelvis, "Pelvis")?;
        let hands = with_role(body, Role::Striker);
        if hands.is_empty() {
            return Err(observe(
                "the reward needs a hand, but the body has no part with the role Striker"
                    .to_owned(),
            ));
        }
        let feet: [usize; 2] =
            with_role(body, Role::Foot)
                .try_into()
                .map_err(|found: Vec<usize>| {
                    observe(format!(
                        "the reward needs two feet, but the body has {} parts with the role Foot",
                        found.len()
                    ))
                })?;
        let places = JointPlaces::of(body).ok_or_else(|| {
            observe("the body has no pelvis to measure the joints from".to_owned())
        })?;
        let weight = weight_of(body, physics.gravity);
        if weight.is_nan() || weight <= 0.0 {
            return Err(observe(format!(
                "the body has no weight ({weight} N); the helper terms divide by it"
            )));
        }
        Ok(Self {
            pelvis,
            hands,
            feet,
            places,
            weight,
            full_torque: f64::from(full.max_upright_torque),
            dt: f64::from(physics.steps_per_second).recip(),
        })
    }
}

/// What a reward term reads: the state after a step, the clip at the same time, and the actions.
#[derive(Clone, Copy, Debug)]
pub struct State<'a> {
    /// What stays the same over the episode.
    pub fixed: &'a Fixed,
    /// The step before this one; none in the first step of an episode.
    pub before: Option<&'a Step>,
    /// The step that just ended.
    pub now: &'a Step,
    /// The state of every part of the clip at the end of this step, in body order.
    pub clip: &'a [PartState],
    /// The corrections the policy gave in this step, before the delay, in rad.
    pub action: &'a [f32],
    /// The corrections it gave in the step before; 0 in the first step of an episode.
    pub last_action: &'a [f32],
    /// Whether this step ends the episode inside the task.
    pub terminated: bool,
}

/// How a term is turned into a number.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// A tracking term: the function gives `e²`; the value is `exp(-e²/σ²)`.
    Tracking(fn(&State<'_>) -> f64),
    /// Any other term: the function gives the value.
    Plain(fn(&State<'_>) -> f64),
}

/// A reward term.
#[derive(Clone, Copy, Debug)]
pub struct Term {
    /// The name in the settings and in the rewards of an episode.
    pub name: &'static str,
    /// How its value is found.
    pub kind: Kind,
}

const fn tracking(name: &'static str, e2: fn(&State<'_>) -> f64) -> Term {
    Term {
        name,
        kind: Kind::Tracking(e2),
    }
}

const fn plain(name: &'static str, value: fn(&State<'_>) -> f64) -> Term {
    Term {
        name,
        kind: Kind::Plain(value),
    }
}

/// The terms of P10's §5.5: the tracking terms first, in the order of its two tables.
pub const TERMS: &[Term] = &[
    tracking("root_position", tracking::root_position),
    tracking("root_rotation", tracking::root_rotation),
    tracking("joint_position", tracking::joint_position),
    tracking("body_rotation", tracking::body_rotation),
    tracking("body_velocity", tracking::body_velocity),
    tracking("body_angular_velocity", tracking::body_angular_velocity),
    tracking("end_effectors", tracking::end_effectors),
    plain("helper_up", costs::helper_up),
    plain("helper_side", costs::helper_side),
    plain("helper_torque", costs::helper_torque),
    plain("foot_slide", costs::foot_slide),
    plain("foot_scrape", costs::foot_scrape),
    plain("action_rate", costs::action_rate),
    plain("fall", costs::fall),
];

/// The weight and the width of the term `name` in `settings`; the width is 1 for a term that is not
/// `tracking`.
///
/// # Errors
/// [`TaskError::Settings`] naming a term that is missing, a number that is not finite or out of range,
/// the missing `sigma` of a tracking term, or the `sigma` of another term.
pub(crate) fn checked(
    settings: &BTreeMap<String, TermSettings>,
    name: &str,
    tracking: bool,
) -> Result<(f64, f64), TaskError> {
    let key = format!("reward.{name}");
    let sigma_key = format!("{key}.sigma");
    let Some(found) = settings.get(name) else {
        return Err(refuse(&key, "the term is missing".to_owned()));
    };
    number(&format!("{key}.weight"), found.weight, false)?;
    match (tracking, found.sigma) {
        (true, None) => Err(refuse(
            &sigma_key,
            "a tracking term needs a sigma".to_owned(),
        )),
        (true, Some(sigma)) => {
            number(&sigma_key, sigma, true)?;
            Ok((found.weight, sigma))
        }
        (false, Some(_)) => Err(refuse(
            &sigma_key,
            "only a tracking term has a sigma".to_owned(),
        )),
        (false, None) => Ok((found.weight, 1.0)),
    }
}

/// The weight and the width of every term, in the order of [`TERMS`].
#[derive(Clone, Debug, PartialEq)]
pub struct Weighted {
    /// `(weight, sigma)`; the sigma is 1 and unused for a plain term.
    terms: Vec<(f64, f64)>,
}

impl Weighted {
    /// The weights and widths of `settings`, which must name exactly the terms of [`TERMS`].
    ///
    /// # Errors
    /// [`TaskError::Settings`] naming the first key that is missing, unknown, not finite or out of
    /// range, a tracking term without a `sigma`, or another term with one.
    pub fn of(settings: &BTreeMap<String, TermSettings>) -> Result<Self, TaskError> {
        let mut terms = Vec::with_capacity(TERMS.len());
        for term in TERMS {
            let tracking = matches!(term.kind, Kind::Tracking(_));
            terms.push(checked(settings, term.name, tracking)?);
        }
        if let Some(extra) = settings
            .keys()
            .find(|name| !TERMS.iter().any(|term| term.name == name.as_str()))
        {
            return Err(refuse(
                &format!("reward.{extra}"),
                "unknown reward term".to_owned(),
            ));
        }
        Ok(Self { terms })
    }

    /// Writes `weight × value` of every term into `out`, in the order of [`TERMS`].
    pub fn write(&self, state: &State<'_>, out: &mut [f32]) {
        for ((slot, term), &(weight, sigma)) in out.iter_mut().zip(TERMS).zip(&self.terms) {
            let value = match term.kind {
                Kind::Tracking(squared_error) => (-squared_error(state) / (sigma * sigma)).exp(),
                Kind::Plain(value) => value(state),
            };
            #[expect(clippy::cast_possible_truncation, reason = "rewards are f32")]
            let reward = (weight * value) as f32;
            *slot = reward;
        }
    }
}
