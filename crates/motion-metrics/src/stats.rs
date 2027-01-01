//! The mean and the sample deviation that the metrics of strikes share.

use crate::number::as_f64;

/// The mean of `numbers`; none for no numbers.
pub(crate) fn mean(numbers: &[f64]) -> Option<f64> {
    (!numbers.is_empty()).then(|| numbers.iter().sum::<f64>() / as_f64(numbers.len()))
}

/// The sample standard deviation of `numbers`; none for fewer than 2 numbers.
pub(crate) fn sample_deviation(numbers: &[f64]) -> Option<f64> {
    let average = mean(numbers)?;
    let n = numbers.len().checked_sub(1).filter(|n| *n > 0)?;
    let squares: f64 = numbers.iter().map(|x| (x - average).powi(2)).sum();
    Some((squares / as_f64(n)).sqrt())
}
