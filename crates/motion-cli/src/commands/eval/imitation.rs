//! `motion eval imitation`: plays a trained checkpoint and P08's best setting on the same scenes
//! and writes the results file of R3 (spec §5.8).
//!
//! The run folder gives the settings, the checkpoint and the training values (`eval/run_folder.rs`,
//! `eval/checkpoints.rs`); the results of R1 and the sweep plan give the best setting and the fixed
//! scenes (`imitation/scenes.rs`); the episodes are played in parallel (`imitation/play.rs`) and
//! summed up in groups (`imitation/values.rs`). Everything is read and checked before the first
//! step. Recordings are written while the episodes run, so when the command fails afterwards it
//! removes those it made; the results file is written last.

mod play;
mod scenes;
mod values;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, bail, ensure};
use clap::Args as ClapArgs;
use motion_drive::sweep::{BestOfResults, Plan, best_of_results};
use motion_env::Environment;
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::{self, Physics, Question};
use motion_policy::{Policy, World};
use motion_provenance::Provenance;
use motion_tasks::imitation::files::Files;
use motion_tasks::imitation::settings::Settings;
use motion_tasks::imitation::{Imitation, Task};

use super::checkpoints::{Rule, Segment, newest_passed_or_named};
use super::results_text;
use super::run_folder::{self, RunFolder};
use crate::commands::files::{self, NewFile};
use crate::commands::outputs::{Output, Outputs};
use crate::commands::recordings::{Recordings, all_or_nothing};
use play::{HeaderParts, Played, Player};
use scenes::{Groups, Job, Scenes};

/// The name of the task, as `config.toml` of a run has it.
const TASK: &str = "imitation";
/// The plan of R1: its scenes are the fixed ones of R3, its grid holds the best setting. No option,
/// so that nobody can pick other scenes.
const PLAN: &str = "scenes/r1.sweep.ron";

/// The arguments of `motion eval imitation`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The run folder of the trainer, such as `runs/imitation`.
    #[arg(long)]
    run: PathBuf,
    /// The iteration of the checkpoint to play; the newest whose level was passed when it is not
    /// given.
    #[arg(long)]
    checkpoint: Option<u64>,
    /// The results file of R1, which has the best setting without learning.
    #[arg(long, default_value = "docs/results/r1.json")]
    r1: PathBuf,
    /// The threads the episodes run on, at least 1; one per logical processor when it is not
    /// given.
    #[arg(long)]
    threads: Option<std::num::NonZeroUsize>,
    /// A folder for the policy's episodes of the ten fixed scenes; created when it is missing, and
    /// no recording in it may exist.
    #[arg(long)]
    record: Option<PathBuf>,
    /// The results file to write; it must not exist.
    #[arg(long)]
    out: PathBuf,
}

/// Plays the checkpoint and the best setting of R1, and writes the results file, and the episodes
/// with `--record`.
///
/// Run it from the root of the repository: the body and data folder of the run's settings, the plan
/// and its scenes are relative to the current folder.
///
/// # Errors
/// A run folder, checkpoint, results of R1, scene, body or clip that cannot be used, a file that
/// exists already, an episode that fails, or a file that cannot be written. Everything that can be
/// known is checked before the first step.
pub fn run(args: &Args) -> anyhow::Result<()> {
    let prepared = Prepared::of(args)?;
    let threads = args
        .threads
        .map_or_else(motion_env::default_threads, std::num::NonZeroUsize::get);
    let recordings: Vec<PathBuf> = prepared.player.recordings.values().cloned().collect();
    tracing::info!(
        threads,
        checkpoint = prepared.chosen.folder.checkpoint.0,
        level = prepared.chosen.segment.level,
        "playing {} episodes",
        prepared.jobs.len()
    );
    let play = || prepared.player.play_all(&prepared.jobs, threads);
    let write = |played: Vec<Played>| {
        let text = prepared.text(&played)?;
        let path = prepared.out.clone();
        files::write_all(&[], &[NewFile { path, text }])
    };
    let made = Recordings::before(prepared.record.as_deref());
    all_or_nothing(&made, &recordings, play, write)
}

/// An evaluation that is ready to run: everything is read and checked.
struct Prepared {
    out: PathBuf,
    /// The folder of the recordings.
    record: Option<PathBuf>,
    /// The run folder as given with `--run`.
    run: String,
    provenance: Provenance,
    chosen: Chosen,
    /// `best_helper_share` of the results of R1.
    r1_helper_share: f64,
    jobs: Vec<Job>,
    groups: Groups,
    seeds: Vec<u64>,
    player: Player,
}

/// What `args` say the command will write, checked as far as it is known: the names of the
/// recordings come from the scenes.
fn outputs(args: &Args) -> anyhow::Result<Outputs> {
    let record = args.record.as_ref();
    let record = record.map(|p| Output::new("--record", p)).transpose()?;
    let outputs = Outputs {
        files: vec![Output::new("--out", &args.out)?],
        folders: record.into_iter().collect(),
    };
    outputs.check()?;
    Ok(outputs)
}

impl Prepared {
    fn of(args: &Args) -> anyhow::Result<Self> {
        let mut outputs = outputs(args)?;
        let provenance =
            motion_provenance::of_process().context("cannot tell where the run is from")?;
        let chosen = Chosen::of(args)?;
        let settings = &chosen.folder.settings;
        let root = Path::new("");
        let files = Files::load(settings, root).context("cannot use the files of the run")?;
        let physics = motion_sim::settings::standard();
        let (plan, best) = best_of_r1(&args.r1, &physics)?;
        let scenes = Scenes::load(&plan, root, settings, &files, physics.steps_per_second)
            .context("cannot use the scenes")?;
        let recordings = recordings(&mut outputs, &scenes)?;
        let run = args.run.to_string_lossy().into_owned();
        let header = HeaderParts {
            controller: format!("policy {run}/{}", chosen.folder.checkpoint.0),
            commit: provenance.commit.clone(),
        };
        let player = player(&chosen, files, physics, header, recordings)?;
        let jobs = scenes.jobs(player.level.helper(&settings.helper), &best.setting);
        player.check(&jobs[..scenes.fixed.len()])?;
        Ok(Self {
            out: outputs.files.swap_remove(0).path,
            record: outputs.folders.pop().map(|folder| folder.path),
            run,
            provenance,
            chosen,
            r1_helper_share: best.helper_share,
            jobs,
            seeds: scenes.seeds(),
            groups: scenes.groups,
            player,
        })
    }

    /// The text of the results file.
    fn text(&self, played: &[Played]) -> anyhow::Result<String> {
        let context = values::Context {
            task: TASK,
            run: &self.run,
            folder: &self.chosen.folder,
            segment: &self.chosen.segment,
            rule: self.chosen.rule,
            helper_factor: self.player.level.helper_factor,
            r1_helper_share: self.r1_helper_share,
        };
        let values = values::measures(played, &self.groups, &context)?;
        results_text(
            Question::R3,
            self.provenance.clone(),
            self.player.physics.clone(),
            self.seeds.clone(),
            values,
        )
    }
}

/// The run folder, and how its checkpoint was chosen and did.
struct Chosen {
    folder: RunFolder<Settings>,
    segment: Segment,
    rule: Rule,
}

impl Chosen {
    /// Reads the run folder and warns when the level of the checkpoint was not passed.
    fn of(args: &Args) -> anyhow::Result<Self> {
        let mut how = None;
        let settings = Settings::from_training_config;
        let folder = run_folder::read(&args.run, TASK, settings, |at, found| {
            let (iteration, path, segment, rule) =
                newest_passed_or_named(at, found, args.checkpoint)?;
            how = Some((segment, rule));
            Ok((iteration, path))
        })?;
        let (segment, rule) = how.context("no checkpoint was chosen")?;
        if !segment.passed {
            tracing::warn!(
                "the level {} of checkpoint {} was not passed ({}): the policy is judged with help \
                 it has not been shown to manage",
                segment.level,
                folder.checkpoint.0,
                rule.text()
            );
        }
        Ok(Self {
            folder,
            segment,
            rule,
        })
    }
}

/// The plan of R1 and the best setting that follows from the results in `path`, which must have
/// been measured in a world with the settings `physics`.
fn best_of_r1(path: &Path, physics: &PhysicsSettings) -> anyhow::Result<(Plan, BestOfResults)> {
    let read = |path: &Path| {
        std::fs::read_to_string(path).with_context(|| {
            format!(
                "cannot read {}; run from the root of the checkout",
                path.display()
            )
        })
    };
    let results = results::load(&read(path)?)
        .with_context(|| format!("the results of R1 in {} are not valid", path.display()))?;
    let Physics::Rapier(measured) = &results.physics else {
        bail!("the results of R1 in {} used no physics", path.display());
    };
    let differences = measured.differences(physics);
    ensure!(
        differences.is_empty(),
        "the results of R1 in {} have other physics settings: {differences:?}",
        path.display()
    );
    let plan = Plan::parse(&read(Path::new(PLAN))?)
        .with_context(|| format!("the plan {PLAN} is not valid"))?;
    let best = best_of_results(&results, &plan).with_context(|| {
        format!(
            "cannot take the best setting from {} and {PLAN}",
            path.display()
        )
    })?;
    Ok((plan, best))
}

/// The files of the policy's episodes of the fixed scenes, by scene; none without `--record`. They
/// are added to `outputs`, which is checked again.
fn recordings(outputs: &mut Outputs, scenes: &Scenes) -> anyhow::Result<BTreeMap<String, PathBuf>> {
    let mut paths = BTreeMap::new();
    if let Some(folder) = outputs.folders.first() {
        for stage in &scenes.fixed {
            let name = &stage.scene.name;
            let file = folder.file("a recording", &format!("{name}.episode.msgpack"))?;
            paths.insert(name.clone(), file.path.clone());
            outputs.files.push(file);
        }
    }
    outputs.check()?;
    Ok(paths)
}

/// The policy of the `chosen` checkpoint with the task of its level, for worlds with `physics`.
fn player(
    chosen: &Chosen,
    files: Files,
    physics: PhysicsSettings,
    header: HeaderParts,
    recordings: BTreeMap<String, PathBuf>,
) -> anyhow::Result<Player> {
    let settings = &chosen.folder.settings;
    let number = chosen.segment.level;
    // Refuses a level that is not in the list, which starts at 1.
    let task = Task::new(settings.clone(), number, files).context("cannot build the task")?;
    let level = *settings.levels.get(number - 1).context("no such level")?;
    let task = Arc::new(task);
    let env = Imitation::new(Arc::clone(&task)).context("cannot build the task")?;
    let checkpoint = &chosen.folder.checkpoint.1;
    let policy = Policy::load(checkpoint, env.layout(), World::Rapier(&physics))
        .with_context(|| format!("cannot load the checkpoint {}", checkpoint.display()))?;
    Ok(Player {
        task,
        policy,
        level_number: number,
        level,
        physics,
        header,
        recordings,
    })
}
