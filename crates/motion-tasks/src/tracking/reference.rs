//! The clip as a reference: what the doll should be doing at a time.
//!
//! [`moment`] and [`targets`] read the driver's track, which is level: the raise of a bumpy ground is
//! only in the doll's start, so after a reset on bumps the clip's pelvis is about one `height` below
//! the doll's in y. That is intended; the observation shows it as it is.

use motion_clips::rotation::array3;
use motion_clips::{ClipSampler, part_states};
use motion_drive::{DriveError, Driver};
use motion_formats::body::Body;
use motion_formats::episode::{PartState, Target};

use crate::TaskError;

/// The clip at one time: the state of every part, level as the track is.
#[derive(Clone, Debug)]
pub struct Moment {
    /// The state of every part, in body order.
    pub parts: Vec<PartState>,
}

/// The clip at the episode time `seconds`.
///
/// # Errors
/// [`TaskError::Drive`] for a body that is not one tree below its pelvis.
pub fn moment(driver: &Driver, body: &Body, seconds: f64) -> Result<Moment, TaskError> {
    let pose = driver.track().pose_held(seconds);
    let parts = part_states(body, &pose).map_err(|source| {
        TaskError::Drive(DriveError::Track {
            scene: driver.scene().name.clone(),
            source,
        })
    })?;
    Ok(Moment { parts })
}

/// The clip's motor targets at the end of `step`: those `Driver::drive` gives.
#[must_use]
pub fn targets(driver: &Driver, body: &Body, step: u32) -> Vec<Target> {
    driver.track().pose_held(driver.end_of(step)).targets(body)
}

/// Where the pelvis starts, so that the middle between the start and the end of the path walked in
/// `seconds` from the clip's time `from` is above the origin.
#[must_use]
pub fn centred(sampler: &ClipSampler, from: f64, seconds: f64) -> [f32; 2] {
    let at = |time: f64| sampler.sample_held_exact(time).root.position;
    let [x, _, z] = array3((at(from) - at(from + seconds)) / 2.0);
    [x, z]
}
