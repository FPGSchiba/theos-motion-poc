//! Counts as numbers.

/// A count as a number; a count beyond 2^32 is not reached by any sweep.
pub(crate) fn as_f64<T: TryInto<u32>>(n: T) -> f64 {
    n.try_into().map_or(f64::from(u32::MAX), f64::from)
}
