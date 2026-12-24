//! `motion measure`: measures recorded episodes and writes a results file.
//!
//! The work is `motion_metrics::measure::run`; this adds the provenance, the log lines and the
//! files. All texts are made before the first file is written, the results file is written last,
//! and a failing write leaves nothing of this run behind.

mod files;

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use clap::Args as ClapArgs;
use motion_formats::results::{self, Physics, Results};
use motion_formats::{FormatName, FormatVersion, strike};
use motion_metrics::measure::{self, Measurement, Note, Request};
use motion_provenance::Provenance;

use files::NewFile;

/// The ending of a file name of an episode, and of a report.
const EPISODE_ENDING: &str = ".episode.msgpack";

/// Arguments of `motion measure`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// Scene files, and folders that stand for every `*.scene.ron` in them.
    #[arg(required = true)]
    scenes: Vec<PathBuf>,
    /// The folder with the recorded episodes (`*.episode.msgpack`).
    #[arg(long)]
    episodes: PathBuf,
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
        out,
        strikes,
    } = args;
    refuse_existing(&episodes, &out, strikes.as_deref())?;
    let provenance = motion_provenance::of_process().context("cannot read the provenance")?;
    let request = Request {
        scenes: &scenes,
        episodes: &episodes,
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

fn log(note: &Note) {
    match note {
        Note::EpisodeSkipped { .. } => tracing::info!("{note}"),
        Note::StrikesSkipped { .. } | Note::NoReference => tracing::warn!("{note}"),
    }
}

/// Fails now for what would fail after a long run: an existing `--out`, a folder for it that is
/// missing, and an existing report for an episode of the folder.
fn refuse_existing(episodes: &Path, out: &Path, strikes: Option<&Path>) -> anyhow::Result<()> {
    if out.symlink_metadata().is_ok() {
        bail!("{} exists already: it is not overwritten", out.display());
    }
    let parent = out.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent.filter(|p| !p.is_dir()) {
        bail!(
            "cannot write {}: the folder {} does not exist",
            out.display(),
            parent.display()
        );
    }
    let Some(strikes) = strikes else {
        return Ok(());
    };
    let listing = std::fs::read_dir(episodes)
        .with_context(|| format!("cannot read {}", episodes.display()))?;
    for entry in listing {
        let name = entry?.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(EPISODE_ENDING) else {
            continue;
        };
        let report = strikes.join(report_name(stem));
        if report.symlink_metadata().is_ok() {
            bail!("{} exists already: it is not overwritten", report.display());
        }
    }
    Ok(())
}

fn report_name(stem: &str) -> String {
    format!("{stem}.strikes.json")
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
    let text = results::save(&results).context("the results are not valid")?;
    files.push(NewFile {
        path: out.to_path_buf(),
        text,
    });
    Ok((strikes.iter().map(|p| p.to_path_buf()).collect(), files))
}
