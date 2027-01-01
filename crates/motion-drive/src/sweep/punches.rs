//! The punches of a sweep (§5.6): the punch scene run once for every start of its last clip, each
//! run with one attempt, and the peak of that clip alone.

use motion_clips::{ClipError, part_states};
use motion_formats::conditions::Conditions;
use motion_formats::episode::{EndReason, Step};
use motion_formats::scene::{self, Pose, Scene, SceneClip};
use motion_formats::strike::{Attempt, Strikes};
use motion_metrics::{
    DETECTION, Episode, Input, Measured, MetricsError, StrikeMode, Totals, is_striker, report,
};
use motion_sim::world::empty_step;

use super::plan::PunchPlan;
use super::setting::Setting;
use super::values;
use crate::driver::Driver;
use crate::episode::{self, Setup};
use crate::error::DriveError;
use crate::stage::Stage;
use crate::track::{LayerTimes, TOLERANCE};

/// One run of the punch scene.
#[derive(Debug, Clone)]
pub(super) struct Punch {
    /// The punch scene with its last clip at the start of this run; it ends with that clip.
    stage: Stage,
    /// Where the strike may be: between the blends of the clip.
    attempt: Attempt,
    /// `<punch scene>-<start>`, which the names of its files start with.
    name: String,
}

/// What one run of the punch scene gave.
#[derive(Debug)]
pub(super) struct Judged {
    pub totals: Totals,
    /// The strike report and its file name; none for a broken episode.
    pub report: Option<(String, Strikes)>,
}

/// Every run of the punch scene in `stage`, in the order of the starts.
///
/// # Errors
/// A [`DriveError`] for a scene without a clip over its base, a last clip with a `hold`, a part
/// that is no striker, and a start at which the scene is not valid or cannot be driven.
pub(super) fn of_plan(
    stage: &Stage,
    plan: &PunchPlan,
    setup: &Setup<'_>,
) -> Result<Vec<Punch>, DriveError> {
    let scene = || stage.scene.name.clone();
    if stage.clips.len() < 2 {
        return Err(DriveError::PunchClips { scene: scene() });
    }
    // The start of the last clip moves, and the step it would be held until does not.
    let last = stage.scene.clips.iter().flatten().last();
    if last.is_some_and(|clip| clip.hold.is_some()) {
        return Err(DriveError::PunchHold { scene: scene() });
    }
    let mut parts = stage.body.parts.iter();
    if !parts.any(|part| part.name == plan.part && is_striker(part)) {
        return Err(DriveError::PunchPart {
            scene: scene(),
            part: plan.part.clone(),
        });
    }
    (plan.first_start..)
        .zip(0..plan.starts)
        .map(|(start, _)| Punch::starting_at(stage, &plan.part, start, setup))
        .collect()
}

impl Punch {
    fn starting_at(
        stage: &Stage,
        part: &str,
        start: u32,
        setup: &Setup<'_>,
    ) -> Result<Self, DriveError> {
        let moved = Stage {
            scene: with_last_clip_at(&stage.scene, start),
            ..stage.clone()
        };
        let driver = Driver::new(&moved, setup.settings)?;
        let times = last_layer(&driver, &moved.scene)?;
        let scene = Scene {
            steps: steps_until(&driver, times.end),
            ..moved.scene
        };
        scene::validate(&scene).map_err(|source| DriveError::PunchStart {
            scene: scene.name.clone(),
            start,
            source,
        })?;
        let attempt = attempt(&driver, part, times.full_from, times.full_to).ok_or_else(|| {
            DriveError::PunchShort {
                scene: scene.name.clone(),
                start,
            }
        })?;
        Ok(Self {
            name: format!("{}-{start:03}", scene.name),
            stage: Stage { scene, ..moved },
            attempt,
        })
    }

    /// The file name of the strike report.
    pub fn report_name(&self) -> String {
        format!("{}.strikes.json", self.name)
    }

    /// The name the recording of this run would have.
    fn episode_name(&self) -> String {
        format!("{}.episode.msgpack", self.name)
    }

    /// Runs this punch with the helper at `setting` and judges its attempt.
    ///
    /// # Errors
    /// Those of [`episode::run`] and of the metrics. A broken episode is no error: it counts in the
    /// totals and has no report.
    pub fn judge(&self, setting: &Setting, setup: &Setup<'_>) -> Result<Judged, DriveError> {
        let played = episode::run(&setting.applied_to(&self.stage), setup, None)?;
        let attempts = std::slice::from_ref(&self.attempt);
        let unmeasurable = |source| values::unmeasurable(&self.stage.scene, source);
        let totals = Totals::of(&Input {
            episode: &played.episode,
            strikes: StrikeMode::Attempts(attempts),
            reference: played.reference.as_ref(),
        })
        .map_err(unmeasurable)?;
        let name = self.episode_name();
        let report = match report(&played.episode, &name, &DETECTION, Some(attempts)) {
            Ok(strikes) => Some((self.report_name(), strikes)),
            Err(error @ MetricsError::Broken { .. }) => {
                tracing::warn!(punch = %self.name, %error, "no strike report");
                None
            }
            Err(error) => return Err(unmeasurable(error)),
        };
        Ok(Judged { totals, report })
    }
}

/// The peak speed of `part` in the last clip of `stage` alone, in m/s: the poses and velocities of
/// the clip without physics, helper and contacts, judged as a punch between its blends. The step
/// the clip starts at does not matter.
///
/// # Errors
/// [`DriveError::ClipFalls`] for a clip that the metrics would cut at a fall,
/// [`DriveError::ClipPeak`] for one without a strike, and those of the metrics.
pub(super) fn clip_peak(stage: &Stage, part: &str, setup: &Setup<'_>) -> Result<f64, DriveError> {
    let times = last_layer(&Driver::new(stage, setup.settings)?, &stage.scene)?;
    let alone = last_clip_alone(stage);
    let driver = Driver::new(&alone, setup.settings)?;
    let missing = || DriveError::ClipPeak {
        scene: stage.scene.name.clone(),
        part: part.to_owned(),
    };
    let from = times.full_from - times.start;
    let to = times.full_to - times.start;
    let attempt = attempt(&driver, part, from, to).ok_or_else(missing)?;
    let steps = steps_until(&driver, times.end - times.start);
    let episode = as_animated(&alone, &driver, steps, setup)?;
    let unmeasurable = |source| values::unmeasurable(&stage.scene, source);
    if let Some(step) = Measured::of(&episode).map_err(unmeasurable)?.fall() {
        return Err(DriveError::ClipFalls {
            scene: stage.scene.name.clone(),
            step,
        });
    }
    let totals = Totals::of(&Input {
        episode: &episode,
        strikes: StrikeMode::Attempts(&[attempt]),
        reference: None,
    })
    .map_err(unmeasurable)?;
    let measures = totals
        .measures(&Conditions::default())
        .map_err(unmeasurable)?;
    values::peak(&measures, part).ok_or_else(missing)
}

/// `scene` with its last clip starting at `start`.
fn with_last_clip_at(scene: &Scene, start: u32) -> Scene {
    let clips = scene.clips.as_deref().unwrap_or_default();
    let moved = clips.split_last().map(|(last, before)| {
        let last = SceneClip {
            start_step: start,
            ..last.clone()
        };
        before.iter().cloned().chain([last]).collect()
    });
    Scene {
        clips: moved,
        ..scene.clone()
    }
}

/// The scene of `stage` with its last clip as the only one, from step 0, and nothing that acts on
/// the doll.
fn last_clip_alone(stage: &Stage) -> Stage {
    let scene = &stage.scene;
    let entry = scene.clips.iter().flatten().last().map(|clip| SceneClip {
        start_step: 0,
        ..clip.clone()
    });
    let mut start = scene.start.clone();
    start.pose = Pose::Clip;
    Stage {
        scene: Scene {
            start,
            clips: Some(entry.into_iter().collect()),
            shoves: None,
            helper: None,
            ..scene.clone()
        },
        body: stage.body.clone(),
        clips: stage.clips.last().cloned().into_iter().collect(),
    }
}

/// When the last clip of `scene` plays.
fn last_layer(driver: &Driver, scene: &Scene) -> Result<LayerTimes, DriveError> {
    let times = driver.track().layer_times();
    times.last().copied().ok_or_else(|| DriveError::PunchClips {
        scene: scene.name.clone(),
    })
}

/// How many steps end at `end` or before it.
fn steps_until(driver: &Driver, end: f64) -> u32 {
    first_step(|step| driver.end_of(step) > end + TOLERANCE)
}

/// The attempt of `part` in the steps that end from `from` to `to`; none when there is no such
/// step.
fn attempt(driver: &Driver, part: &str, from: f64, to: f64) -> Option<Attempt> {
    let first = first_step(|step| driver.end_of(step) >= from - TOLERANCE);
    let last = steps_until(driver, to).checked_sub(1)?;
    (first <= last).then(|| Attempt {
        part: part.to_owned(),
        first_step: first,
        last_step: last,
    })
}

/// The first step for which `holds`, which has to hold for every later one too; `u32::MAX` when it
/// holds for none before.
fn first_step(holds: impl Fn(u32) -> bool) -> u32 {
    let (mut low, mut high) = (0, u32::MAX);
    while low < high {
        let middle = low + (high - low) / 2;
        if holds(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

/// An episode of `steps` steps in which the body of `stage` is where its clip has it.
fn as_animated(
    stage: &Stage,
    driver: &Driver,
    steps: u32,
    setup: &Setup<'_>,
) -> Result<Episode, DriveError> {
    let track_error = |source: ClipError| DriveError::Track {
        scene: stage.scene.name.clone(),
        source,
    };
    let start = part_states(&stage.body, &driver.track().pose_held(0.0)).map_err(track_error)?;
    let steps = (0..steps)
        .map(|number| {
            let pose = driver.track().pose_held(driver.end_of(number));
            Ok(Step {
                step: number,
                parts: part_states(&stage.body, &pose)?,
                targets: pose.targets(&stage.body),
                ..empty_step()
            })
        })
        .collect::<Result<_, ClipError>>()
        .map_err(track_error)?;
    let header = episode::header(stage, setup, &start);
    Episode::new(header, steps, EndReason::Finished).map_err(|source| DriveError::Episode {
        scene: stage.scene.name.clone(),
        source,
    })
}
