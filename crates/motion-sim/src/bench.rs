//! Numbers about many measured values.

/// The percentile by nearest rank: the smallest value with at least `share` of all values at or
/// below it. `share` goes from 0 to 1. Sorts the values.
///
/// NaN sorts last, whatever its sign, so it is not lost. `None` for no values.
pub fn percentile(values: &mut [f64], share: f64) -> Option<f64> {
    values.sort_unstable_by(|a, b| a.is_nan().cmp(&b.is_nan()).then(a.total_cmp(b)));
    let count = values.len();
    // Not `share * count` rounded up: 0.07 * 100.0 is a little more than 7.
    let reached = |rank: usize| fraction(rank, count) >= share;
    let found = values.iter().zip(1..).find(|&(_, rank)| reached(rank));
    found.map(|(&value, _)| value).or(values.last().copied())
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a count below 2^53 is exact, and no slice of f64 in memory is longer"
)]
fn fraction(part: usize, whole: usize) -> f64 {
    part as f64 / whole as f64
}
