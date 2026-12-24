//! The helper share: the mean upward force of the helper over the weight of the body (spec §5.4).

use motion_formats::episode::{Header, Step};

use crate::error::MetricsError;
use crate::geometry::vec3;
use crate::measured::Measured;
use crate::number::as_f64;
use crate::totals::{Input, Metric, Value};

/// The sum of the shares of the measured steps, and how many steps they are.
#[derive(Debug, Clone, Default)]
pub(crate) struct Helper {
    shares: f64,
    steps: u64,
}

/// The weight of the body in newtons: the sum of the masses times the length of the gravity.
///
/// # Errors
/// [`MetricsError::NoWeight`] when it is 0.
pub(crate) fn body_weight(header: &Header) -> Result<f64, MetricsError> {
    let mass: f64 = header
        .body
        .parts
        .iter()
        .map(|part| f64::from(part.mass))
        .sum();
    let weight = mass * vec3(&header.physics.gravity).length();
    if weight > 0.0 {
        Ok(weight)
    } else {
        Err(MetricsError::NoWeight)
    }
}

/// The share of `weight` that the helper lifts in `step`: its upward force, and 0 for a force
/// that pushes down.
pub(crate) fn share(step: &Step, weight: f64) -> f64 {
    f64::from(step.helper.force[1]).max(0.0) / weight
}

impl Metric for Helper {
    fn of(_input: &Input<'_>, measured: &Measured<'_>) -> Result<Self, MetricsError> {
        let weight = body_weight(measured.header())?;
        let steps = measured.steps();
        Ok(Self {
            shares: steps.iter().map(|step| share(step, weight)).sum(),
            steps: u64::try_from(steps.len()).unwrap_or(u64::MAX),
        })
    }

    fn add(self, other: Self) -> Self {
        Self {
            shares: self.shares + other.shares,
            steps: self.steps + other.steps,
        }
    }

    fn values(&self) -> Vec<Value> {
        if self.steps == 0 {
            return Vec::new();
        }
        let mean = self.shares / as_f64(self.steps);
        vec![Value::new("helper_share", 100.0 * mean, "%")]
    }
}
