//! Running a scene from its start to its end, and the poses to compare the run with (§5.5).

use std::path::Path;

use motion_clips::ClipError;
use motion_formats::FormatError;
use motion_formats::conditions::Conditions;
use motion_formats::episode::{ClipHash, EndReason, Header, PartState, Step};
use motion_formats::kinematics::part_poses;
use motion_formats::physics::PhysicsSettings;
use motion_formats::{FormatName, FormatVersion};
use motion_metrics::{Episode, FallRule, PartPose, Reference, is_broken};
use motion_record::{RecordError, Recorder};
use motion_sim::world::empty_step;
use motion_sim::{Controls, World};

use crate::clips;
use crate::driver::Driver;
use crate::error::DriveError;
use crate::stage::Stage;

/// What the header of an episode says drove the motors.
pub const CONTROLLER: &str = "clip motors and helper, no learning";

/// How a stage is run, besides what its scene says.
#[derive(Debug, Clone)]
pub struct Setup<'a> {
    /// The physics settings of the world.
    pub settings: &'a PhysicsSettings,
    /// The full git commit of the code that runs.
    pub commit: &'a str,
    /// What tells this episode from others of a sweep.
    pub conditions: Option<Conditions>,
}

/// Makes the recorder of an episode from its header.
pub type OpenRecorder<'a> = &'a (dyn Fn(&Header) -> Result<Box<dyn Recorder>, RecordError> + Sync);

/// An episode that was run.
#[derive(Debug, Clone)]
pub struct Played {
    /// What happened.
    pub episode: Episode,
    /// What the clips asked for, for every step of the scene; none for a scene without clips.
    pub reference: Option<Reference>,
}

/// Runs `stage` and gives every step to the recorder that `record` opens, if there is one.
///
/// The episode ends with [`EndReason::Stopped`] at the first step the metrics count as broken, with
/// [`EndReason::Fell`] at the first one that [`FallRule`] finds, and else with
/// [`EndReason::Finished`] after the steps of the scene. The step that ends it is part of it.
///
/// # Errors
/// A [`DriveError`] when the stage cannot be driven, the settings, the scene or the header break a
/// rule, or the recorder fails; the recording then has no end. A simulation that breaks is no
/// error.
pub fn run(
    stage: &Stage,
    setup: &Setup<'_>,
    record: Option<OpenRecorder<'_>>,
) -> Result<Played, DriveError> {
    let format_error = |source| invalid(&stage.scene.name, source);
    let record_error = |source| DriveError::Recorder {
        scene: stage.scene.name.clone(),
        source,
    };
    let (driver, mut world) = set_up(stage, setup.settings)?;
    let header = header(stage, setup, world.start());
    header.validate().map_err(format_error)?;
    let rule = FallRule::new(&stage.body, &stage.scene.ground).map_err(format_error)?;
    let reference = reference_of(stage, &driver)?;
    let mut recorder = record
        .map(|open| open(&header))
        .transpose()
        .map_err(record_error)?;
    let (steps, reason) = play(stage, &driver, &mut world, &rule, recorder.as_deref_mut())?;
    if let Some(recorder) = recorder {
        recorder.finish(reason).map_err(record_error)?;
    }
    tracing::debug!(scene = %stage.scene.name, steps = steps.len(), ?reason, "episode done");
    let episode = Episode::new(header, steps, reason).map_err(format_error)?;
    Ok(Played { episode, reference })
}

/// The driver of `stage` and the world it drives, before the first step.
///
/// # Errors
/// Those of [`run`] for a stage that cannot be driven, and for settings and a scene that break a
/// rule.
pub fn set_up(stage: &Stage, settings: &PhysicsSettings) -> Result<(Driver, World), DriveError> {
    let driver = Driver::new(stage, settings)?;
    let start = driver.start()?;
    let world =
        World::new(&stage.body, &stage.scene, settings, start.as_deref()).map_err(|source| {
            DriveError::Simulation {
                scene: stage.scene.name.clone(),
                source,
            }
        })?;
    Ok((driver, world))
}

/// The reference of a recorded episode, from the clips in `data`; none for a scene without clips.
///
/// # Errors
/// [`DriveError::ClipChanged`] for a clip file whose hash is not that of the header, before any
/// clip is parsed; [`DriveError::Episode`] for a header that breaks a rule; and those of loading
/// clips and of [`Driver::new`].
pub fn reference(header: &Header, data: &Path) -> Result<Option<Reference>, DriveError> {
    header
        .validate()
        .map_err(|source| invalid(&header.scene.name, source))?;
    let stage = Stage {
        scene: header.scene.clone(),
        body: header.body.clone(),
        clips: clips::load_same(&header.scene, &header.body, data, &header.clips)?,
    };
    reference_of(&stage, &Driver::new(&stage, &header.physics)?)
}

fn invalid(scene: &str, source: FormatError) -> DriveError {
    DriveError::Episode {
        scene: scene.to_owned(),
        source,
    }
}

/// The header of an episode of `stage` that begins with the states `start`.
#[must_use]
pub fn header(stage: &Stage, setup: &Setup<'_>, start: &[PartState]) -> Header {
    Header {
        format: FormatName::default(),
        version: FormatVersion::default(),
        body: stage.body.clone(),
        scene: stage.scene.clone(),
        clips: stage
            .clips
            .iter()
            .map(|clip| ClipHash {
                sha256: clip.sha256.clone(),
            })
            .collect(),
        controller: CONTROLLER.to_owned(),
        conditions: setup.conditions.clone(),
        physics: setup.settings.clone(),
        commit: setup.commit.to_owned(),
        rewards: Vec::new(),
        start: start.to_vec(),
    }
}

/// Steps `world` until the episode ends; gives its steps and why it ended.
fn play(
    stage: &Stage,
    driver: &Driver,
    world: &mut World,
    rule: &FallRule,
    mut recorder: Option<&mut (dyn Recorder + 'static)>,
) -> Result<(Vec<Step>, EndReason), DriveError> {
    let scene = || stage.scene.name.clone();
    let mut states = Vec::new();
    let mut controls = Controls::rest(&stage.body);
    let mut steps = Vec::new();
    for number in 0..stage.scene.steps {
        world.states(&mut states);
        driver.drive(number, &states, &mut controls);
        let mut step = empty_step();
        world
            .step(&controls, &mut step)
            .map_err(|source| DriveError::Simulation {
                scene: scene(),
                source,
            })?;
        if let Some(recorder) = recorder.as_deref_mut() {
            recorder
                .step(&step)
                .map_err(|source| DriveError::Recorder {
                    scene: scene(),
                    source,
                })?;
        }
        let end = end_at(&step, rule);
        steps.push(step);
        if let Some(reason) = end {
            return Ok((steps, reason));
        }
    }
    Ok((steps, EndReason::Finished))
}

/// Why the episode ends with `step`, if it does. A broken step is no fall, whatever it looks like.
fn end_at(step: &Step, rule: &FallRule) -> Option<EndReason> {
    if is_broken(step) {
        Some(EndReason::Stopped)
    } else if rule.is_fallen(step) {
        Some(EndReason::Fell)
    } else {
        None
    }
}

/// The poses of the track at the end of every step of the scene; none for a scene without clips.
///
/// # Errors
/// [`DriveError::Track`] when a pose of the track cannot be placed on the body.
pub fn reference_of(stage: &Stage, driver: &Driver) -> Result<Option<Reference>, DriveError> {
    if stage.clips.is_empty() {
        return Ok(None);
    }
    (0..stage.scene.steps)
        .map(|step| pose_at_end(stage, driver, step))
        .collect::<Result<Vec<_>, _>>()
        .map(|steps| Some(Reference::new(steps)))
}

/// Where every part should be at the end of `step`; none where the track has no pose.
fn pose_at_end(
    stage: &Stage,
    driver: &Driver,
    step: u32,
) -> Result<Option<Vec<PartPose>>, DriveError> {
    let Some(pose) = driver.track().pose(driver.end_of(step)) else {
        return Ok(None);
    };
    let joints: Vec<[f32; 4]> = pose.joints.iter().map(|joint| joint.rotation).collect();
    let parts = part_poses(&stage.body, pose.root.position, pose.root.rotation, &joints).map_err(
        |source| DriveError::Track {
            scene: stage.scene.name.clone(),
            source: ClipError::from(source),
        },
    )?;
    let places = parts.into_iter().map(|part| PartPose {
        position: part.position,
        rotation: part.rotation,
    });
    Ok(Some(places.collect()))
}

#[cfg(test)]
mod tests {
    use motion_formats::body::{self, Body};
    use motion_formats::episode::{Contact, ContactOther};
    use motion_formats::ground::Ground;

    use super::*;

    fn human() -> Body {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bodies/human.body.ron");
        body::load(&std::fs::read_to_string(path).expect("the body")).expect("a valid body")
    }

    #[test]
    fn a_step_that_is_broken_and_a_fall_stops_the_episode() {
        let body = human();
        let rule = FallRule::new(&body, &Ground::Flat { friction: 0.8 }).expect("a rule");
        let chest = body.part_index("chest").expect("a chest");
        let state = |position| PartState {
            position,
            rotation: [0.0, 0.0, 0.0, 1.0],
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
        };
        let mut step = empty_step();
        step.parts = body.parts.iter().map(|p| state(p.position)).collect();
        assert_eq!(end_at(&step, &rule), None);
        step.contacts.push(Contact {
            part: u32::try_from(chest).expect("a small index"),
            other: ContactOther::Ground,
            point: [0.0; 3],
            normal: [0.0, 1.0, 0.0],
            impulse: 1.0,
        });
        assert_eq!(end_at(&step, &rule), Some(EndReason::Fell));
        step.parts[chest].velocity[0] = f32::NAN;
        assert!(rule.is_fallen(&step));
        assert_eq!(end_at(&step, &rule), Some(EndReason::Stopped));
    }
}
