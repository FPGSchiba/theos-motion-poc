//! Numbers of one kind as another.

/// A count as a number; a count beyond 2^32 is not reached by any sweep.
pub(crate) fn as_f64<T: TryInto<u32>>(n: T) -> f64 {
    n.try_into().map_or(f64::from(u32::MAX), f64::from)
}

/// A number as the files hold it, in single precision.
#[expect(
    clippy::cast_possible_truncation,
    reason = "rounding to the precision of the files is what this is for"
)]
pub(crate) fn as_f32(x: f64) -> f32 {
    x as f32
}
