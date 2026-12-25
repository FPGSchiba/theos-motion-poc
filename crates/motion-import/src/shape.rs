//! Shaping a clip for a scene (§5.5 of the phase spec): cutting a part out of a raw clip, closing
//! it to a loop or leaving it as it is, and turning it to its heading.
//!
//! [`cut`] works on the raw clip, before retargeting; [`place`] works on the retargeted clip.

mod close;
mod turn;

use motion_clips::rotation::about_y;
use motion_formats::FormatError;
use motion_formats::body::Body;
use motion_formats::clip::{self, Clip, JointTrack, RootTrack};
use serde::Deserialize;

/// The largest angle between the first and the last frame of a joint or of the root's rotation
/// that closing a loop accepts, in degrees.
pub const MAX_ROTATION_GAP_DEGREES: f64 = 6.0;
/// The largest difference in height between the first and the last frame that closing a loop
/// accepts, in m.
pub const MAX_HEIGHT_GAP: f64 = 0.03;
/// The least way one cycle must cover to have a direction, in m.
pub const MIN_WAY: f64 = 0.01;

/// What a clip is for in a scene; it decides how [`place`] turns it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Play {
    /// The cut is closed to a loop and turned so that one cycle moves along +Z.
    Cycle,
    /// The clip plays once: the direction in the file at `heading` becomes +Z.
    Once {
        /// The direction in the file, in degrees about Y; 0 is +Z and 90 is +X.
        heading: f64,
    },
}

/// Why a clip could not be cut or placed.
#[derive(Debug, thiserror::Error)]
pub enum ShapeError {
    /// The frames asked for are not at least two frames of the clip.
    #[error(
        "frames {first} to {last} are not a range of at least 2 frames of a clip of {frames} frames"
    )]
    Range {
        /// The first frame asked for.
        first: usize,
        /// The last frame asked for.
        last: usize,
        /// The frames of the clip.
        frames: usize,
    },
    /// A joint, or the root's rotation, ends too far from where it starts: the cut is wrong.
    #[error(
        "`{joint}` ends {degrees:.1}° from where it starts, more than the {}° a loop can close",
        MAX_ROTATION_GAP_DEGREES
    )]
    JointGap {
        /// The joint; for the root's rotation, the name of the pelvis.
        joint: String,
        /// The angle between the first and the last frame, in degrees.
        degrees: f64,
    },
    /// The root ends too high or too low: the cut is wrong.
    #[error(
        "the root ends {metres:.3} m above or below where it starts, more than the {} m a loop can close",
        MAX_HEIGHT_GAP
    )]
    HeightGap {
        /// The difference in height, in m.
        metres: f64,
    },
    /// One cycle moves too little to have a direction.
    #[error(
        "one cycle moves the root by less than {} m, so it has no direction",
        MIN_WAY
    )]
    NoWay,
    /// The heading is not a finite number.
    #[error("the heading {degrees} is not a finite number")]
    Heading {
        /// What was given.
        degrees: f64,
    },
    /// The clip or the body is not valid, or the clip does not fit the body.
    #[error("the clip or the body cannot be used: {0}")]
    Format(#[from] FormatError),
}

/// Cuts frames `first` to `last`, both included, out of a raw clip; either is the end of the clip
/// when left out. The result is not cyclic.
///
/// # Errors
/// [`ShapeError::Range`] unless the frames are at least two frames of the clip, and
/// [`ShapeError::Format`] for a clip that is not valid.
pub fn cut(clip: &Clip, first: Option<usize>, last: Option<usize>) -> Result<Clip, ShapeError> {
    clip::validate(clip)?;
    let frames = clip.frames();
    let first = first.unwrap_or(0);
    let last = last.unwrap_or(frames - 1);
    if last >= frames || first >= last {
        return Err(ShapeError::Range {
            first,
            last,
            frames,
        });
    }
    let kept = first..=last;
    Ok(Clip {
        format: clip.format,
        version: clip.version,
        name: clip.name.clone(),
        source: clip.source.clone(),
        rate: clip.rate,
        body: clip.body.clone(),
        cyclic: false,
        skeleton: clip.skeleton.clone(),
        root: RootTrack {
            positions: clip.root.positions[kept.clone()].to_vec(),
            rotations: clip.root.rotations[kept.clone()].to_vec(),
        },
        joints: clip
            .joints
            .iter()
            .map(|track| JointTrack {
                joint: track.joint.clone(),
                rotations: track.rotations[kept.clone()].to_vec(),
            })
            .collect(),
    })
}

/// Places a retargeted clip in the world of the scenes.
///
/// - [`Play::Cycle`] closes the clip to a loop (see the spec, "Closing a loop") and turns it so
///   that one cycle moves along +Z. The result is cyclic.
/// - [`Play::Once`] turns it so that the direction at the heading becomes +Z. The result is not
///   cyclic.
///
/// Either way the pelvis of the first frame is above the origin.
///
/// # Errors
/// A [`ShapeError`]: a clip that does not fit the body, a gap that is too wide to close, a cycle
/// without a way, or a heading that is not a number.
pub fn place(clip: &Clip, body: &Body, play: &Play) -> Result<Clip, ShapeError> {
    clip::validate(clip)?;
    clip::check_with_body(clip, body)?;
    let (shaped, angle) = match *play {
        Play::Cycle => {
            let closed = close::close(clip, body)?;
            let angle = way_to_z(&closed)?;
            (closed, angle)
        }
        Play::Once { heading } => {
            if !heading.is_finite() {
                return Err(ShapeError::Heading { degrees: heading });
            }
            let once = Clip {
                cyclic: false,
                ..clip.clone()
            };
            (once, -heading.to_radians())
        }
    };
    let placed = turn::turned(&shaped, about_y(angle));
    clip::validate(&placed)?;
    clip::check_with_body(&placed, body)?;
    Ok(placed)
}

/// The turn about Y that makes the way of one cycle point along +Z.
fn way_to_z(clip: &Clip) -> Result<f64, ShapeError> {
    let first = clip.root.positions[0];
    let last = clip.root.positions[clip.frames() - 1];
    let (x, z) = (
        f64::from(last[0]) - f64::from(first[0]),
        f64::from(last[2]) - f64::from(first[2]),
    );
    if (x * x + z * z).sqrt() < MIN_WAY {
        return Err(ShapeError::NoWay);
    }
    Ok(libm::atan2(-x, z))
}
