//! Why a checkpoint was refused or a policy could not be played.

use std::path::PathBuf;

use motion_formats::error::FormatError;

/// Why a checkpoint folder was refused, or why a policy could not answer.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PolicyError {
    /// A file could not be read, or is a text file that is not UTF-8 (`InvalidData`).
    #[error("cannot read {}: {source}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// What the system said.
        source: std::io::Error,
    },
    /// A file was read but is not a valid file of its format.
    #[error("{} is not valid: {source}", path.display())]
    Format {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        source: FormatError,
    },
    /// `tract` refused the network. Its error type is not ours to expose, so it is text.
    #[error("{} is not a usable network: {message}", path.display())]
    Network {
        /// The file.
        path: PathBuf,
        /// What `tract` said.
        message: String,
    },
    /// The checkpoint's layout is not the expected one. Both are written as `<name> v<version>`.
    /// They are equal when only the content differs.
    #[error("{}", layout_differs(found, expected))]
    LayoutDiffers {
        /// The layout in the checkpoint.
        found: String,
        /// The layout the caller expects.
        expected: String,
    },
    /// The checkpoint's physics settings differ from the current ones.
    #[error("the physics settings differ in: {}", keys.join(", "))]
    PhysicsDiffers {
        /// The keys that differ, in the order of the file.
        keys: Vec<&'static str>,
    },
    /// A Rapier world is given, but the checkpoint has no physics settings.
    #[error("the checkpoint has no {}, but a Rapier world is given", path.display())]
    PhysicsMissing {
        /// Where the file would be.
        path: PathBuf,
    },
    /// No Rapier world is given, but the checkpoint has physics settings.
    #[error("the checkpoint has {}, but no Rapier world is given", path.display())]
    PhysicsUnexpected {
        /// The file.
        path: PathBuf,
    },
    /// The network's input or output size is not the layout's.
    #[error("the network has {found} {what}, the layout has {expected}")]
    NetworkSize {
        /// `"observations"` or `"actions"`.
        what: &'static str,
        /// The size in the network.
        found: usize,
        /// The size in the layout.
        expected: usize,
    },
    /// The numbers handed to `act` are no whole rows.
    #[error("{found} numbers are no multiple of the observation size {size}")]
    Length {
        /// How many numbers were given.
        found: usize,
        /// The observation size of the layout.
        size: usize,
    },
    /// A number is `NaN` or infinite, in the observations or in the actions.
    #[error("{what} row {row}, column {column} is not finite")]
    NotFinite {
        /// `"observation"` or `"action"`.
        what: &'static str,
        /// The row, from 0.
        row: usize,
        /// The column, from 0.
        column: usize,
    },
    /// `tract` failed while running the network.
    #[error("inference failed: {message}")]
    Inference {
        /// What `tract` said.
        message: String,
    },
}

fn layout_differs(found: &str, expected: &str) -> String {
    if found == expected {
        format!("the checkpoint has layout {found} as expected, but its content differs")
    } else {
        format!("the checkpoint has layout {found}, expected {expected}")
    }
}
