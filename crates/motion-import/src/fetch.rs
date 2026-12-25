//! The whole run behind `motion fetch-clips` (§5.5 of the phase spec).
//!
//! For every clip of the list, everything is first computed in memory: the BVH comes from `data/`
//! or from the network, and becomes a clip that is loaded again and played. Only then the BVH, the
//! clip and the table `data/LICENSES.md` are written as one step, the table last. So a clip that
//! fails leaves its files and rows as they were, and after a crash between files and table the
//! next run finds rows that do not fit and brings them up to date.
//!
//! - `error`: why a run could not start, or a clip was not made.
//! - `make`: from the bytes of a BVH to the text of a clip.
//! - `run`: one clip after the other.
//!
//! Two runs at the same time on the same `data/` are not supported.

use std::path::PathBuf;

use crate::download::Downloader;
use crate::play::Report;
use crate::retarget::JointDrop;

mod error;
mod make;
mod run;
#[cfg(test)]
mod tests;

pub use error::{ClipFailure, FetchError};

/// Where a run reads and writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchPaths {
    /// The root of the repository: the body and the maps of the list are read below it.
    pub root: PathBuf,
    /// The clip list.
    pub list: PathBuf,
    /// The folder of the motion data, which holds `LICENSES.md`; it may be a link to a folder.
    pub data: PathBuf,
}

/// What became of every clip of the list.
#[derive(Debug)]
pub struct Summary {
    /// One outcome per clip, in the order of the list.
    pub clips: Vec<Outcome>,
}

impl Summary {
    /// Whether any clip failed.
    #[must_use]
    pub fn failed(&self) -> bool {
        self.clips.iter().any(|clip| clip.result.is_err())
    }
}

/// What became of one clip.
#[derive(Debug)]
pub struct Outcome {
    /// The name of the clip.
    pub name: String,
    /// What was done, or why the clip was not made.
    pub result: Result<Fetched, ClipFailure>,
}

/// A clip that is in `data/` and in the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Fetched {
    /// Whether the BVH came from the network in this run. It is true for every clip of such a BVH,
    /// also when an earlier clip of the run brought it.
    pub downloaded: bool,
    /// Whether the BVH or the clip file was written; false when both were there already.
    pub written: bool,
    /// How much of each joint's rotation its axes could not take.
    pub dropped: Vec<JointDrop>,
    /// What playing the clip on the body showed.
    pub report: Report,
}

/// Fetches and makes every clip of the list.
///
/// # Errors
/// A [`FetchError`] when nothing could start: the list, the body or the table cannot be used. A
/// clip that fails is no error here; see [`Summary::failed`].
pub fn fetch_clips(paths: &FetchPaths) -> Result<Summary, FetchError> {
    let today = time::OffsetDateTime::now_utc().date();
    run::run(paths, &Downloader::new(), today)
}
