//! The errors of the metrics.

use motion_formats::FormatError;

use crate::broken::BrokenAt;

/// What can go wrong when metrics are computed.
#[derive(Debug, thiserror::Error)]
pub enum MetricsError {
    /// An episode record is not valid or could not be read.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// The episode holds a number that cannot be measured.
    #[error("the episode is broken at {at}")]
    Broken {
        /// Where the first such number is.
        at: BrokenAt,
    },
}
