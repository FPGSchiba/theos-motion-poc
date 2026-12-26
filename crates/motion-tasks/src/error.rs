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
    /// The body file of a task is not valid.
    #[error("the body file {} is not valid", path.display())]
    Body {
        /// The file.
        path: PathBuf,
        /// The broken rules.
        source: FormatError,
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
