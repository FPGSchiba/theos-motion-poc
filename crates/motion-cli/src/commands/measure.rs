//! `motion measure`: measures recorded episodes, or episodes it simulates itself, and writes a
//! results file.
//!
//! The work is `motion_metrics::measure::run`; this supplies the poses of the clips
//! (`motion_drive::episode::reference`) and, without `--episodes`, the simulated episodes, and adds
//! the provenance, the log lines and the files. All texts are made before the first file is
//! written, the results file is written last, and a failing write leaves nothing of this run
//! behind.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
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
    // Paths are compared as absolute paths, so that `./x/o.json` and `x/o.json` are one.
    let out = files::absolute(&out)?;
    let strikes = strikes.as_deref().map(files::absolute).transpose()?;
    // The reports are checked when their names are known, before the first write.
    files::check_out(&out, strikes.as_deref().as_slice())?;
    if let Some(folder) = &strikes {
        files::check_folder(folder)?;
    }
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
    let (folders, files) = texts(&out, strikes.as_deref(), provenance, measurement)?;
    let folders: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
    files::write_all(&folders, &files)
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

/// The folders to create and the files to write, the results file last.
fn texts(
    out: &Path,
    strikes: Option<&Path>,
    provenance: Provenance,
    measurement: Measurement,
) -> anyhow::Result<(Vec<PathBuf>, Vec<NewFile>)> {
    let mut files = Vec::new();
    if let Some(folder) = strikes {
        for (name, report) in &measurement.reports {
            let text = strike::save(report).with_context(|| format!("report {name}"))?;
            files.push(NewFile {
                path: folder.join(name),
                text,
            });
        }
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
    if files.iter().any(|file| file.path == out) {
        bail!("--out {} is also a report of this run", out.display());
    }
    let text = results::save(&results).context("the results are not valid")?;
    files.push(NewFile {
        path: out.to_path_buf(),
        text,
    });
    Ok((strikes.iter().map(|p| p.to_path_buf()).collect(), files))
}
