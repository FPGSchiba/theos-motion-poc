//! What can go wrong when a BVH file is imported.

use motion_formats::FormatError;

/// Why a BVH file was refused. Lines are counted from 1.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ImportError {
    /// The parser refuses the file; `line` is where.
    #[error("line {line}: {message}")]
    Malformed {
        /// The line of the problem; past the end of the file counts as the last line.
        line: usize,
        /// What the parser said.
        message: String,
    },
    /// The file has a second root joint.
    #[error("line {line}: a clip has one root, this is a second one")]
    SecondRoot {
        /// The line of the second `ROOT`.
        line: usize,
    },
    /// A bone that is not the root moves; a clip cannot hold that.
    #[error("line {line}: bone `{bone}` has position channels that move")]
    MovingBone {
        /// The line of the first frame row in which the bone moves.
        line: usize,
        /// The bone's name.
        bone: String,
    },
    /// A clip needs at least 2 frames.
    #[error("line {line}: {frames} frame(s), a clip needs at least 2")]
    TooFewFrames {
        /// The line of `Frames:`.
        line: usize,
        /// How many frames the file has.
        frames: usize,
    },
    /// The unit is not a positive, finite number of metres.
    #[error("the unit must be a positive, finite number of metres per file unit")]
    Unit,
    /// The reader failed in a way that has no line (a limit, an allocation, a scene it built).
    #[error("the BVH reader failed: {0}")]
    Reader(String),
    /// The clip that came out breaks a rule of the clip format.
    #[error("the imported clip is not valid: {0}")]
    Format(#[from] FormatError),
}
