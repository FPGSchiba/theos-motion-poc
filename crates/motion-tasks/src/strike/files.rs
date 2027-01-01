//! The files a run depends on, the body, the walk and the punch, each held to the hash in the settings,
//! and whether the clips can be used as the settings say.

use std::path::Path;

use motion_clips::ClipSampler;
use motion_drive::BLEND_SECONDS;
use motion_drive::clips::LoadedClip;
use motion_formats::body::Body;
use motion_metrics::is_striker;

use super::settings::{Settings, StrikeSettings};
use crate::TaskError;
use crate::config::refuse;
use crate::tracking::files::load;
use crate::tracking::settings::cyclic;

/// The frames of the settings in a second of the punch.
pub(super) const FRAMES_PER_SECOND: f64 = 60.0;

/// How far a time may be past an end and still count, in s: a sum of frames is not exactly the end
/// of a clip.
const TOLERANCE: f64 = 1e-6;

/// The body and the clips of a run, read once and checked against their hashes.
#[derive(Debug)]
pub struct Files {
    /// The body the settings name.
    pub body: Body,
    /// The walk, with the hash of its file; it is cyclic.
    pub walk: LoadedClip,
    /// The punch, with the hash of its file; it is not cyclic.
    pub punch: LoadedClip,
}

impl Files {
    /// Reads the body below `root` and the clips below `root/data`, and refuses a file whose hash is
    /// not the one in `settings`.
    ///
    /// # Errors
    /// Those of [`load`], and [`TaskError::Settings`] naming `strike.part` when that is no part with the
    /// role `Striker`, `clip` for a walk that is not cyclic, `punch` for one that is or that ends less
    /// than 0.5 s after `hold_frame`, and `strike.peak_frame` for a frame past the end of the punch.
    pub fn load(settings: &Settings, root: &Path) -> Result<Self, TaskError> {
        let (body, [walk, punch]) = load(
            (&settings.body, &settings.body_sha256),
            &settings.data,
            &[
                ("clip_sha256", &settings.clip, &settings.clip_sha256),
                ("punch_sha256", &settings.punch, &settings.punch_sha256),
            ],
            root,
        )?;
        check_part(&body, &settings.strike.part)?;
        cyclic(&walk.sampler)?;
        check_punch(&punch.sampler, &settings.strike)?;
        Ok(Self { body, walk, punch })
    }
}

/// `name` is a part of `body` with the role `Striker`.
fn check_part(body: &Body, name: &str) -> Result<(), TaskError> {
    let found = body.parts.iter().find(|part| part.name == name);
    if found.is_some_and(is_striker) {
        return Ok(());
    }
    Err(refuse(
        "strike.part",
        format!(
            "the body {} has no part `{name}` with the role Striker",
            body.name
        ),
    ))
}

/// The punch can be laid over the walk from `hold_frame` on, and has the frame of its peak.
fn check_punch(punch: &ClipSampler, strike: &StrikeSettings) -> Result<(), TaskError> {
    if punch.is_cyclic() {
        return Err(refuse(
            "punch",
            "the clip is cyclic; a punch ends".to_owned(),
        ));
    }
    let left = |frame: u32| punch.duration() - f64::from(frame) / FRAMES_PER_SECOND;
    // A clip over another needs time for its two blends.
    let shortest = 2.0 * BLEND_SECONDS;
    if left(strike.hold_frame) < shortest - TOLERANCE {
        return Err(refuse(
            "punch",
            format!(
                "the clip lasts {:.3} s and must go on for {shortest} s after `strike.hold_frame`, \
                 which is {}",
                punch.duration(),
                strike.hold_frame
            ),
        ));
    }
    if left(strike.peak_frame) < -TOLERANCE {
        return Err(refuse(
            "strike.peak_frame",
            format!(
                "frame {} is past the end of the punch, which lasts {:.3} s",
                strike.peak_frame,
                punch.duration()
            ),
        ));
    }
    Ok(())
}
