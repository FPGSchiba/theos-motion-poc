//! `motion sweep`: runs the grid of helper settings, the punches and the fixed scenes, and writes
//! the results file of R1 (spec §5.6).
//!
//! The work is `motion_drive::sweep`; this adds the provenance, the checks of the files before the
//! first step, and the files. Recordings are written while the scenes run, so when the command
//! fails afterwards it removes those it made and the folder if it created it; the strike reports
//! and the results file are written together at the end, the results file last.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use clap::Args as ClapArgs;
use motion_drive::sweep::{Outcome, Plan, Sweep};
use motion_formats::results::{self, Physics, Question, Results};
use motion_formats::{FormatName, FormatVersion, strike};
use motion_provenance::Provenance;

use super::files::{self, NewFile};
use super::pgs::PgsIterations;

/// Arguments of `motion sweep`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The plan file, such as `scenes/r1.sweep.ron`.
    #[arg(long)]
    plan: PathBuf,
    /// The results file to write; it must not exist.
    #[arg(long)]
    out: PathBuf,
    /// The folder with the clips.
    #[arg(long, default_value = "data")]
    data: PathBuf,
    /// A folder for the episodes of the ten fixed scenes at the best setting; created when it is
    /// missing, and no recording in it may exist.
    #[arg(long)]
    recordings: Option<PathBuf>,
    /// A folder for one strike report per punch; created when it is missing.
    #[arg(long)]
    strikes: Option<PathBuf>,
    #[command(flatten)]
    pgs: PgsIterations,
}

/// Runs the sweep and writes its files.
///
/// # Errors
/// A plan, scene, body or clip that cannot be used, a file that exists already, an error of the
/// run, or a file that cannot be written. Everything that can be known is checked before the first
/// step.
pub fn run(args: Args) -> anyhow::Result<()> {
    let Args {
        plan,
        out,
        data,
        recordings,
        strikes,
        pgs,
    } = args;
    for folder in [&recordings, &strikes].into_iter().flatten() {
        files::check_folder(folder)?;
    }
    // Paths are compared as absolute paths, so that `./runs/x` and `runs/x` are one.
    let out = files::absolute(&out)?;
    let recordings = recordings.as_deref().map(files::absolute).transpose()?;
    let strikes = strikes.as_deref().map(files::absolute).transpose()?;
    // The folders that the command creates may hold the results file.
    let created: Vec<&Path> = [recordings.as_deref(), strikes.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    files::check_out(&out, &created)?;
    let provenance =
        motion_provenance::of_process().context("cannot tell where the run is from")?;
    let text = std::fs::read_to_string(&plan).with_context(|| {
        format!(
            "cannot read the plan {}; run from the root of the checkout",
            plan.display()
        )
    })?;
    let parsed =
        Plan::parse(&text).with_context(|| format!("the plan {} is not valid", plan.display()))?;
    let settings = pgs.settings();
    let sweep = Sweep::prepare(
        parsed,
        Path::new("."),
        &data,
        settings.clone(),
        provenance.commit.clone(),
    )
    .context("the sweep cannot be prepared")?;
    let recording_paths = in_folder(recordings.as_deref(), &sweep.recording_names());
    let report_paths = in_folder(strikes.as_deref(), &sweep.report_names());
    check_names(&out, &recording_paths, &report_paths)?;

    let made = Recordings::before(recordings.as_deref());
    let outcome = sweep
        .run(recordings.as_deref())
        .context("the sweep failed")
        .inspect_err(|_| made.remove(&recording_paths))?;
    log(&outcome);
    let written = texts(&out, strikes.as_deref(), provenance, settings, outcome).and_then(
        |(folders, files)| {
            let folders: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
            files::write_all(&folders, &files)
        },
    );
    written.inspect_err(|_| made.remove(&recording_paths))
}

/// `names` below `folder`; none without a folder.
fn in_folder(folder: Option<&Path>, names: &[String]) -> Vec<PathBuf> {
    folder.map_or_else(Vec::new, |folder| {
        names.iter().map(|name| folder.join(name)).collect()
    })
}

/// Refuses, before the first step, what would be overwritten or written twice.
fn check_names(out: &Path, recordings: &[PathBuf], reports: &[PathBuf]) -> anyhow::Result<()> {
    for path in recordings.iter().chain(reports) {
        if path == out {
            bail!("--out {} is also a file of this run", out.display());
        }
        if path.symlink_metadata().is_ok() {
            bail!("{} exists already: it is not overwritten", path.display());
        }
    }
    Ok(())
}

fn log(outcome: &Outcome) {
    tracing::info!(
        usable = outcome.usable,
        best = ?outcome.best,
        punches = outcome.reports.len(),
        "the sweep is done"
    );
}

/// The folders to create and the files to write, the reports first and the results file last.
fn texts(
    out: &Path,
    strikes: Option<&Path>,
    provenance: Provenance,
    settings: motion_formats::physics::PhysicsSettings,
    outcome: Outcome,
) -> anyhow::Result<(Vec<PathBuf>, Vec<NewFile>)> {
    let mut files = Vec::new();
    if let Some(folder) = strikes {
        for (name, report) in &outcome.reports {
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
        question: Some(Question::R1),
        command: provenance.command,
        commit: provenance.commit,
        dirty: provenance.dirty,
        machine: provenance.machine,
        physics: Physics::Rapier(settings),
        seeds: outcome.seeds,
        values: outcome.values,
    };
    let text = results::save(&results).context("the results are not valid")?;
    files.push(NewFile {
        path: out.to_path_buf(),
        text,
    });
    Ok((strikes.iter().map(|p| p.to_path_buf()).collect(), files))
}

/// What the recorders may create: the folders that were missing before the run.
struct Recordings {
    missing: Vec<PathBuf>,
}

impl Recordings {
    /// Notes which of `folder` and the folders above it do not exist yet.
    fn before(folder: Option<&Path>) -> Self {
        let mut missing: Vec<PathBuf> = folder
            .into_iter()
            .flat_map(Path::ancestors)
            .take_while(|path| !path.as_os_str().is_empty() && !path.exists())
            .map(Path::to_path_buf)
            .collect();
        missing.reverse();
        Self { missing }
    }

    /// Removes the `files` that exist (none did before the run) and the folders that were made.
    fn remove(&self, files: &[PathBuf]) {
        for file in files.iter().filter(|file| file.exists()) {
            if let Err(error) = std::fs::remove_file(file) {
                tracing::warn!("cannot remove {}: {error}", file.display());
            }
        }
        // `remove_dir` refuses a folder with content, so nothing that was there is lost.
        for folder in self.missing.iter().rev().filter(|folder| folder.exists()) {
            if let Err(error) = std::fs::remove_dir(folder) {
                tracing::warn!("cannot remove {}: {error}", folder.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    // The late failure of a run (a write that fails after the recorders ran) cannot be made the
    // same way on every system, so the clean-up it runs is tested on its own.
    #[test]
    fn the_cleanup_removes_the_files_and_the_folders_that_the_run_made() -> TestResult {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("runs").join("rec");
        let made = Recordings::before(Some(&folder));
        std::fs::create_dir_all(&folder)?;
        let file = folder.join("flat.episode.msgpack");
        std::fs::write(&file, "x")?;
        made.remove(&[file]);
        assert!(!root.path().join("runs").exists());
        Ok(())
    }

    #[test]
    fn the_cleanup_keeps_a_folder_that_was_there_and_what_is_in_it() -> TestResult {
        let root = tempfile::tempdir()?;
        let runs = root.path().join("runs");
        std::fs::create_dir(&runs)?;
        std::fs::write(runs.join("old.json"), "old")?;
        let folder = runs.join("rec");
        let made = Recordings::before(Some(&folder));
        std::fs::create_dir(&folder)?;
        let file = folder.join("flat.episode.msgpack");
        std::fs::write(&file, "x")?;
        made.remove(&[file]);
        assert!(!folder.exists());
        assert_eq!(std::fs::read_to_string(runs.join("old.json"))?, "old");
        Ok(())
    }
}
