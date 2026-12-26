//! A closed range `[low, high]`, read from a two-element array, checked and drawn from.

use rand::RngExt;
use rand_chacha::ChaCha8Rng;
use serde::Deserialize;

use crate::TaskError;

fn refuse(key: &str, message: String) -> TaskError {
    TaskError::Settings {
        key: key.to_owned(),
        message,
    }
}

/// A closed range `[low, high]` of real numbers, deserialised from a two-element array.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(from = "[f64; 2]")]
pub struct Range {
    /// The lower end.
    pub low: f64,
    /// The upper end.
    pub high: f64,
}

impl From<[f64; 2]> for Range {
    fn from([low, high]: [f64; 2]) -> Self {
        Self { low, high }
    }
}

impl Range {
    /// A range from its two ends (not checked; see [`Range::check`]).
    #[must_use]
    pub const fn new(low: f64, high: f64) -> Self {
        Self { low, high }
    }

    /// Refuses non-finite ends, `low > high`, or ends outside `limit` (the AC's range), naming `key`.
    ///
    /// # Errors
    /// [`TaskError::Settings`] with `key`.
    pub fn check(&self, key: &str, limit: Range) -> Result<(), TaskError> {
        if !self.low.is_finite() || !self.high.is_finite() {
            return Err(refuse(
                key,
                format!(
                    "[{}, {}] has an end that is not finite",
                    self.low, self.high
                ),
            ));
        }
        if self.low > self.high {
            return Err(refuse(
                key,
                format!("[{}, {}] has low above high", self.low, self.high),
            ));
        }
        if self.low < limit.low || self.high > limit.high {
            return Err(refuse(
                key,
                format!(
                    "[{}, {}] is outside [{}, {}]",
                    self.low, self.high, limit.low, limit.high
                ),
            ));
        }
        Ok(())
    }

    /// A uniform draw from `[low, high]`; `low` when the ends are equal. Expects a checked range.
    pub fn draw(&self, rng: &mut ChaCha8Rng) -> f64 {
        if self.low >= self.high {
            self.low
        } else {
            rng.random_range(self.low..=self.high)
        }
    }
}

/// A closed range `[low, high]` of whole numbers, deserialised from a two-element array.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "[u32; 2]")]
pub struct StepRange {
    /// The lower end.
    pub low: u32,
    /// The upper end.
    pub high: u32,
}

impl From<[u32; 2]> for StepRange {
    fn from([low, high]: [u32; 2]) -> Self {
        Self { low, high }
    }
}

impl StepRange {
    /// A range from its two ends (not checked; see [`StepRange::check`]).
    #[must_use]
    pub const fn new(low: u32, high: u32) -> Self {
        Self { low, high }
    }

    /// Refuses `low > high` or ends outside `limit`, naming `key`.
    ///
    /// # Errors
    /// [`TaskError::Settings`] with `key`.
    pub fn check(&self, key: &str, limit: StepRange) -> Result<(), TaskError> {
        if self.low > self.high {
            return Err(refuse(
                key,
                format!("[{}, {}] has low above high", self.low, self.high),
            ));
        }
        if self.low < limit.low || self.high > limit.high {
            return Err(refuse(
                key,
                format!(
                    "[{}, {}] is outside [{}, {}]",
                    self.low, self.high, limit.low, limit.high
                ),
            ));
        }
        Ok(())
    }

    /// A uniform draw from `low..=high`. Expects a checked range.
    pub fn draw(&self, rng: &mut ChaCha8Rng) -> u32 {
        if self.low >= self.high {
            self.low
        } else {
            rng.random_range(self.low..=self.high)
        }
    }
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;

    use super::*;

    // AC: MP-09.1
    #[test]
    fn draws_stay_inside_and_reach_both_ends() {
        let range = Range::new(0.4, 1.2);
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let draws: Vec<f64> = (0..1000).map(|_| range.draw(&mut rng)).collect();
        let span = range.high - range.low;
        assert!(draws.iter().all(|d| (range.low..=range.high).contains(d)));
        assert!(draws.iter().any(|d| *d < range.low + 0.01 * span));
        assert!(draws.iter().any(|d| *d > range.high - 0.01 * span));
    }

    // AC: MP-09.1
    #[test]
    fn a_point_range_gives_its_value() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        assert!((Range::new(0.6, 0.6).draw(&mut rng) - 0.6).abs() < f64::EPSILON);
        assert_eq!(StepRange::new(2, 2).draw(&mut rng), 2);
    }

    // AC: MP-09.1
    #[test]
    fn step_draws_are_inclusive() {
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        let range = StepRange::new(0, 2);
        let draws: Vec<u32> = (0..200).map(|_| range.draw(&mut rng)).collect();
        assert!((0..=2).all(|v| draws.contains(&v)));
    }

    // AC: MP-09.1
    #[test]
    fn the_same_seed_gives_the_same_draws() {
        let range = Range::new(0.0, 1.0);
        let a = range.draw(&mut ChaCha8Rng::seed_from_u64(9));
        let b = range.draw(&mut ChaCha8Rng::seed_from_u64(9));
        assert_eq!(a.to_bits(), b.to_bits());
    }
}
