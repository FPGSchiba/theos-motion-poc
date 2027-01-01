//! `motion eval strike`: plays a trained checkpoint and P08's best setting on the same 100 strikes and
//! writes the results file of R4 (P12 spec, §5.8).
//!
//! The run folder gives the settings, the checkpoint and the training values (`eval/run_folder.rs`,
//! `eval/checkpoints.rs`); the results of R1 give the best setting (`eval/tracked.rs`). The strikes are
//! constants of the task and no option. They are played in parallel (`strike/play.rs`) and summed up
//! per controller (`strike/values.rs`). Everything is read and checked before the first step.
//! Recordings are written while the episodes run, so when the command fails afterwards it removes
//! those it made; the results file is written last.

mod play;
mod values;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use clap::Args as ClapArgs;
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::Question;
use motion_metrics::check_strikers;
use motion_provenance::Provenance;
use motion_tasks::strike::files::Files;
use motion_tasks::strike::settings::Settings;
use motion_tasks::strike::{StrikeEnv, Task};

use super::play::HeaderParts;
use super::results_text;
use super::tracked::{Checkpoint, Chosen, best_of_r1, outputs, policy_of, recordings};
use crate::commands::files::{self, NewFile};
use crate::commands::recordings::{Recordings, all_or_nothing};
use play::{Asked, Job, Played, Player};

/// The name of the task, as `config.toml` of a run has it.
const TASK: &str = "strike";

/// The arguments of `motion eval strike`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The run folder of the trainer, such as `runs/strike`.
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
    /// A folder for the policy's 100 episodes; created when it is missing, and no recording in it
    /// may exist.
    #[arg(long)]
    record: Option<PathBuf>,
    /// The results file to write; it must not exist.
    #[arg(long)]
    out: PathBuf,
}

/// Plays the checkpoint and the best setting of R1, and writes the results file, and the episodes
/// with `--record`.
///
/// Run it from the root of the repository: the body and data folder of the run's settings and the
/// plan of R1 are relative to the current folder.
///
/// # Errors
/// A run folder, checkpoint, results of R1, body or clip that cannot be used, a file that exists
/// already, an episode that fails, or a file that cannot be written. Everything that can be known is
/// checked before the first step.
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
    chosen: Chosen<Settings>,
    /// The seeds of the strikes, sorted.
    seeds: Vec<u64>,
    jobs: Vec<Job>,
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
        check_strikers(&files.body).context("the body of the run cannot be measured")?;
        let physics = motion_sim::settings::standard();
        let (_, best) = best_of_r1(&args.r1, &physics)?;
        let strikes =
            play::strikes(settings, &files, &physics).context("cannot make the strikes")?;
        let recordings = recordings(&mut outputs, strikes.iter().map(Asked::name))?;
        let run = args.run.to_string_lossy().into_owned();
        let header = HeaderParts {
            controller: format!("policy {run}/{}", chosen.folder.checkpoint.0),
            commit: provenance.commit.clone(),
        };
        let no_learning = best.setting.helper(&settings.helper);
        let player = player(&chosen, files, physics, header, recordings)?;
        let jobs = play::jobs(&strikes, player.task.helper(), no_learning);
        player.check(&jobs)?;
        Ok(Self {
            out: outputs.files.swap_remove(0).path,
            record: outputs.folders.pop().map(|folder| folder.path),
            run,
            provenance,
            chosen,
            seeds: play::seeds(&strikes),
            jobs,
            player,
        })
    }

    /// The text of the results file.
    fn text(&self, played: &[Played]) -> anyhow::Result<String> {
        let physics = &self.player.physics;
        let checkpoint = Checkpoint {
            task: TASK,
            run: &self.run,
            folder: &self.chosen.folder,
            segment: &self.chosen.segment,
            rule: self.chosen.rule,
            helper_factor: self.player.level.helper_factor,
        };
        let values = values::measures(played, physics.steps_per_second, &checkpoint)?;
        results_text(
            Question::R4,
            self.provenance.clone(),
            physics.clone(),
            self.seeds.clone(),
            values,
        )
    }
}

/// The policy of the `chosen` checkpoint with the task of its level, for worlds with `physics`.
fn player(
    chosen: &Chosen<Settings>,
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
    let env = StrikeEnv::new(Arc::clone(&task)).context("cannot build the task")?;
    let policy = policy_of(&chosen.folder.checkpoint.1, &env, &physics)?;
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
