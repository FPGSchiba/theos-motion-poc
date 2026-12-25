//! `motion measure`: measures recorded episodes, or episodes it simulates itself, and writes a
//! results file.
//!
//! The work is `motion_metrics::measure::run`; this supplies the poses of the clips
//! (`motion_drive::episode::reference`) and, without `--episodes`, the simulated episodes, and adds
//! the provenance, the log lines and the files. All texts are made before the first file is
//! written, the results file is written last, and a failing write leaves nothing of this run
//! behind.

use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::Args as ClapArgs;
use motion_drive::Stage;
use motion_drive::episode::{self, Setup};
use motion_formats::episode::Header;
use motion_formats::results::{self, Physics, Results};
use motion_formats::scene::Scene;
use motion_formats::{FormatName, FormatVersion, strike};
use motion_metrics::measure::{self, Episodes, Measurement, Note, Request, SourceError};
use motion_metrics::{Episode, Reference};
use motion_provenance::Provenance;

use super::files::{self, NewFile};
use super::outputs::{Output, Outputs};

/// Arguments of `motion measure`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// Scene files, and folders that stand for every `*.scene.ron` in them.
    #[arg(required = true)]
    scenes: Vec<PathBuf>,
    /// The folder with the recorded episodes (`*.episode.msgpack`). Without it, every scene is
    /// simulated once with the standard physics settings and its own helper, if it has one. The
    /// commit is that of this program and there are no conditions. The bodies are read relative to
    /// the current folder, so run the command from the root of the repository.
    #[arg(long)]
    episodes: Option<PathBuf>,
    /// The folder with the clips, to compare the episodes of scenes with clips with.
    #[arg(long, default_value = "data")]
    data: PathBuf,
    /// The results file to write; it must not exist.
    #[arg(long)]
    out: PathBuf,
    /// A folder for one strike report per episode; created when it is missing.
    #[arg(long)]
    strikes: Option<PathBuf>,
}

/// Runs the command.
///
/// # Errors
/// An existing output file, an error of the measurement, or a file that cannot be written.
pub fn run(args: Args) -> anyhow::Result<()> {
    let Args {
        scenes,
        episodes,
        data,
        out,
        strikes,
    } = args;
    let out = Output::new("--out", &out)?;
    let strikes = strikes.map(|p| Output::new("--strikes", &p)).transpose()?;
    let outputs = Outputs {
        files: vec![out.clone()],
        folders: strikes.iter().cloned().collect(),
    };
    outputs.check()?;
    let provenance = motion_provenance::of_process().context("cannot read the provenance")?;
    let reference = |header: &Header| -> Result<Option<Reference>, SourceError> {
        Ok(episode::reference(header, &data)?)
    };
    let play = |scene: &Scene| simulate(scene, &data, &provenance.commit);
    let request = Request {
        scenes: &scenes,
        episodes: episodes
            .as_deref()
            .map_or(Episodes::Played(&play), Episodes::Folder),
        reference: &reference,
        commit: &provenance.commit,
        reports: strikes.is_some(),
    };
    let measurement = measure::run(&request)?;
    for note in &measurement.notes {
        log(note);
    }
    // The names of the reports are known only now.
    let reports = reports(strikes.as_ref(), &measurement)?;
    Outputs {
        files: [outputs.files.as_slice(), &reports].concat(),
        ..outputs
    }
    .check()?;
    let files = texts(&out, &reports, provenance, measurement)?;
    let folders: Vec<&Path> = strikes.iter().map(|s| s.path.as_path()).collect();
    files::write_all(&folders, &files)
}

/// The files of the strike reports, in their order; none without a folder.
fn reports(strikes: Option<&Output>, measurement: &Measurement) -> anyhow::Result<Vec<Output>> {
    let Some(folder) = strikes else {
        return Ok(Vec::new());
    };
    let names = measurement.reports.iter().map(|(name, _)| name);
    names.map(|name| folder.file("a report", name)).collect()
}

/// The episode of `scene` run once with the standard settings, as a program of this commit.
fn simulate(scene: &Scene, data: &Path, commit: &str) -> Result<Episode, SourceError> {
    let stage = Stage::of_scene(scene.clone(), Path::new("."), data)?;
    let settings = motion_sim::settings::standard();
    let setup = Setup {
        settings: &settings,
        commit,
        conditions: None,
    };
    Ok(episode::run(&stage, &setup, None)?.episode)
}

fn log(note: &Note) {
    match note {
        Note::EpisodeSkipped { .. } => tracing::info!("{note}"),
        Note::StrikesSkipped { .. } => tracing::warn!("{note}"),
    }
}

/// The files to write, the results file last.
fn texts(
    out: &Output,
    reports: &[Output],
    provenance: Provenance,
    measurement: Measurement,
) -> anyhow::Result<Vec<NewFile>> {
    let mut files = Vec::new();
    for (output, (name, report)) in reports.iter().zip(&measurement.reports) {
        files.push(NewFile {
            path: output.path.clone(),
            text: strike::save(report).with_context(|| format!("report {name}"))?,
        });
    }
    let results = Results {
        format: FormatName::default(),
        version: FormatVersion::default(),
        question: None,
        command: provenance.command,
        commit: provenance.commit,
        dirty: provenance.dirty,
        machine: provenance.machine,
        physics: Physics::Rapier(measurement.physics),
        seeds: measurement.seeds,
        values: measurement.values,
    };
    let text = results::save(&results).context("the results are not valid")?;
    files.push(NewFile {
        path: out.path.clone(),
        text,
    });
    Ok(files)
}
