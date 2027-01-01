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

use std::path::{Path, PathBuf};

use anyhow::{Context, ensure};
use clap::Args as ClapArgs;
use motion_drive::sweep::Plan;
use motion_formats::body::Body;
use motion_formats::results::Question;
use motion_formats::scene;
use motion_metrics::check_strikers;
use motion_provenance::Provenance;
use motion_tasks::strike::Task;
use motion_tasks::strike::files::Files;
use motion_tasks::strike::settings::Settings;

use super::tracked::{Checkpoint, Chosen, Target, best_of_r1, outputs, recordings};
use super::{read_body, results_text};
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
/// Run it from the root of the repository: the body and data folder of the run's settings, the plan
/// of R1 and its scenes are relative to the current folder.
///
/// # Errors
/// A run folder, checkpoint, results of R1, body or clip that cannot be used, a run with another body
/// than R1, a file that exists already, an episode that fails, or a file that cannot be written.
/// Everything that can be known is checked before the first step.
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
        let (plan, best) = best_of_r1(&args.r1, &physics)?;
        check_body_of_r1(&plan, settings, &files.body)?;
        let strikes =
            play::strikes(settings, &files, &physics).context("cannot make the strikes")?;
        let recordings = recordings(&mut outputs, strikes.iter().map(Asked::name))?;
        let run = args.run.to_string_lossy().into_owned();
        let header = chosen.header(&run, &provenance.commit);
        let task =
            |level| Task::new(settings.clone(), level, files).context("cannot build the task");
        let player = Player::of(&chosen, &settings.levels, task, physics, header, recordings)?;
        let no_learning = best.setting.helper(&settings.helper);
        let jobs = play::jobs(&strikes, player.task.helper(), no_learning);
        player.check(&jobs)?;
        Ok(Self {
            target: Target::of(outputs),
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

/// Refuses a run whose `body` is not the one the grid of R1 was measured on: the best setting of one
/// body says nothing about another.
fn check_body_of_r1(plan: &Plan, settings: &Settings, body: &Body) -> anyhow::Result<()> {
    for file in &plan.grid_scenes {
        let text = std::fs::read_to_string(file)
            .with_context(|| format!("cannot read the scene {file} of R1"))?;
        let scene =
            scene::load(&text).with_context(|| format!("the scene {file} of R1 is not valid"))?;
        ensure!(
            read_body(&scene.body)? == *body,
            "the scene {} of R1 has the body {}, which is not the one of the run, {}",
            scene.name,
            scene.body,
            settings.body
        );
    }
    Ok(())
}
