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
    /// The task cannot play a stage it was given.
    #[error("the scene `{scene}` {problem}")]
    Stage {
        /// The scene's name.
        scene: String,
        /// What is wrong with it, such as "has no clip to follow".
        problem: String,
    },
    /// A task does not begin with what every task that follows clips shares.
    #[error("the {task} task {problem}")]
    Rules {
        /// The task's name.
        task: &'static str,
        /// What is wrong with it.
        problem: &'static str,
    },
    /// The simulation refused something.
    #[error(transparent)]
    Sim(#[from] SimError),
    /// A format refused something.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// The body file is not the one the settings name: its hash differs.
    #[error(
        "the body file {} was changed: its hash is {found}, the settings have {expected}",
        path.display()
    )]
    BodyChanged {
        /// The file.
        path: PathBuf,
        /// The hash in the settings.
        expected: String,
        /// The hash of the file, with LF line ends.
        found: String,
    },
    /// A clip file is not the one the settings name: its hash differs.
    #[error(
        "the clip file {} was changed: its hash is {found}, the settings have {expected} in `{key}`",
        path.display()
    )]
    ClipChanged {
        /// The key of the hash in the settings, such as `clip_sha256`.
        key: String,
        /// The file.
        path: PathBuf,
        /// The hash in the settings.
        expected: String,
        /// The hash of the file.
        found: String,
    },
    /// The clip file cannot be used: missing, not valid or made for another body.
    #[error(transparent)]
    Drive(DriveError),
    /// The part a shove pushes cannot be driven.
    #[error("a shove cannot be applied")]
    ShovedPart(#[from] DriveError),
}
