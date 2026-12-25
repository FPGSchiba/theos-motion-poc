//! BVH files into raw clips.

mod convert;
mod error;
mod euler;
mod lines;
mod parse;

pub use error::ImportError;
use motion_formats::clip::{Clip, Source};

/// What the file does not say: the clip's name and source, and its unit.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportOptions {
    /// The clip's name.
    pub name: String,
    /// Where the clip comes from and under which licence.
    pub source: Source,
    /// Metres per file unit (0.01 for ACCAD, whose files are in centimetres).
    pub unit: f64,
}

/// Reads a BVH file into a raw clip (no `body`).
///
/// # Errors
/// An [`ImportError`]; the one of a malformed file names the line.
pub fn import(bytes: &[u8], options: &ImportOptions) -> Result<Clip, ImportError> {
    if !(options.unit.is_finite() && options.unit > 0.0) {
        return Err(ImportError::Unit);
    }
    let scene = parse::scene(bytes)?;
    convert::clip(&scene, bytes, options)
}
