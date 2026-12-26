//! Reading the clips of a scene from the data folder.

use std::fmt::Write as _;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use motion_clips::ClipSampler;
use motion_formats::body::Body;
use motion_formats::clip;
use motion_formats::episode::ClipHash;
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
    let files = read_all(scene, data)?;
    files.into_iter().map(|file| file.parse(body)).collect()
}

/// [`load`] for clips that must be the ones with these `hashes`, one for each clip of the scene.
/// All hashes are compared before any clip is parsed.
///
/// # Errors
/// Those of [`load`], and [`DriveError::ClipChanged`] for a file with another hash.
pub fn load_same(
    scene: &Scene,
    body: &Body,
    data: &Path,
    hashes: &[ClipHash],
) -> Result<Vec<LoadedClip>, DriveError> {
    let files = read_all(scene, data)?;
    let changed = files
        .iter()
        .zip(hashes)
        .find(|(file, hash)| file.sha256 != hash.sha256);
    if let Some((file, hash)) = changed {
        return Err(DriveError::ClipChanged {
            path: file.path.clone(),
            expected: hash.sha256.clone(),
            found: file.sha256.clone(),
        });
    }
    files.into_iter().map(|file| file.parse(body)).collect()
}

/// The path of `relative`, written with `/`, below `base`, joined part by part.
pub(crate) fn below(base: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(base.to_path_buf(), |path, part| path.join(part))
}

/// A clip file as it was read, not parsed yet.
struct ClipFile {
    path: PathBuf,
    bytes: Vec<u8>,
    sha256: String,
}

fn read_all(scene: &Scene, data: &Path) -> Result<Vec<ClipFile>, DriveError> {
    scene
        .clips
        .iter()
        .flatten()
        .map(|entry| ClipFile::read(below(data, &entry.file)))
        .collect()
}

impl ClipFile {
    fn read(path: PathBuf) -> Result<Self, DriveError> {
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Self {
                sha256: sha256_hex(&bytes),
                path,
                bytes,
            }),
            Err(source) if source.kind() == ErrorKind::NotFound => {
                Err(DriveError::ClipMissing { path })
            }
            Err(source) => Err(DriveError::ClipRead { path, source }),
        }
    }

    fn parse(self, body: &Body) -> Result<LoadedClip, DriveError> {
        let text = String::from_utf8_lossy(&self.bytes);
        let parsed = clip::load(&text).map_err(|source| DriveError::ClipInvalid {
            path: self.path.clone(),
            source,
        })?;
        let sampler = ClipSampler::new(&parsed, body).map_err(|source| DriveError::ClipBody {
            path: self.path.clone(),
            body: body.name.clone(),
            source: Box::new(source),
        })?;
        tracing::debug!(clip = %self.path.display(), "clip loaded");
        Ok(LoadedClip {
            sampler: Arc::new(sampler),
            sha256: self.sha256,
        })
    }
}

/// The SHA-256 of `bytes` as lower-case hex.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            // Writing to a `String` cannot fail.
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}
