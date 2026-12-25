//! Turning a clip about Y and moving it so that its first pelvis is above the origin.

use glam::{DQuat, DVec3};
use motion_clips::rotation::{array, array3, quat, vec3};
use motion_formats::clip::{Clip, RootTrack};

/// The clip with its root turned by `turn` about the origin, then moved on the ground so that the
/// pelvis of frame 0 is above the origin. Joint rotations are relative to their parents and stay.
pub(super) fn turned(clip: &Clip, turn: DQuat) -> Clip {
    let turned: Vec<DVec3> = clip
        .root
        .positions
        .iter()
        .map(|p| turn * vec3(*p))
        .collect();
    let start = turned.first().copied().unwrap_or(DVec3::ZERO);
    let shift = DVec3::new(-start.x, 0.0, -start.z);
    Clip {
        root: RootTrack {
            positions: turned.iter().map(|p| array3(*p + shift)).collect(),
            rotations: clip
                .root
                .rotations
                .iter()
                .map(|q| array((turn * quat(*q)).normalize()))
                .collect(),
        },
        ..clip.clone()
    }
}
