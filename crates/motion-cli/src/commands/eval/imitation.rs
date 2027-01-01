//! `motion eval imitation`: plays a trained checkpoint and P08's best setting on the same scenes
//! and writes the results file of R3 (spec §5.8).
//!
//! The run folder gives the settings, the checkpoint and the training values (`eval/run_folder.rs`,
//! `eval/checkpoints.rs`); the results of R1 and the sweep plan give the best setting and the fixed
//! scenes (`eval/tracked.rs`, `imitation/scenes.rs`); the episodes are played in parallel
//! (`imitation/play.rs`) and summed up in groups (`imitation/values.rs`). Everything is read and
//! checked before the first step. Recordings are written while the episodes run, so when the command
//! fails afterwards it removes those it made; the results file is written last.

mod play;
mod scenes;
mod values;

use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::Args as ClapArgs;
use motion_formats::results::Question;
use motion_provenance::Provenance;
use motion_tasks::imitation::Task;
use motion_tasks::imitation::files::Files;
use motion_tasks::imitation::settings::Settings;

use super::results_text;
use super::tracked::{Chosen, Target, best_of_r1, outputs, recordings};
use play::{Played, Player};
use scenes::{Groups, Job, Scenes};

/// The name of the task, as `config.toml` of a run has it.
const TASK: &str = "imitation";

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
    let Prepared { player, jobs, .. } = &prepared;
    player.play_and_write(
        &prepared.target,
        prepared.chosen.folder.checkpoint.0,
        jobs.len(),
        args.threads,
        |threads| player.play_all(jobs, threads),
        |played| prepared.text(played),
    )
}

/// An evaluation that is ready to run: everything is read and checked.
struct Prepared {
    target: Target,
    /// The run folder as given with `--run`.
    run: String,
    provenance: Provenance,
    chosen: Chosen<Settings>,
    /// `best_helper_share` of the results of R1.
    r1_helper_share: f64,
    jobs: Vec<Job>,
    groups: Groups,
    seeds: Vec<u64>,
    player: Player,
}

impl Prepared {
    fn of(args: &Args) -> anyhow::Result<Self> {
        let mut outputs = outputs(&args.out, args.record.as_deref())?;
        let provenance =
            motion_provenance::of_process().context("cannot tell where the run is from")?;
        let read = Settings::from_training_config;
        let chosen = Chosen::of(&args.run, TASK, args.checkpoint, read)?;
        let settings = &chosen.folder.settings;
        let root = Path::new("");
        let files = Files::load(settings, root).context("cannot use the files of the run")?;
        let physics = motion_sim::settings::standard();
        let (plan, best) = best_of_r1(&args.r1, &physics)?;
        let scenes = Scenes::load(&plan, root, settings, &files, physics.steps_per_second)
            .context("cannot use the scenes")?;
        let fixed = scenes.fixed.iter().map(|stage| stage.scene.name.as_str());
        let recordings = recordings(&mut outputs, fixed)?;
        let run = args.run.to_string_lossy().into_owned();
        let header = chosen.header(&run, &provenance.commit);
        let task =
            |level| Task::new(settings.clone(), level, files).context("cannot build the task");
        let player = Player::of(&chosen, &settings.levels, task, physics, header, recordings)?;
        let jobs = scenes.jobs(player.level.helper(&settings.helper), &best.setting);
        player.check(&jobs)?;
        Ok(Self {
            target: Target::of(outputs),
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
