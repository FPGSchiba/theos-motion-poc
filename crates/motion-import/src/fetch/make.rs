//! From the bytes of a BVH to the text of a clip file.

use std::fs;
use std::path::Path;

use motion_formats::body::Body;
use motion_formats::clip::{self, Source};

use super::ClipFailure;
use crate::bvh::{self, ImportOptions};
use crate::list::ClipEntry;
use crate::map::JointMap;
use crate::play::{self, Report};
use crate::retarget::{JointDrop, retarget};
use crate::shape;
use crate::store::below;

/// A clip as it goes to the disk, and what is known about it.
pub(super) struct Made {
    /// The text of the clip file.
    pub(super) text: String,
    /// How much of each joint's rotation its axes could not take.
    pub(super) dropped: Vec<JointDrop>,
    /// What playing the clip showed.
    pub(super) report: Report,
}

/// Title and author as a credit: `<title>, <author>`.
pub(super) fn credit(entry: &ClipEntry) -> String {
    format!("{}, {}", entry.title, entry.author)
}

/// Makes the clip of `entry` from `bvh`. The checks and the playing use the clip as it is read back
/// from the text, so they are about what later users of the file get.
pub(super) fn make(
    entry: &ClipEntry,
    licence: &str,
    bvh: &[u8],
    body: &Body,
    root: &Path,
) -> Result<Made, ClipFailure> {
    let map = joint_map(root, &entry.map)?;
    let options = ImportOptions {
        name: entry.name.clone(),
        source: Source {
            title: credit(entry),
            url: entry.url.clone(),
            licence: licence.to_owned(),
            file: Some(entry.stored_file()),
        },
        unit: entry.unit,
    };
    let raw = bvh::import(bvh, &options).map_err(|source| ClipFailure::Import {
        file: entry.stored_file(),
        source,
    })?;
    let cut = shape::cut(&raw, entry.first, entry.last)?;
    let retargeted = retarget(&cut, &map, body)?;
    let placed = shape::place(&retargeted.clip, body, &entry.play)?;
    let text = clip::save(&placed)?;
    let saved = clip::load(&text)?;
    clip::check_with_body(&saved, body)?;
    let report = play::play(&saved, body)?;
    Ok(Made {
        text,
        dropped: retargeted.dropped,
        report,
    })
}

fn joint_map(root: &Path, map: &str) -> Result<JointMap, ClipFailure> {
    let text = fs::read_to_string(below(root, map)).map_err(|source| ClipFailure::MapRead {
        map: map.to_owned(),
        source,
    })?;
    JointMap::load(&text).map_err(|source| ClipFailure::Map {
        map: map.to_owned(),
        source,
    })
}
