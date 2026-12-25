//! Why an episode cannot be shown.

use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;

use motion_formats::error::FormatError;
use motion_formats::kinematics::KinematicsError;
use motion_record::RecordError;

/// Why the viewer cannot show an episode.
///
/// A message does not repeat its cause, which is in the chain of
/// [`source`](std::error::Error::source): print the whole chain with `{:#}` of `anyhow`.
#[derive(Debug, thiserror::Error)]
pub enum ViewerError {
    /// The header breaks a rule of the format, or its ground does.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// The step has a different number of parts or targets than the header's body, or a contact
    /// names a part the body does not have.
    #[error("step {step} does not fit the body of the header")]
    StepDoesNotFit {
        /// The number of the step.
        step: u32,
    },
    /// The parts of the body cannot be placed.
    #[error(transparent)]
    Kinematics(#[from] KinematicsError),
    /// Not everything reached the viewer or the file.
    #[error("the recording was not written completely")]
    Flush(#[from] rerun::sink::SinkFlushError),
    /// The file of an episode cannot be read, or breaks a rule of the format.
    #[error("cannot read the episode {}", path.display())]
    Episode {
        /// The file of the episode.
        path: PathBuf,
        /// What went wrong.
        source: FormatError,
    },
    /// The recorder refused the header or a step of an episode.
    #[error("cannot show the episode {}", path.display())]
    Record {
        /// The file of the episode.
        path: PathBuf,
        /// What went wrong. In a box, since it holds a path of its own and paths are large on
        /// Windows.
        source: Box<RecordError>,
    },
    /// The recording cannot be written, or not completely.
    #[error("cannot save the recording {}: {message}", path.display())]
    Save {
        /// Where the recording was to be saved.
        path: PathBuf,
        /// What went wrong.
        message: String,
    },
    /// The program that starts the viewer is not installed.
    #[error(
        "`uvx` was not found: the viewer is started with uv, see https://docs.astral.sh/uv/ \
         to install it; `--save <file.rrd>` writes the recording without it"
    )]
    NoUvx,
    /// `uvx` is there but cannot be started.
    #[error("the viewer cannot be started")]
    ViewerNotStarted(#[source] io::Error),
    /// The viewer ended with an error.
    #[error("the viewer failed: {status}")]
    ViewerFailed {
        /// How it ended.
        status: ExitStatus,
    },
}
