//! Which bone of the clip each part of the body follows.

use glam::DQuat;
use motion_formats::body::Body;

use super::RetargetError;
use super::source::Source;
use crate::map::JointMap;

/// The bone of a part and the turn `C` between them.
#[derive(Clone, Copy)]
pub(super) struct Link {
    pub bone: usize,
    pub turn: DQuat,
}

/// One link for every part of `body`, in the order of `body.parts`.
pub(super) fn link(
    map: &JointMap,
    source: &Source<'_>,
    body: &Body,
) -> Result<Vec<Link>, RetargetError> {
    if let Some(extra) = map
        .parts
        .iter()
        .find(|p| body.part_index(&p.part).is_none())
    {
        return Err(RetargetError::UnknownPart {
            part: extra.part.clone(),
        });
    }
    body.parts
        .iter()
        .map(|part| {
            let entry = map
                .parts
                .iter()
                .find(|p| p.part == part.name)
                .ok_or_else(|| RetargetError::MissingPart {
                    part: part.name.clone(),
                })?;
            let bone = source
                .bone(&entry.bone)
                .ok_or_else(|| RetargetError::MissingBone {
                    part: part.name.clone(),
                    bone: entry.bone.clone(),
                })?;
            Ok(Link {
                bone,
                turn: entry.turn(),
            })
        })
        .collect()
}
