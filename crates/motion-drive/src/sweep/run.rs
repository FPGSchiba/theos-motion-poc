//! A sweep from its plan to its values: the grid, the punches and the fixed scenes (§5.6).

use std::collections::BTreeSet;
use std::path::Path;

use motion_formats::conditions::Conditions;
use motion_formats::episode::Header;
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::Measure;
use motion_formats::strike::Strikes;
use motion_metrics::{Input, StrikeMode, Totals, check_strikers};
use motion_record::{FileRecorder, RecordError, Recorder};
use rayon::prelude::*;

use super::best::{Best, best};
use super::plan::Plan;
use super::punches::{self, Judged, Punch};
use super::setting::Setting;
use super::{check, names, values};
use crate::clips::below;
use crate::episode::{self, OpenRecorder, Setup};
use crate::error::DriveError;
use crate::stage::Stage;

/// A sweep that is ready to run: everything it needs is loaded and checked.
#[derive(Debug, Clone)]
pub struct Sweep {
    /// The scenes the grid runs on.
    grid: Vec<Stage>,
    /// The other fixed scenes, apart from the punch scene.
    others: Vec<Stage>,
    /// The punch scene as it is in its file.
    punch: Stage,
    settings: Vec<Setting>,
    punches: Vec<Punch>,
    /// The part that strikes.
    part: String,
    /// The peak speed of the part in the punch clip alone, in m/s.
    clip_peak: f64,
    physics: PhysicsSettings,
    commit: String,
}

/// What a sweep gave.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The values: of every setting of the grid, of the grid as a whole, of every fixed scene at the
    /// best setting, and of the punches.
    pub values: Vec<Measure>,
    /// The seeds of the scenes, sorted, each once.
    pub seeds: Vec<u64>,
    /// The strike reports of the punches with their file names. A punch whose simulation broke has
    /// none.
    pub reports: Vec<(String, Strikes)>,
    /// The best setting: the usable one with the least help, or with none usable the one that was
    /// measured longest.
    pub best: Setting,
    /// How many settings stay up and keep pace.
    pub usable: usize,
}

impl Sweep {
    /// Loads and checks everything the run needs; nothing is simulated.
    ///
    /// The scenes and bodies of `plan` are below `root`, the clips below `data`. `commit` is the full
    /// git commit of the code that runs.
    ///
    /// # Errors
    /// A [`DriveError`] for a plan, file, scene or setting that the run could not use.
    pub fn prepare(
        plan: Plan,
        root: &Path,
        data: &Path,
        settings: PhysicsSettings,
        commit: String,
    ) -> Result<Self, DriveError> {
        let problems = check::plan(&plan);
        if !problems.is_empty() {
            return Err(DriveError::Plan { problems });
        }
        let load = |file: &String| Stage::load(&below(root, file), root, data);
        let load_all = |files: &[String]| files.iter().map(load).collect::<Result<Vec<_>, _>>();
        let grid = load_all(&plan.grid_scenes)?;
        let others = load_all(&plan.other_scenes)?;
        let punch = load(&plan.punch.scene)?;
        let stages: Vec<&Stage> = fixed(&grid, &others, &punch).collect();
        let named = stages.iter().map(|stage| stage.scene.name.as_str());
        let named: Vec<(&str, &str)> = named.zip(plan.scenes()).collect();
        names::check(&named, &punch.scene.name)?;
        for stage in stages {
            check_stage(stage, &settings)?;
        }
        let setup = Setup {
            settings: &settings,
            commit: &commit,
            conditions: None,
        };
        let punches = punches::of_plan(&punch, &plan.punch, &setup)?;
        let clip_peak = punches::clip_peak(&punch, &plan.punch.part, &setup)?;
        Ok(Self {
            settings: plan.grid.settings(),
            part: plan.punch.part,
            grid,
            others,
            punch,
            punches,
            clip_peak,
            physics: settings,
            commit,
        })
    }

    /// `<scene>.episode.msgpack` for every fixed scene.
    #[must_use]
    pub fn recording_names(&self) -> Vec<String> {
        self.fixed().map(recording_name).collect()
    }

    /// `<punch scene>-<start>.strikes.json` for every punch, the start with at least three digits.
    #[must_use]
    pub fn report_names(&self) -> Vec<String> {
        self.punches.iter().map(Punch::report_name).collect()
    }

    /// Runs the grid, then the punches and the fixed scenes at the best setting. `recordings` is the
    /// folder for the fixed scenes; without it nothing is written.
    ///
    /// The episodes run in parallel on the threads of the current `rayon` pool, and the outcome is
    /// the same for any number of them.
    ///
    /// # Errors
    /// A [`DriveError`] for an episode that cannot be run, measured or recorded, as when a recording
    /// exists already. Recordings made before the error stay.
    pub fn run(&self, recordings: Option<&Path>) -> Result<Outcome, DriveError> {
        let fixed: Vec<&Stage> = self.fixed().collect();
        let in_grid = self.settings.len() * self.grid.len();
        tracing::info!(
            episodes = in_grid + self.punches.len() + fixed.len(),
            settings = self.settings.len(),
            "the sweep runs"
        );
        let points = self.run_grid()?;
        let Best { index, usable } = best(&points).ok_or_else(no_setting)?;
        let setting = self.settings[index];
        tracing::info!(
            ?setting,
            usable,
            "the grid is done; this is the best setting"
        );
        let punches = self.run_punches(&setting)?;
        let scenes = self.run_fixed(&fixed, &setting, recordings)?;

        let summary = values::of_grid(&points, Best { index, usable });
        let mut all: Vec<Measure> = points.into_iter().flatten().collect();
        all.extend(summary);
        all.extend(scenes);
        all.extend(punches.values);
        let seeds: BTreeSet<u64> = fixed.iter().map(|stage| stage.scene.seed).collect();
        Ok(Outcome {
            values: all,
            seeds: seeds.into_iter().collect(),
            reports: punches.reports,
            best: setting,
            usable,
        })
    }

    fn fixed(&self) -> impl Iterator<Item = &Stage> {
        fixed(&self.grid, &self.others, &self.punch)
    }

    fn setup(&self, conditions: Option<Conditions>) -> Setup<'_> {
        Setup {
            settings: &self.physics,
            commit: &self.commit,
            conditions,
        }
    }

    /// The values of every setting over the grid scenes together, in the order of the grid.
    fn run_grid(&self) -> Result<Vec<Vec<Measure>>, DriveError> {
        let jobs: Vec<(&Setting, &Stage)> = self
            .settings
            .iter()
            .flat_map(|setting| self.grid.iter().map(move |stage| (setting, stage)))
            .collect();
        let totals = jobs
            .into_par_iter()
            .map(|(setting, stage)| self.search(&at_setting(stage, setting), None, None))
            .collect::<Result<Vec<_>, _>>()?;
        self.settings
            .iter()
            .zip(totals.chunks(self.grid.len()))
            .map(|(setting, scenes)| {
                values::of_totals(&sum(scenes.iter().cloned()), setting, None)
                    .map_err(|source| values::unmeasurable(&self.punch.scene, source))
            })
            .collect()
    }

    /// The values and reports of the punches at `setting`.
    fn run_punches(&self, setting: &Setting) -> Result<Punched, DriveError> {
        let judged = self
            .punches
            .par_iter()
            .map(|punch| punch.judge(&at_setting(&punch.stage, setting), &self.setup(None)))
            .collect::<Result<Vec<_>, _>>()?;
        let (totals, reports): (Vec<_>, Vec<_>) = judged
            .into_iter()
            .map(|Judged { totals, report }| (totals, report))
            .unzip();
        let scene = names::of_punches(&self.punch.scene.name);
        let measured = values::of_totals(&sum(totals), setting, Some(&scene))
            .map_err(|source| values::unmeasurable(&self.punch.scene, source))?;
        let peaks = values::of_clip_peak(self.clip_peak, &measured, setting, &scene, &self.part);
        Ok(Punched {
            values: measured.into_iter().chain(peaks).collect(),
            reports: reports.into_iter().flatten().collect(),
        })
    }

    /// The values of each of the `fixed` scenes at `setting`, recorded in the folder `recordings` if
    /// there is one.
    fn run_fixed(
        &self,
        fixed: &[&Stage],
        setting: &Setting,
        recordings: Option<&Path>,
    ) -> Result<Vec<Measure>, DriveError> {
        let point = Conditions::new(setting.conditions());
        let values = fixed
            .par_iter()
            .map(|&stage| {
                let path = recordings.map(|folder| folder.join(recording_name(stage)));
                let open = path.map(|path| {
                    move |header: &Header| -> Result<Box<dyn Recorder>, RecordError> {
                        Ok(Box::new(FileRecorder::create(&path, header)?))
                    }
                });
                let record = open.as_ref().map(|open| open as OpenRecorder<'_>);
                let totals =
                    self.search(&at_setting(stage, setting), Some(point.clone()), record)?;
                values::of_totals(&totals, setting, Some(&stage.scene.name))
                    .map_err(|source| values::unmeasurable(&stage.scene, source))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(values.into_iter().flatten().collect())
    }

    /// Runs `stage` and gives its totals with the strikes a search finds; the episode is dropped.
    fn search(
        &self,
        stage: &Stage,
        conditions: Option<Conditions>,
        record: Option<OpenRecorder<'_>>,
    ) -> Result<Totals, DriveError> {
        let played = episode::run(stage, &self.setup(conditions), record)?;
        Totals::of(&Input {
            episode: &played.episode,
            strikes: StrikeMode::Search,
            reference: played.reference.as_ref(),
        })
        .map_err(|source| values::unmeasurable(&stage.scene, source))
    }
}

/// What the punches gave together.
struct Punched {
    values: Vec<Measure>,
    reports: Vec<(String, Strikes)>,
}

/// The fixed scenes in the order of [`Plan::scenes`].
fn fixed<'a>(
    grid: &'a [Stage],
    others: &'a [Stage],
    punch: &'a Stage,
) -> impl Iterator<Item = &'a Stage> {
    grid.iter().chain(others).chain([punch])
}

/// Checks that `stage` has a helper to change, strikers that can be searched, and a world it can
/// start in. The settings of the grid need no check of their own: the plan holds only values that
/// are right in any scene.
fn check_stage(stage: &Stage, settings: &PhysicsSettings) -> Result<(), DriveError> {
    if stage.scene.helper.is_none() {
        return Err(DriveError::NoHelper {
            scene: stage.scene.name.clone(),
        });
    }
    check_strikers(&stage.body).map_err(|source| values::unmeasurable(&stage.scene, source))?;
    episode::set_up(stage, settings).map(drop)
}

/// `stage` with its helper at `setting`.
fn at_setting(stage: &Stage, setting: &Setting) -> Stage {
    let mut changed = stage.clone();
    changed.scene.helper = stage.scene.helper.map(|helper| setting.helper(&helper));
    changed
}

fn recording_name(stage: &Stage) -> String {
    format!("{}.episode.msgpack", stage.scene.name)
}

/// The totals of all episodes together, added in their order.
fn sum(totals: impl IntoIterator<Item = Totals>) -> Totals {
    totals
        .into_iter()
        .fold(Totals::default(), |all, one| all + one)
}

/// The error of a grid without a setting, which no valid plan has.
fn no_setting() -> DriveError {
    DriveError::Plan {
        problems: vec!["`grid`: has no setting".to_owned()],
    }
}
