//! The counts of a point: episodes, broken episodes, falls and the measured time (spec §5.3).

use crate::error::MetricsError;
use crate::measured::Measured;
use crate::number::as_f64;
use crate::totals::{Input, Metric, Value};

/// How many episodes there were, how many were broken, how many fell, and for how long steps
/// were measured.
#[derive(Debug, Clone, Default)]
pub(crate) struct Counts {
    episodes: u64,
    broken: u64,
    falls: u64,
    seconds: f64,
}

impl Metric for Counts {
    fn of(_input: &Input<'_>, measured: &Measured<'_>) -> Result<Self, MetricsError> {
        Ok(Self {
            episodes: 1,
            broken: 0,
            falls: u64::from(measured.fall().is_some()),
            seconds: measured.seconds(),
        })
    }

    fn broken(_input: &Input<'_>) -> Result<Self, MetricsError> {
        Ok(Self {
            episodes: 1,
            broken: 1,
            ..Self::default()
        })
    }

    fn add(self, other: Self) -> Self {
        Self {
            episodes: self.episodes + other.episodes,
            broken: self.broken + other.broken,
            falls: self.falls + other.falls,
            seconds: self.seconds + other.seconds,
        }
    }

    fn values(&self) -> Vec<Value> {
        let mut values = vec![
            Value::new("episodes", as_f64(self.episodes), "count"),
            Value::new("broken_episodes", as_f64(self.broken), "count"),
            Value::new("falls", as_f64(self.falls), "count"),
            Value::new("measured_time", self.seconds, "s"),
        ];
        if self.seconds > 0.0 {
            let per_minute = as_f64(self.falls) / (self.seconds / 60.0);
            values.push(Value::new("falls_per_minute", per_minute, "1/min"));
        }
        values
    }
}
