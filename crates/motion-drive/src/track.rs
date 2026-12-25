//! The pose of a stage's clips at any time.

use motion_clips::rotation::{about_y, array};
use motion_clips::{ClipError, JointState, PlacedClip, Pose, RootState};

use crate::error::DriveError;
use crate::stage::Stage;

/// What the doll should be doing at an episode time: the base clip, the first clip of the scene,
/// placed in the scene. The clips laid over it join here later.
#[derive(Debug, Clone)]
pub struct Track {
    base: Option<PlacedClip>,
    /// The pose that stands in for the clips: the rest pose above the start.
    rest: Pose,
}

impl Track {
    /// The track of `stage`; `step_seconds` is the length of a physics step.
    ///
    /// # Errors
    /// [`DriveError::Track`] for a step that is not a positive, finite number or a clip that
    /// cannot be placed, and [`DriveError::NoPelvis`] for a body without a pelvis.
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
            rest: rest_pose(stage)?,
        })
    }

    /// The pose at the episode time `seconds`; `None` where the base has no pose, and always
    /// without clips.
    #[must_use]
    pub fn pose(&self, seconds: f64) -> Option<Pose> {
        self.base.as_ref()?.sample(seconds)
    }

    /// The pose the motors and the helper follow: held at rest where [`Track::pose`] gives none.
    #[must_use]
    pub fn pose_held(&self, seconds: f64) -> Pose {
        self.base
            .as_ref()
            .map_or_else(|| self.rest.clone(), |base| base.sample_held(seconds))
    }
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
