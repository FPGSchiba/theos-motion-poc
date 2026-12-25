//! Reading the clips of a scene from the data folder.

use std::fmt::Write as _;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use motion_clips::ClipSampler;
use motion_formats::body::Body;
use motion_formats::clip;
use motion_formats::scene::Scene;
use sha2::{Digest, Sha256};

use crate::error::DriveError;

/// A clip of a scene, ready to be sampled, and the hash of its file.
#[derive(Debug, Clone)]
pub struct LoadedClip {
    /// The clip's curves; shared by every track that plays it.
    pub sampler: Arc<ClipSampler>,
    /// The SHA-256 of the clip file's bytes, in lower-case hex.
    pub sha256: String,
}

/// Reads the clips of `scene`, in its order, from `data`.
///
/// # Errors
/// [`DriveError::ClipMissing`] for a file that is not there, and the other clip errors for a file
/// that cannot be read, is not a valid clip or was made for another body.
pub fn load(scene: &Scene, body: &Body, data: &Path) -> Result<Vec<LoadedClip>, DriveError> {
    scene
        .clips
        .iter()
        .flatten()
        .map(|entry| load_one(&below(data, &entry.file), body))
        .collect()
}

/// The path of `relative`, written with `/`, below `base`, joined part by part.
pub(crate) fn below(base: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(base.to_path_buf(), |path, part| path.join(part))
}

fn load_one(path: &Path, body: &Body) -> Result<LoadedClip, DriveError> {
    let bytes = std::fs::read(path).map_err(|source| match source.kind() {
        ErrorKind::NotFound => DriveError::ClipMissing {
            path: path.to_path_buf(),
        },
        _ => DriveError::ClipRead {
            path: path.to_path_buf(),
            source,
        },
    })?;
    let text = String::from_utf8_lossy(&bytes);
    let parsed = clip::load(&text).map_err(|source| DriveError::ClipInvalid {
        path: path.to_path_buf(),
        source,
    })?;
    let sampler = ClipSampler::new(&parsed, body).map_err(|source| DriveError::ClipBody {
        path: path.to_path_buf(),
        body: body.name.clone(),
        source,
    })?;
    tracing::debug!(clip = %path.display(), "clip loaded");
    Ok(LoadedClip {
        sampler: Arc::new(sampler),
        sha256: sha256_hex(&bytes),
    })
}

/// The SHA-256 of `bytes` as lower-case hex.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            // Writing to a `String` cannot fail.
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}
