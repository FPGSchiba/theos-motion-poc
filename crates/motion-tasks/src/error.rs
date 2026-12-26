//! The errors of the tasks.

use std::path::PathBuf;

use motion_drive::DriveError;
use motion_formats::FormatError;
use motion_sim::SimError;

fn settings_text(key: &str, message: &str) -> String {
    if key.is_empty() {
        format!("settings: {message}")
    } else {
        format!("setting `{key}`: {message}")
    }
}

fn observe_text(part: &str, message: &str) -> String {
    if part.is_empty() {
        format!("body: {message}")
    } else {
        format!("body part `{part}`: {message}")
    }
}

/// Why a task refused something. A text names the key, file or part.
#[derive(Debug, thiserror::Error)]
pub enum TaskError {
    /// A setting is missing, unknown, malformed or outside its limits.
    #[error("{}", settings_text(key, message))]
    Settings {
        /// The full key, such as `reward.fall`; empty when no key is at fault (a syntax error).
        key: String,
        /// What is wrong with it.
        message: String,
    },
    /// The body file of a task cannot be read.
    #[error("the body file {} cannot be read", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// Why it cannot be read.
        source: std::io::Error,
    },
    /// The body file of a task is not valid.
    #[error("the body file {} is not valid", path.display())]
    Body {
        /// The file.
        path: PathBuf,
        /// The broken rules.
        source: FormatError,
    },
    /// The body cannot be observed: it has no pelvis, or a joint names a part it lacks.
    #[error("{}", observe_text(part, message))]
    Observe {
        /// The part at fault; empty when the whole body is.
        part: String,
        /// What is wrong.
        message: String,
    },
    /// The simulation refused something.
    #[error(transparent)]
    Sim(#[from] SimError),
    /// A format refused something.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// The part a shove pushes cannot be driven.
    #[error("a shove cannot be applied")]
    ShovedPart(#[from] DriveError),
}
