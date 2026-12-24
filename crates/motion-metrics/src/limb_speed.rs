//! The peak and spread of limb speed over the strikes of a point (spec §5.7).

use std::collections::BTreeMap;

use motion_formats::strike::Strike;

use crate::error::MetricsError;
use crate::geometry::vec3;
use crate::measured::Measured;
use crate::number::as_f64;
use crate::strikes::{self, DETECTION, is_striker};
use crate::totals::{Input, Metric, StrikeMode, Value};

/// What one striker did over the episodes: its strikes and attempts.
#[derive(Debug, Clone, Default)]
struct PartStrikes {
    /// The speed of each strike relative to the pelvis, in m/s.
    speeds: Vec<f64>,
    /// The length of the momentum change of each strike, in kg·m/s.
    momenta: Vec<f64>,
    attempts: u64,
}

/// The strikes of every striker, by the part's name, and whether attempts were given.
#[derive(Debug, Clone, Default)]
pub(crate) struct LimbSpeed {
    parts: BTreeMap<String, PartStrikes>,
    attempted: bool,
}

impl LimbSpeed {
    /// An entry with 0 strikes for every striker of the episode's body, and the attempts counted.
    fn empty(input: &Input<'_>) -> Self {
        let mut parts: BTreeMap<String, PartStrikes> = input
            .episode
            .header()
            .body
            .parts
            .iter()
            .filter(|part| is_striker(part))
            .map(|part| (part.name.clone(), PartStrikes::default()))
            .collect();
        let given = match input.strikes {
            StrikeMode::Attempts(attempts) => Some(attempts),
            _ => None,
        };
        for attempt in given.unwrap_or_default() {
            if let Some(part) = parts.get_mut(&attempt.part) {
                part.attempts += 1;
            }
        }
        Self {
            parts,
            attempted: given.is_some(),
        }
    }

    fn with_strikes(self, found: &[Strike]) -> Self {
        let mut parts = self.parts;
        for strike in found {
            if let Some(part) = parts.get_mut(&strike.part) {
                part.speeds.push(vec3(&strike.relative_velocity).length());
                part.momenta.push(vec3(&strike.momentum_change).length());
            }
        }
        Self { parts, ..self }
    }
}

impl Metric for LimbSpeed {
    fn of(input: &Input<'_>, measured: &Measured<'_>) -> Result<Self, MetricsError> {
        let attempts = match input.strikes {
            StrikeMode::Skip => return Ok(Self::default()),
            StrikeMode::Search => None,
            StrikeMode::Attempts(attempts) => Some(attempts),
        };
        let found = strikes::find(measured, &DETECTION, attempts)?;
        Ok(Self::empty(input).with_strikes(&found))
    }

    fn broken(input: &Input<'_>) -> Result<Self, MetricsError> {
        let body = &input.episode.header().body;
        if matches!(input.strikes, StrikeMode::Skip) {
            return Ok(Self::default());
        }
        strikes::check_strikers(body)?;
        if let StrikeMode::Attempts(attempts) = input.strikes {
            strikes::check_attempts(body, attempts)?;
        }
        Ok(Self::empty(input))
    }

    fn add(self, other: Self) -> Self {
        let mut parts = self.parts;
        for (name, theirs) in other.parts {
            let mine = parts.entry(name).or_default();
            mine.speeds.extend(theirs.speeds);
            mine.momenta.extend(theirs.momenta);
            mine.attempts += theirs.attempts;
        }
        Self {
            parts,
            attempted: self.attempted || other.attempted,
        }
    }

    fn values(&self) -> Vec<Value> {
        self.parts
            .iter()
            .flat_map(|(name, part)| part.values(name, self.attempted))
            .collect()
    }
}

impl PartStrikes {
    fn values(&self, name: &str, attempted: bool) -> Vec<Value> {
        let strikes = u64::try_from(self.speeds.len()).unwrap_or(u64::MAX);
        let count = as_f64(self.speeds.len());
        let mut values = vec![Value::new("strikes", count, "count")];
        if attempted {
            let missed = self.attempts.saturating_sub(strikes);
            values.push(Value::new("attempts", as_f64(self.attempts), "count"));
            values.push(Value::new("missed_attempts", as_f64(missed), "count"));
        }
        let optional = [
            ("peak_limb_speed", mean(&self.speeds), "m/s"),
            ("peak_limb_speed_spread", spread(&self.speeds), "%"),
            ("momentum_change_spread", spread(&self.momenta), "%"),
        ];
        values.extend(
            optional
                .into_iter()
                .filter_map(|(label, number, unit)| Some(Value::new(label, number?, unit))),
        );
        values
            .into_iter()
            .map(|value| Value {
                part: Some(name.to_owned()),
                ..value
            })
            .collect()
    }
}

/// The mean of `numbers`; none for no numbers.
fn mean(numbers: &[f64]) -> Option<f64> {
    (!numbers.is_empty()).then(|| numbers.iter().sum::<f64>() / as_f64(numbers.len()))
}

/// The sample standard deviation over the mean, in %; none for fewer than 2 numbers or a mean
/// that is not above 0.
fn spread(numbers: &[f64]) -> Option<f64> {
    let average = mean(numbers).filter(|m| *m > 0.0)?;
    let n = numbers.len().checked_sub(1).filter(|n| *n > 0)?;
    let squares: f64 = numbers.iter().map(|x| (x - average).powi(2)).sum();
    Some(100.0 * (squares / as_f64(n)).sqrt() / average)
}
