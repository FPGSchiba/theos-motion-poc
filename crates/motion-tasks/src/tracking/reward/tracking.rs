//! The tracking terms: each gives `e²`, the mean of the squared errors over the parts it names.
//!
//! Everything is in `f64`. "Relative to the pelvis" is the difference of two positions in world
//! axes, with no rotation (plan decision 6), as P07 §5.6 measures it.

use motion_clips::rotation::{angle, quat, vec3};
use motion_formats::episode::PartState;
use motion_metrics::PartPose;

use super::State;

/// The mean of the squares of `errors`; 0 for none.
fn mean_square(errors: impl Iterator<Item = f64>) -> f64 {
    let (sum, count) = errors.fold((0.0, 0_u32), |(sum, count), e| (sum + e * e, count + 1));
    if count == 0 {
        0.0
    } else {
        sum / f64::from(count)
    }
}

/// The angle between the rotations of two parts, in rad; `q` and `-q` are the same rotation.
fn turn_between(doll: &PartState, clip: &PartState) -> f64 {
    angle(quat(doll.rotation).inverse() * quat(clip.rotation))
}

/// The distance of the pelvis to the clip's, in 3D, in the world.
pub(super) fn root_position(state: &State<'_>) -> f64 {
    let pelvis = state.fixed.pelvis;
    let apart = vec3(state.now.parts[pelvis].position) - vec3(state.clip[pelvis].position);
    mean_square(std::iter::once(apart.length()))
}

/// The angle between the two pelvis rotations.
pub(super) fn root_rotation(state: &State<'_>) -> f64 {
    let pelvis = state.fixed.pelvis;
    mean_square(std::iter::once(turn_between(
        &state.now.parts[pelvis],
        &state.clip[pelvis],
    )))
}

fn pose_of(part: &PartState) -> PartPose {
    PartPose {
        position: part.position,
        rotation: part.rotation,
    }
}

/// Every joint, relative to the pelvis, as P07 §5.6 measures it.
pub(super) fn joint_position(state: &State<'_>) -> f64 {
    let own: Vec<PartPose> = state.now.parts.iter().map(pose_of).collect();
    let clip: Vec<PartPose> = state.clip.iter().map(pose_of).collect();
    mean_square(state.fixed.places.errors(&own, &clip))
}

/// The angle between the rotations of every part.
pub(super) fn body_rotation(state: &State<'_>) -> f64 {
    mean_square(
        state
            .now
            .parts
            .iter()
            .zip(state.clip)
            .map(|(doll, clip)| turn_between(doll, clip)),
    )
}

/// The length of the velocity difference of every part, in the world.
pub(super) fn body_velocity(state: &State<'_>) -> f64 {
    mean_square(
        state
            .now
            .parts
            .iter()
            .zip(state.clip)
            .map(|(doll, clip)| (vec3(doll.velocity) - vec3(clip.velocity)).length()),
    )
}

/// The length of the angular velocity difference of every part.
pub(super) fn body_angular_velocity(state: &State<'_>) -> f64 {
    mean_square(
        state.now.parts.iter().zip(state.clip).map(|(doll, clip)| {
            (vec3(doll.angular_velocity) - vec3(clip.angular_velocity)).length()
        }),
    )
}

/// Hands in 3D and feet horizontally only, relative to the pelvis, together.
pub(super) fn end_effectors(state: &State<'_>) -> f64 {
    let fixed = state.fixed;
    let seen = |parts: &[PartState], at: usize| {
        vec3(parts[at].position) - vec3(parts[fixed.pelvis].position)
    };
    let off = |at: usize| seen(&state.now.parts, at) - seen(state.clip, at);
    let hands = fixed.hands.iter().map(|&hand| off(hand).length());
    let feet = fixed.feet.iter().map(|&foot| {
        let apart = off(foot);
        apart.x.hypot(apart.z)
    });
    mean_square(hands.chain(feet))
}

#[cfg(test)]
mod tests {
    use super::*;

    // AC: MP-10.1
    #[test]
    fn the_mean_square_of_nothing_is_0_and_of_3_and_4_is_12_and_a_half() {
        assert!(mean_square(std::iter::empty()).abs() < 1e-12);
        assert!((mean_square([3.0, 4.0].into_iter()) - 12.5).abs() < 1e-12);
    }
}
