//! The totals of a point: what every metric adds up over the episodes of one point, and the
//! values they become (spec §4.1, §6).
//!
//! A metric is one module with a type that implements [`Metric`], and one line in the
//! [`metrics!`] list below.

use std::collections::BTreeMap;

use motion_formats::conditions::{ConditionValue, Conditions};
use motion_formats::results::Measure;
use motion_formats::strike::Attempt;

use crate::counts::Counts;
use crate::episode::Episode;
use crate::error::MetricsError;
use crate::helper::Helper;
use crate::joint_error::{JointError, Reference};
use crate::limb_speed::LimbSpeed;
use crate::measured::Measured;
use crate::sliding::Sliding;

/// What is asked of the strikes of an episode.
#[derive(Debug, Clone, Copy)]
pub enum StrikeMode<'a> {
    /// Leave strikes out. This is for a body whose striker has no limb (a `Striker` that is also
    /// `Chest` or `Pelvis`), which strikes refuses, so that the other metrics still work.
    Skip,
    /// Search the strikes in the episode.
    Search,
    /// Judge these attempts.
    Attempts(&'a [Attempt]),
}

/// What the metrics read of one episode.
#[derive(Debug, Clone, Copy)]
pub struct Input<'a> {
    /// The episode.
    pub episode: &'a Episode,
    /// What is asked of its strikes.
    pub strikes: StrikeMode<'a>,
    /// The poses of the clip to compare with, if any.
    pub reference: Option<&'a Reference>,
}

/// One number with its name and unit, and the part it belongs to when it belongs to one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Value {
    pub name: &'static str,
    pub number: f64,
    pub unit: &'static str,
    pub part: Option<String>,
}

impl Value {
    /// A value that belongs to no part.
    pub fn new(name: &'static str, number: f64, unit: &'static str) -> Self {
        Self {
            name,
            number,
            unit,
            part: None,
        }
    }

    /// A value that belongs to the part called `part`.
    pub fn of_part(name: &'static str, number: f64, unit: &'static str, part: &str) -> Self {
        Self {
            name,
            number,
            unit,
            part: Some(part.to_owned()),
        }
    }
}

/// What one metric adds up.
pub(crate) trait Metric: Default {
    /// The totals of one episode that is not broken, cut at its fall.
    fn of(input: &Input<'_>, measured: &Measured<'_>) -> Result<Self, MetricsError>;

    /// The totals of a broken episode: nothing, unless the metric counts it.
    fn broken(_input: &Input<'_>) -> Result<Self, MetricsError> {
        Ok(Self::default())
    }

    /// The totals of two sets of episodes together.
    fn add(self, other: Self) -> Self;

    /// The values the totals give.
    fn values(&self) -> Vec<Value>;
}

/// Writes [`Totals`] with one field per metric, and the loops over the fields.
macro_rules! metrics {
    ($($field:ident: $metric:ty,)*) => {
        /// The sums of every metric over some episodes of one point.
        #[derive(Debug, Clone, Default)]
        pub struct Totals {
            $($field: $metric,)*
        }

        impl std::ops::Add for Totals {
            type Output = Self;

            /// The totals of both sets of episodes together.
            fn add(self, other: Self) -> Self {
                Self {
                    $($field: Metric::add(self.$field, other.$field),)*
                }
            }
        }

        impl Totals {
            /// The totals of one episode. A broken episode gives what each metric makes of it
            /// with `broken`, and is no error.
            ///
            /// # Errors
            /// The error of a metric, such as strikes asked of a body that has no striker.
            pub fn of(input: &Input<'_>) -> Result<Self, MetricsError> {
                match Measured::of(input.episode) {
                    Ok(measured) => Ok(Self {
                        $($field: <$metric as Metric>::of(input, &measured)?,)*
                    }),
                    Err(MetricsError::Broken { .. }) => Ok(Self {
                        $($field: <$metric as Metric>::broken(input)?,)*
                    }),
                    Err(error) => Err(error),
                }
            }

            fn values(&self) -> Vec<Value> {
                let mut values = Vec::new();
                $(values.extend(Metric::values(&self.$field));)*
                values
            }
        }
    };
}

metrics! {
    counts: Counts,
    helper: Helper,
    sliding: Sliding,
    joint_error: JointError,
    limb_speed: LimbSpeed,
}

impl Totals {
    /// The values of these totals, each with `conditions` and, where it has one, its `part`.
    ///
    /// # Errors
    /// [`MetricsError::ReservedCondition`] when `conditions` already has `part`.
    pub fn measures(&self, conditions: &Conditions) -> Result<Vec<Measure>, MetricsError> {
        if conditions.get(PART).is_some() {
            return Err(MetricsError::ReservedCondition {
                name: PART.to_owned(),
            });
        }
        let given: BTreeMap<String, ConditionValue> = conditions
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        Ok(self
            .values()
            .into_iter()
            .map(|value| measure(value, &given))
            .collect())
    }
}

/// The condition that names the part of a value.
pub(crate) const PART: &str = "part";

fn measure(value: Value, given: &BTreeMap<String, ConditionValue>) -> Measure {
    let mut map = given.clone();
    if let Some(part) = value.part {
        map.insert(PART.to_owned(), ConditionValue::Text(part));
    }
    Measure {
        name: value.name.to_owned(),
        value: value.number,
        unit: value.unit.to_owned(),
        conditions: (!map.is_empty()).then(|| Conditions::new(map)),
    }
}
