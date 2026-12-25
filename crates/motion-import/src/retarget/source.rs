//! The source skeleton of a clip: where every bone is and how it is turned, frame by frame, in
//! `f64`.

use glam::{DQuat, DVec3};
use motion_clips::rotation::{quat, vec3};
use motion_formats::clip::Clip;

/// A clip's skeleton with its tracks, ready for forward kinematics.
pub(super) struct Source<'a> {
    clip: &'a Clip,
    parents: Vec<Option<usize>>,
    offsets: Vec<DVec3>,
    tracks: Vec<Option<&'a [[f32; 4]]>>,
}

/// Every bone in the world in one frame.
pub(super) struct World {
    pub rotations: Vec<DQuat>,
    pub positions: Vec<DVec3>,
}

impl<'a> Source<'a> {
    /// The skeleton of a valid clip: every bone is listed after its parent.
    pub fn new(clip: &'a Clip) -> Self {
        let index = |name: &str| clip.skeleton.iter().position(|b| b.name == name);
        Self {
            clip,
            parents: clip
                .skeleton
                .iter()
                .map(|bone| bone.parent.as_deref().and_then(index))
                .collect(),
            offsets: clip.skeleton.iter().map(|b| vec3(b.offset)).collect(),
            tracks: clip
                .skeleton
                .iter()
                .map(|bone| {
                    clip.joints
                        .iter()
                        .find(|t| t.joint == bone.name)
                        .map(|t| t.rotations.as_slice())
                })
                .collect(),
        }
    }

    /// The place of a bone in the clip's skeleton.
    pub fn bone(&self, name: &str) -> Option<usize> {
        self.clip.skeleton.iter().position(|b| b.name == name)
    }

    /// The bones in the zero pose, the root at the origin: only distances between bones are
    /// meant to be taken from it, never the root's own `offset`.
    pub fn rest_positions(&self) -> Vec<DVec3> {
        let mut positions: Vec<DVec3> = Vec::with_capacity(self.parents.len());
        for (bone, parent) in self.parents.iter().enumerate() {
            positions.push(parent.map_or(DVec3::ZERO, |p| positions[p] + self.offsets[bone]));
        }
        positions
    }

    /// How many frames the clip has.
    pub fn frames(&self) -> usize {
        self.clip.frames()
    }

    /// Where every bone is in `frame`. The root is where the clip's root track says: its `offset`
    /// is not added.
    pub fn world(&self, frame: usize) -> World {
        let mut rotations: Vec<DQuat> = Vec::with_capacity(self.parents.len());
        let mut positions: Vec<DVec3> = Vec::with_capacity(self.parents.len());
        for (bone, parent) in self.parents.iter().enumerate() {
            match *parent {
                None => {
                    rotations.push(quat(self.clip.root.rotations[frame]));
                    positions.push(vec3(self.clip.root.positions[frame]));
                }
                Some(p) => {
                    let local = self.tracks[bone].map_or(DQuat::IDENTITY, |t| quat(t[frame]));
                    positions.push(positions[p] + rotations[p] * self.offsets[bone]);
                    rotations.push((rotations[p] * local).normalize());
                }
            }
        }
        World {
            rotations,
            positions,
        }
    }
}
