//! The states a body starts a scene with (`docs/contracts/scene.md`, "The start").

use motion_formats::body::Body;
use motion_formats::episode::PartState;
use motion_formats::ground::Ground;
use motion_formats::scene::{Pose, Scene};
use rapier3d::prelude::Rotation;

use crate::convert::{rotation, vector};
use crate::doll::pelvis_index;
use crate::error::SimError;

/// How far the length of a given rotation may be from 1.
const ROTATION_TOLERANCE: f32 = 1e-3;

/// How far the squared length of a rotation is from 1 at most when it was normalised in `f32`.
const ROUNDING: f32 = 1e-6;

/// The state of every part before step 0, in body order. Body and scene must be valid.
///
/// With the pose `Rest` it follows from the scene. With `Clip` it is `given`, already placed in the
/// scene; only its rotations are normalised.
pub(crate) fn states(
    body: &Body,
    scene: &Scene,
    given: Option<&[PartState]>,
) -> Result<Vec<PartState>, SimError> {
    match (scene.start.pose, given) {
        // Finite but huge positions can still add up to infinity.
        (Pose::Rest, None) => checked(body, &at_rest(body, scene)?),
        (Pose::Rest, Some(_)) => Err(SimError::StartNotWanted),
        (Pose::Clip, None) => Err(SimError::StartMissing),
        (Pose::Clip, Some(given)) => checked(body, given),
    }
}

/// The rest pose, turned by the yaw, with the pelvis above the position of the start.
fn at_rest(body: &Body, scene: &Scene) -> Result<Vec<PartState>, SimError> {
    let pelvis = vector(body.parts[pelvis_index(body)?].position);
    let turn = Rotation::from_rotation_y(scene.start.yaw);
    let [x, z] = scene.start.position;
    let raise = match scene.ground {
        Ground::Flat { .. } => 0.0,
        Ground::Bumpy { height, .. } => height,
    };
    let state = |position: [f32; 3]| {
        let from_pelvis = turn * (vector(position) - pelvis);
        PartState {
            position: [x + from_pelvis.x, position[1] + raise, z + from_pelvis.z],
            rotation: turn.to_array(),
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
        }
    };
    Ok(body.parts.iter().map(|part| state(part.position)).collect())
}

/// The states with their rotations normalised, or what is wrong with them.
fn checked(body: &Body, states: &[PartState]) -> Result<Vec<PartState>, SimError> {
    if states.len() != body.parts.len() {
        return Err(SimError::StateCount {
            expected: body.parts.len(),
            found: states.len(),
        });
    }
    let states = states.iter().enumerate();
    states
        .map(|(part, state)| {
            if !is_finite(state) {
                return Err(SimError::StartNotFinite { part });
            }
            let turn = rotation(state.rotation);
            if (turn.length() - 1.0).abs() > ROTATION_TOLERANCE {
                return Err(SimError::StartRotation { part });
            }
            // Normalising twice can change the last bit. A start taken from an episode must stay as
            // it is, so that it gives the same episode again.
            let is_unit = (turn.length_squared() - 1.0).abs() <= ROUNDING;
            let turn = if is_unit { turn } else { turn.normalize() };
            Ok(PartState {
                rotation: turn.to_array(),
                ..*state
            })
        })
        .collect()
}

fn is_finite(state: &PartState) -> bool {
    let vectors = [state.position, state.velocity, state.angular_velocity];
    let numbers = vectors.iter().flatten().chain(&state.rotation);
    numbers.copied().all(f32::is_finite)
}
