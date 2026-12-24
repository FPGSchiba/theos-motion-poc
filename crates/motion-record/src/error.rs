//! The error of a recorder.

use std::path::PathBuf;

use motion_formats::FormatError;

/// Why a recorder failed.
#[derive(Debug, thiserror::Error)]
pub enum RecordError {
    /// The file cannot be created, written or finished, or a header or step breaks a rule of the
    /// format.
    #[error("the episode file {} failed: {source}", path.display())]
    File {
        /// The file of the episode.
        path: PathBuf,
        /// What went wrong.
        source: FormatError,
    },
    /// A recorder outside this crate failed; its own error is inside.
    #[error("the viewer failed: {0}")]
    Viewer(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// An earlier call failed, so the recorder takes nothing more.
    #[error("the recorder failed earlier and takes nothing more")]
    Dead,
}
