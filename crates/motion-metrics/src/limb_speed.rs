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
    /// How many attempts the caller gave for it, those of broken episodes included.
    attempts: u64,
    /// How many of these found no strike.
    missed: u64,
}

/// The strikes of every striker, by the part's name, and whether attempts were given.
#[derive(Debug, Clone, Default)]
pub(crate) struct LimbSpeed {
    parts: BTreeMap<String, PartStrikes>,
    attempted: bool,
}

impl LimbSpeed {
    /// What the strikers of one episode did: an entry for each, also without a strike. The misses
    /// are counted here, episode by episode, since a searched episode of the same point has
    /// strikes that belong to no attempt.
    fn of_strikes(input: &Input<'_>, found: &[Strike]) -> Self {
        let body = &input.episode.header().body;
        let mut parts: BTreeMap<String, PartStrikes> = body
            .parts
            .iter()
            .filter(|part| is_striker(part))
            .map(|part| (part.name.clone(), PartStrikes::default()))
            .collect();
        for strike in found {
            if let Some(part) = parts.get_mut(&strike.part) {
                part.speeds.push(vec3(&strike.relative_velocity).length());
                part.momenta.push(vec3(&strike.momentum_change).length());
            }
        }
        let given = match input.strikes {
            StrikeMode::Attempts(attempts) => Some(attempts),
            StrikeMode::Skip | StrikeMode::Search => None,
        };
        for (attempt, index) in given.unwrap_or_default().iter().zip(0_u32..) {
            if let Some(part) = parts.get_mut(&attempt.part) {
                let hit = found.iter().any(|strike| strike.attempt == Some(index));
                part.attempts += 1;
                part.missed += u64::from(!hit);
            }
        }
        Self {
            parts,
            attempted: given.is_some(),
        }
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
        Ok(Self::of_strikes(input, &found))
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
        Ok(Self::of_strikes(input, &[]))
    }

    fn add(self, other: Self) -> Self {
        let mut parts = self.parts;
        for (name, theirs) in other.parts {
            let mine = parts.entry(name).or_default();
            mine.speeds.extend(theirs.speeds);
            mine.momenta.extend(theirs.momenta);
            mine.attempts += theirs.attempts;
            mine.missed += theirs.missed;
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
    fn values(&self, part: &str, attempted: bool) -> Vec<Value> {
        let value = |name, number, unit| Value::of_part(name, number, unit, part);
        let mut values = vec![value("strikes", as_f64(self.speeds.len()), "count")];
        if attempted {
            values.push(value("attempts", as_f64(self.attempts), "count"));
            values.push(value("missed_attempts", as_f64(self.missed), "count"));
        }
        let optional = [
            ("peak_limb_speed", mean(&self.speeds), "m/s"),
            ("peak_limb_speed_spread", spread(&self.speeds), "%"),
            ("momentum_change_spread", spread(&self.momenta), "%"),
        ];
        values.extend(
            optional
                .into_iter()
                .filter_map(|(name, number, unit)| Some(value(name, number?, unit))),
        );
        values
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
