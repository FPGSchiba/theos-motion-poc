//! The two files a run depends on, the body and the clip, each held to the hash in the settings.

use std::path::Path;

use motion_drive::clips::LoadedClip;
use motion_formats::body::Body;

use super::settings::Settings;
use crate::TaskError;
use crate::config::refuse;
use crate::tracking::files::load;

/// The body and the clip of a run, read once and checked against their hashes.
#[derive(Debug)]
pub struct Files {
    /// The body the settings name.
    pub body: Body,
    /// The clip the settings name, with the hash of its file.
    pub clip: LoadedClip,
}

impl Files {
    /// Reads the body below `root` and the clip below `root/data`, and refuses a file whose hash is
    /// not the one in `settings`.
    ///
    /// # Errors
    /// Those of [`load`].
    pub fn load(settings: &Settings, root: &Path) -> Result<Self, TaskError> {
        let (body, clips) = load(
            (&settings.body, &settings.body_sha256),
            &settings.data,
            &[("clip_sha256", &settings.clip, &settings.clip_sha256)],
            root,
        )?;
        let clip = clips
            .into_iter()
            .next()
            .ok_or_else(|| refuse("clip", "the scene has no clip".to_owned()))?;
        Ok(Self { body, clip })
    }
}
