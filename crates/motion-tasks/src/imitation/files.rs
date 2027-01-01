//! The two files a run depends on, the body and the clip, each held to the hash in the settings.

use std::path::Path;

use motion_drive::DriveError;
use motion_drive::clips::{LoadedClip, load_same, sha256_hex};
use motion_formats::body::Body;
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::episode::ClipHash;
use motion_formats::scene::{Ground, Pose, Scene, SceneClip, Start};

use super::settings::Settings;
use crate::TaskError;
use crate::config::refuse;
use crate::parts::read_body;

/// The body and the clip of a run, read once and checked against their hashes.
#[derive(Debug)]
pub struct Files {
    /// The body the settings name.
    pub body: Body,
    /// The clip the settings name, with the hash of its file.
    pub clip: LoadedClip,
}

/// The one-clip scene that `load_same` needs to find the file; nothing else of it is used.
fn scene_of(settings: &Settings) -> Scene {
    Scene {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: "imitation".to_owned(),
        body: settings.body.clone(),
        ground: Ground::Flat { friction: 0.8 },
        start: Start {
            position: [0.0, 0.0],
            yaw: 0.0,
            pose: Pose::Clip,
        },
        clips: Some(vec![SceneClip {
            file: settings.clip.clone(),
            start_step: 0,
            from: None,
            hold: None,
        }]),
        shoves: None,
        helper: None,
        seed: 0,
        steps: 1,
    }
}

impl Files {
    /// Reads the body below `root` and the clip below `root/data`, and refuses a file whose hash is
    /// not the one in `settings`. The body's hash is taken with LF line ends, so a checkout with CRLF
    /// gives the same one; the clip's is over its bytes.
    ///
    /// # Errors
    /// [`TaskError::Read`] or [`TaskError::Body`] for the body file, [`TaskError::BodyChanged`] for
    /// another hash of it, [`TaskError::ClipChanged`] for another hash of the clip, and
    /// [`TaskError::Drive`] for a clip that is missing or not valid.
    pub fn load(settings: &Settings, root: &Path) -> Result<Self, TaskError> {
        let path = root.join(&settings.body);
        let (text, body) = read_body(&path)?;
        let found = sha256_hex(text.replace("\r\n", "\n").as_bytes());
        if found != settings.body_sha256 {
            return Err(TaskError::BodyChanged {
                path,
                expected: settings.body_sha256.clone(),
                found,
            });
        }
        let hashes = [ClipHash {
            sha256: settings.clip_sha256.clone(),
        }];
        let data = root.join(&settings.data);
        let clips =
            load_same(&scene_of(settings), &body, &data, &hashes).map_err(|error| match error {
                DriveError::ClipChanged {
                    path,
                    expected,
                    found,
                } => TaskError::ClipChanged {
                    path,
                    expected,
                    found,
                },
                other => TaskError::Drive(other),
            })?;
        let clip = clips
            .into_iter()
            .next()
            .ok_or_else(|| refuse("clip", "the scene has no clip".to_owned()))?;
        Ok(Self { body, clip })
    }
}
