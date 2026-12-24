//! The clip list `clips/clips.ron` of `motion fetch-clips` (§5.5 of the phase spec): which clips
//! to fetch, where each is from, under which licence, and how to cut and place it.
//!
//! The list is read and checked here; it holds no motion. The licences are checked per clip by
//! [`crate::licence::allowed`] when a run reaches the clip, so one bad licence stops no other clip.
//!
//! - `check`: the rules a list must keep, so that no two clips write the same file with different
//!   content.
//! - `lines`: finds the line of a clip's key in the text, for the messages.

use serde::Deserialize;

use crate::ron_file::{self, FileError};
use crate::shape::Play;

mod check;
mod lines;

/// The only version of the file there is.
pub(crate) const VERSION: u32 = 1;

/// The clip list. Paths are relative to the repo root and written with `/`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipList {
    /// Always 1.
    pub version: u32,
    /// The body file the clips are made for.
    pub body: String,
    /// The clips, in the order they are made.
    pub clips: Vec<ClipEntry>,
}

/// One clip of the list.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipEntry {
    /// The name of the clip: `[a-z0-9_]+`, unique in the list.
    pub name: String,
    /// The title of the recording, for the credit.
    pub title: String,
    /// The author, for the credit.
    pub author: String,
    /// Where the download is.
    pub url: String,
    /// The licence id as SPDX writes it.
    pub licence: String,
    /// The SHA-256 of the download, 64 hexadecimal digits.
    pub sha256: String,
    /// The file inside the zip; left out for a plain BVH.
    pub member: Option<String>,
    /// The length of one unit of the file in m.
    pub unit: f64,
    /// The joint map file.
    pub map: String,
    /// The first frame, counted from 0; the start of the file when left out.
    pub first: Option<usize>,
    /// The last frame, included; the end of the file when left out.
    pub last: Option<usize>,
    /// What the clip is for.
    pub play: Play,
}

/// Why a clip list was refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ListError {
    /// The file does not parse, or has an unknown or missing key.
    #[error("{0}")]
    File(#[from] FileError),
    /// The version is not 1.
    #[error("{}`version` is {found}, only 1 is known", at(*line))]
    Version {
        /// The version in the file.
        found: u32,
        /// The line of the key.
        line: Option<usize>,
    },
    /// A value breaks a rule.
    #[error("{}{}`{key}`: {reason}", at(*line), who(clip.as_deref()))]
    Key {
        /// The clip, or `None` for a key of the list itself.
        clip: Option<String>,
        /// The key.
        key: &'static str,
        /// What is wrong.
        reason: String,
        /// The line of the key.
        line: Option<usize>,
    },
    /// Two clips have the same name.
    #[error("{}clip `{clip}` is listed twice", at(*line))]
    Duplicate {
        /// The name.
        clip: String,
        /// The line of the second entry.
        line: Option<usize>,
    },
    /// Two clips would write the same file with different content.
    #[error("{}clip `{clip}` and clip `{other}`: {reason}", at(*line))]
    Clash {
        /// The later clip.
        clip: String,
        /// The earlier clip.
        other: String,
        /// What they have in common and where they differ.
        reason: String,
        /// The line of the later clip.
        line: Option<usize>,
    },
}

fn at(line: Option<usize>) -> String {
    line.map_or_else(String::new, |l| format!("line {l}: "))
}

fn who(clip: Option<&str>) -> String {
    clip.map_or_else(String::new, |name| format!("clip `{name}`: "))
}

impl ClipList {
    /// Reads a clip list from RON text and checks it. Licences are not judged here.
    ///
    /// # Errors
    /// A [`ListError`] naming the clip, the key and, where it is known, the line.
    pub fn load(text: &str) -> Result<Self, ListError> {
        let list: Self = ron_file::read(text)?;
        check::list(&list, text)?;
        Ok(list)
    }
}

impl ClipEntry {
    /// The BVH below `data/`, written with `/`: `<map stem>/<member>`, or `<map stem>/<name>.bvh`
    /// without a member. Folders inside the zip are joined with `_` (`a/b/X.bvh` gives
    /// `a_b_X.bvh`), so a member of another folder is another file.
    #[must_use]
    pub fn stored_file(&self) -> String {
        let file = self.member.as_deref().map_or_else(
            || format!("{}.bvh", self.name),
            |member| member.replace('/', "_"),
        );
        format!("{}/{file}", check::map_stem(&self.map))
    }

    /// The clip file below `data/`: `clips/<name>.clip.json`.
    #[must_use]
    pub fn clip_file(&self) -> String {
        format!("clips/{}.clip.json", self.name)
    }
}

#[cfg(test)]
mod tests;
