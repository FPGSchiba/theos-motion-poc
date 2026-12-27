//! The files a run depends on, the body and its clips, each held to the hash in the settings.

use std::path::Path;

use motion_drive::DriveError;
use motion_drive::clips::{LoadedClip, load_same, sha256_hex};
use motion_formats::body::Body;
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::episode::ClipHash;
use motion_formats::scene::{Ground, Pose, Scene, SceneClip, Start};

use crate::TaskError;
use crate::config::refuse;
use crate::parts::read_body;

/// The one-clip scene that `load_same` needs to find `file`; nothing else of it is used.
fn scene_of(body: &str, file: &str) -> Scene {
    Scene {
        format: FormatName::default(),
        version: FormatVersion::default(),
        name: "files".to_owned(),
        body: body.to_owned(),
        ground: Ground::Flat { friction: 0.8 },
        start: Start {
            position: [0.0, 0.0],
            yaw: 0.0,
            pose: Pose::Clip,
        },
        clips: Some(vec![SceneClip {
            file: file.to_owned(),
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

/// Reads the body, a file below `root` with its hash, and the clips below `root/data`, in their
/// order, and refuses a file with another hash. A clip is the key of its hash in the settings, its file
/// and that hash. The body's hash is taken with LF line ends, so a checkout with CRLF gives the same
/// one; a clip's is over its bytes.
///
/// # Errors
/// [`TaskError::Read`] or [`TaskError::Body`] for the body file, [`TaskError::BodyChanged`] for
/// another hash of it, [`TaskError::ClipChanged`] with the key for another hash of a clip, and
/// [`TaskError::Drive`] for a clip that is missing or not valid.
pub fn load<const N: usize>(
    body: (&str, &str),
    data: &str,
    clips: &[(&str, &str, &str); N],
    root: &Path,
) -> Result<(Body, [LoadedClip; N]), TaskError> {
    let (body_file, body_sha256) = body;
    let path = root.join(body_file);
    let (text, body) = read_body(&path)?;
    let found = sha256_hex(text.replace("\r\n", "\n").as_bytes());
    if found != body_sha256 {
        return Err(TaskError::BodyChanged {
            path,
            expected: body_sha256.to_owned(),
            found,
        });
    }
    let data = root.join(data);
    let mut loaded = Vec::with_capacity(N);
    // One at a time, so that the error can name the key of the clip that was changed.
    for &(key, file, sha256) in clips {
        let hashes = [ClipHash {
            sha256: sha256.to_owned(),
        }];
        let clip = load_same(&scene_of(body_file, file), &body, &data, &hashes);
        loaded.extend(clip.map_err(|error| refusal(key, error))?);
    }
    // `load_same` gives one clip for each scene of one clip, so there are N.
    let clips = loaded
        .try_into()
        .map_err(|_| refuse("data", format!("does not give {N} clips")))?;
    Ok((body, clips))
}

/// `error` as the task gives it; a changed clip names the `key` of its hash.
fn refusal(key: &str, error: DriveError) -> TaskError {
    match error {
        DriveError::ClipChanged {
            path,
            expected,
            found,
        } => TaskError::ClipChanged {
            key: key.to_owned(),
            path,
            expected,
            found,
        },
        other => TaskError::Drive(other),
    }
}
