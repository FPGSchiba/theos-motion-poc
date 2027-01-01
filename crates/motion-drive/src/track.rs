//! The pose of a stage's clips at any time.

mod blend;
mod layer;

use glam::DVec3;
use motion_clips::rotation::{about_y, array};
use motion_clips::{ClipError, ExactJoint, ExactPose, JointState, PlacedClip, Pose, RootState};

pub use blend::BLEND_SECONDS;
use blend::angular_velocity;
pub use layer::LayerTimes;
use layer::Layers;
pub(crate) use layer::TOLERANCE;

use crate::error::DriveError;
use crate::stage::Stage;

/// Half the time over which the velocity of a blended rotation is measured, in s.
const HALF_DIFFERENCE: f64 = 1e-3;

/// What the doll should be doing at an episode time: the base clip, the first clip of the scene,
/// placed in the scene, with every later clip laid over it while it plays.
#[derive(Debug, Clone)]
pub struct Track {
    base: Option<PlacedClip>,
    layers: Layers,
    /// The pose that stands in for the clips: the rest pose above the start.
    rest: Pose,
}

impl Track {
    /// The track of `stage`; `step_seconds` is the length of a physics step.
    ///
    /// # Errors
    /// [`DriveError::Track`] for a step that is not a positive, finite number or a clip that
    /// cannot be placed, [`DriveError::LayerCyclic`], [`DriveError::HoldPastEnd`] and
    /// [`DriveError::LayerShort`] for a later clip that cannot be laid over the base, and
    /// [`DriveError::NoPelvis`] for a body without a pelvis.
    pub fn new(stage: &Stage, step_seconds: f64) -> Result<Self, DriveError> {
        let scene = &stage.scene;
        let track_error = |source: ClipError| DriveError::Track {
            scene: scene.name.clone(),
            source,
        };
        if !(step_seconds.is_finite() && step_seconds > 0.0) {
            return Err(track_error(ClipError::Rate));
        }
        let base = stage
            .clips
            .first()
            .map(|clip| PlacedClip::first(clip.sampler.clone(), scene, step_seconds))
            .transpose()
            .map_err(track_error)?;
        Ok(Self {
            base,
            layers: Layers::new(stage, step_seconds)?,
            rest: rest_pose(stage)?,
        })
    }

    /// When each later clip plays, in the order of the scene.
    #[must_use]
    pub fn layer_times(&self) -> Vec<LayerTimes> {
        self.layers.times()
    }

    /// The pose at the episode time `seconds`; `None` where the base has no pose, and always
    /// without clips.
    #[must_use]
    pub fn pose(&self, seconds: f64) -> Option<Pose> {
        let base = self.base.as_ref()?;
        let pose = base.sample_exact(seconds)?;
        Some(Pose::from(&self.layered(base, pose, seconds)))
    }

    /// The pose the motors and the helper follow: where [`Track::pose`] gives none, the base is
    /// held at rest, and the later clips still play over it.
    #[must_use]
    pub fn pose_held(&self, seconds: f64) -> Pose {
        self.base.as_ref().map_or_else(
            || self.rest.clone(),
            |base| {
                let pose = base.sample_held_exact(seconds);
                Pose::from(&self.layered(base, pose, seconds))
            },
        )
    }

    /// `pose`, that of `base` at `seconds`, with the later clips laid over it. While none plays it
    /// stays as it is.
    fn layered(&self, base: &PlacedClip, pose: ExactPose, seconds: f64) -> ExactPose {
        if !self.layers.play_at(seconds) {
            return pose;
        }
        let (from, to) = difference_times(base, seconds);
        let [before, after] =
            [from, to].map(|t| self.layers.rotations_over(&base.sample_held_exact(t), t));
        let rotations = self.layers.rotations_over(&pose, seconds);
        let mut joints = pose.joints;
        for (index, joint) in self.layers.moved_joints() {
            joints[index] = ExactJoint {
                rotation: rotations[index],
                angular_velocity: if to > from {
                    angular_velocity(before[index], after[index], to - from, joint)
                } else {
                    DVec3::ZERO
                },
            };
        }
        ExactPose {
            root: pose.root,
            joints,
        }
    }
}

/// The two times between which the velocity at `seconds` is measured. Where `base` has a pose at
/// `seconds` but none on one side, that side is `seconds` itself; a base that has neither side
/// plays for less than the difference, and both times are `seconds`.
fn difference_times(base: &PlacedClip, seconds: f64) -> (f64, f64) {
    let has_pose = |t: f64| base.sample_exact(t).is_some();
    let held = !has_pose(seconds);
    let side = |t: f64| if held || has_pose(t) { t } else { seconds };
    (
        side(seconds - HALF_DIFFERENCE),
        side(seconds + HALF_DIFFERENCE),
    )
}

/// The rest pose of the body: the pelvis at its rest height above the start, turned by its yaw.
fn rest_pose(stage: &Stage) -> Result<Pose, DriveError> {
    let body = &stage.body;
    let pelvis = body.pelvis().ok_or_else(|| DriveError::NoPelvis {
        body: body.name.clone(),
    })?;
    let start = &stage.scene.start;
    let height = body.parts[pelvis].position[1];
    Ok(Pose {
        root: RootState {
            position: [start.position[0], height, start.position[1]],
            rotation: array(about_y(f64::from(start.yaw))),
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
        },
        joints: vec![
            JointState {
                rotation: [0.0, 0.0, 0.0, 1.0],
                angular_velocity: [0.0; 3],
            };
            body.joints.len()
        ],
    })
}
