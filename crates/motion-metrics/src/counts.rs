//! The counts of a point: episodes, broken episodes, falls and the measured time (spec §5.3).

use crate::error::MetricsError;
use crate::measured::Measured;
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
            Value::new("episodes", count(self.episodes), "count"),
            Value::new("broken_episodes", count(self.broken), "count"),
            Value::new("falls", count(self.falls), "count"),
            Value::new("measured_time", self.seconds, "s"),
        ];
        if self.seconds > 0.0 {
            let per_minute = count(self.falls) / (self.seconds / 60.0);
            values.push(Value::new("falls_per_minute", per_minute, "1/min"));
        }
        values
    }
}

/// A count as a number; a count beyond 2^32 is not reached by any sweep.
fn count(n: u64) -> f64 {
    u32::try_from(n).map_or(f64::from(u32::MAX), f64::from)
}
