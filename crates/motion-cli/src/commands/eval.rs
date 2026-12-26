//! `motion eval <task>`: plays a trained checkpoint on its task in Rust and writes the results file
//! of R2 (spec §5.9).
//!
//! The run folder gives the settings, the checkpoint and the training throughput
//! (`eval/run_folder.rs`); the episodes are played in parallel (`eval/play.rs`); the values are
//! those of the spec's table (`eval/values.rs`). Recordings are written while the episodes run, so
//! when the command fails afterwards it removes those it made, as `sweep` does; the results file is
//! written last.

mod play;
mod run_folder;
mod values;

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, bail};
use clap::Args as ClapArgs;
use motion_env::{Environment, episode_seed};
use motion_formats::body::{self, Body};
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::{self, Measure, Physics, Question, Results};
use motion_formats::{FormatName, FormatVersion};
use motion_policy::{Policy, World};
use motion_provenance::Provenance;
use motion_tasks::standing::Standing;

use super::files::{self, NewFile};
use super::outputs::{Output, Outputs};
use super::recordings::{Recordings, all_or_nothing};
use play::HeaderParts;

/// The tasks `motion eval` can play.
pub const TASKS: &[&str] = &["standing"];

/// The arguments of `motion eval`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The task to evaluate, for example `standing`.
    task: String,
    /// The run folder of the trainer, such as `runs/standing`.
    #[arg(long)]
    run: PathBuf,
    /// The iteration of the checkpoint to play; the newest when it is not given.
    #[arg(long)]
    checkpoint: Option<u64>,
    /// The number of episodes.
    #[arg(long, default_value_t = 100)]
    episodes: u32,
    /// The length of an episode in seconds; a whole number of physics steps.
    #[arg(long, default_value_t = 30.0)]
    seconds: f64,
    /// The seed of the episodes: episode `i` has `episode_seed(seed, 0, i)`.
    #[arg(long, default_value_t = 9000)]
    seed: u64,
    /// The threads the episodes run on, at least 1; one per logical processor when it is not
    /// given.
    #[arg(long)]
    threads: Option<std::num::NonZeroUsize>,
    /// A folder for one episode file per episode; created when it is missing, and no recording in
    /// it may exist.
    #[arg(long)]
    record: Option<PathBuf>,
    /// The results file to write; it must not exist.
    #[arg(long)]
    out: PathBuf,
}

/// Plays the checkpoint and writes the results file, and the episodes with `--record`.
///
/// Run it from the root of the repository: the body file of the run's settings is relative to the
/// current folder.
///
/// # Errors
/// An unknown task, a run folder or checkpoint that cannot be used (another layout or other physics
/// settings among them), a file that exists already, an episode that fails, or a file that cannot
/// be written. Everything that can be known is checked before the first episode.
pub fn run(args: &Args) -> anyhow::Result<()> {
    check_task(&args.task)?;
    let planned = Planned::of(args)?;
    let provenance =
        motion_provenance::of_process().context("cannot tell where the run is from")?;
    let folder = run_folder::read(&args.run, args.checkpoint, &args.task)?;
    let mut settings = folder.settings.clone();
    settings.episode_seconds = args.seconds;
    let base = read_body(&settings.body)?;
    let env = Standing::new(settings.clone(), base.clone()).context("cannot build the task")?;
    let physics = motion_sim::settings::standard();
    let (iteration, checkpoint) = &folder.checkpoint;
    let policy = Policy::load(checkpoint, env.layout(), World::Rapier(&physics))
        .with_context(|| format!("cannot load the checkpoint {}", checkpoint.display()))?;
    let seeds: Vec<u64> = (0..u64::from(args.episodes))
        .map(|i| episode_seed(args.seed, 0, i))
        .collect();
    let threads = args
        .threads
        .map_or_else(motion_env::default_threads, std::num::NonZeroUsize::get);
    let run_text = args.run.to_string_lossy().into_owned();
    let parts = HeaderParts {
        controller: format!("policy {run_text}/{iteration}"),
        commit: provenance.commit.clone(),
    };
    tracing::info!(
        threads,
        checkpoint = iteration,
        "playing {} episodes",
        seeds.len()
    );
    let record = planned.record.as_ref().map(|folder| folder.path.as_path());
    let play = || play::play_all(&policy, &settings, &base, &seeds, threads, record, &parts);
    let write = |(played, wall): (Vec<play::Played>, Duration)| {
        let context = values::Context {
            task: &args.task,
            run: &run_text,
            folder: &folder,
            steps_per_second: physics.steps_per_second,
            threads,
            wall,
        };
        let values = values::measures(&played, &context);
        let text = results_text(provenance.clone(), physics.clone(), seeds.clone(), values)?;
        let path = planned.out.path.clone();
        files::write_all(&[], &[NewFile { path, text }])
    };
    all_or_nothing(&Recordings::before(record), &planned.episodes, play, write)
}

/// Refuses a task `motion eval` cannot play, naming those it can.
fn check_task(task: &str) -> anyhow::Result<()> {
    if TASKS.contains(&task) {
        return Ok(());
    }
    bail!(
        "unknown task {task:?}; the known tasks are: {}",
        TASKS.join(", ")
    )
}

/// What the command will write, checked before anything runs.
struct Planned {
    out: Output,
    record: Option<Output>,
    /// The episode files in `record`, in seed order; none without it.
    episodes: Vec<PathBuf>,
}

impl Planned {
    fn of(args: &Args) -> anyhow::Result<Self> {
        let out = Output::new("--out", &args.out)?;
        let record = args
            .record
            .as_ref()
            .map(|p| Output::new("--record", p))
            .transpose()?;
        let count = usize::try_from(args.episodes).context("too many episodes")?;
        let episodes = match &record {
            Some(folder) => (0..count)
                .map(|index| folder.file("a recording", &play::recording_name(index)))
                .collect::<anyhow::Result<Vec<_>>>()?,
            None => Vec::new(),
        };
        Outputs {
            files: [std::slice::from_ref(&out), &episodes].concat(),
            folders: record.iter().cloned().collect(),
        }
        .check()?;
        let episodes = episodes.into_iter().map(|file| file.path).collect();
        Ok(Self {
            out,
            record,
            episodes,
        })
    }
}

/// The text of the results file of R2.
fn results_text(
    provenance: Provenance,
    physics: PhysicsSettings,
    seeds: Vec<u64>,
    values: Vec<Measure>,
) -> anyhow::Result<String> {
    let results = Results {
        format: FormatName::default(),
        version: FormatVersion::default(),
        question: Some(Question::R2),
        command: provenance.command,
        commit: provenance.commit,
        dirty: provenance.dirty,
        machine: provenance.machine,
        physics: Physics::Rapier(physics),
        seeds,
        values,
    };
    results::save(&results).context("the results are not valid")
}

/// Reads the body file `path`, relative to the current folder.
fn read_body(path: &str) -> anyhow::Result<Body> {
    let path = Path::new(path);
    let text = std::fs::read_to_string(path).with_context(|| {
        format!(
            "cannot read the body {}; run from the root of the checkout",
            path.display()
        )
    })?;
    body::load(&text).with_context(|| format!("the body {} is not valid", path.display()))
}
