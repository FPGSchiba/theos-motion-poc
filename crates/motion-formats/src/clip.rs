//! The clip format (`*.clip.json`): joint rotations and root motion over time at a fixed rate,
//! with the clip's source and licence. See `docs/contracts/clip.md`.

mod validate;
mod with_body;

use serde::{Deserialize, Serialize};

use crate::envelope::{Format, FormatName, FormatVersion};
use crate::error::FormatError;
use crate::text::{self, JsonStyle};

pub use validate::validate;
pub use with_body::check_with_body;

/// A motion: a skeleton, the motion of its root and the rotations of its joints, frame by frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    /// Always `"clip"`.
    pub format: FormatName<Self>,
    /// Always 1.
    pub version: FormatVersion<Self>,
    /// The clip's name.
    pub name: String,
    /// Where the clip comes from and under which licence.
    pub source: Source,
    /// Frames per second.
    pub rate: f32,
    /// The name of the body the clip was retargeted to; left out for a raw clip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// Whether the last frame leads back to the first.
    pub cyclic: bool,
    /// The bones, each listed after its parent.
    pub skeleton: Vec<Bone>,
    /// The motion of the root bone in the world.
    pub root: RootTrack,
    /// The rotations of the other bones, relative to their parents.
    pub joints: Vec<JointTrack>,
}

/// Where a clip comes from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// A title of the original.
    pub title: String,
    /// The address of the original.
    pub url: String,
    /// The licence id, as in `data/LICENSES.md`; SPDX where one exists.
    pub licence: String,
    /// The original file, relative to `data/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// One bone of the skeleton.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bone {
    /// Unique within the skeleton.
    pub name: String,
    /// The bone it hangs on; none for the root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// From the parent in the skeleton's rest pose, in m; for the root, its place from the origin.
    pub offset: [f32; 3],
}

/// Where the root is and how it is turned, in the world, one entry per frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RootTrack {
    /// The positions in m.
    pub positions: Vec<[f32; 3]>,
    /// The rotations as `[x, y, z, w]`.
    pub rotations: Vec<[f32; 4]>,
}

/// The rotations of one joint relative to its parent, one per frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointTrack {
    /// The name of a bone of the skeleton that is not its root.
    pub joint: String,
    /// The rotations as `[x, y, z, w]`.
    pub rotations: Vec<[f32; 4]>,
}

impl Format for Clip {
    const NAME: &'static str = "clip";
    const VERSION: u32 = 1;
    const TYPE_NAME: &'static str = "Clip";
}

/// Reads a clip from JSON text and validates it.
///
/// # Errors
/// A [`FormatError`] for a parse error, a wrong format or version, or a broken rule.
pub fn load(text: &str) -> Result<Clip, FormatError> {
    let clip = text::load_json::<Clip>(text)?;
    validate(&clip)?;
    Ok(clip)
}

/// Validates a clip and writes it as compact JSON.
///
/// # Errors
/// A [`FormatError`] when the clip is not valid.
pub fn save(clip: &Clip) -> Result<String, FormatError> {
    validate(clip)?;
    text::save_json(clip, JsonStyle::Compact)
}

impl Clip {
    /// How many frames the clip has: the length of the root's positions.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.root.positions.len()
    }

    /// How long the clip lasts in seconds: `(frames - 1) / rate`.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "a clip has far fewer than 2^24 frames, which f32 holds exactly"
    )]
    pub fn duration(&self) -> f32 {
        self.frames().saturating_sub(1) as f32 / self.rate
    }
}
