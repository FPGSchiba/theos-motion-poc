//! `motion sweep`: runs the grid of helper settings, the punches and the fixed scenes, and writes
//! the results file of R1 (spec §5.6).
//!
//! The work is `motion_drive::sweep`; this adds the provenance, the checks of the files before the
//! first step, and the files. Recordings are written while the scenes run, so when the command
//! fails afterwards it removes those it made and the folder if it created it; the strike reports
//! and the results file are written together at the end, the results file last.

use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::Args as ClapArgs;
use motion_drive::sweep::{Outcome, Plan, Sweep};
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::{self, Physics, Question, Results};
use motion_formats::{FormatName, FormatVersion, strike};
use motion_provenance::Provenance;

use super::files::{self, NewFile};
use super::outputs::{Output, Outputs};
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
    let out = Output::new("--out", &out)?;
    let recordings = recordings
        .map(|p| Output::new("--recordings", &p))
        .transpose()?;
    let strikes = strikes.map(|p| Output::new("--strikes", &p)).transpose()?;
    let provenance =
        motion_provenance::of_process().context("cannot tell where the run is from")?;
    let settings = pgs.settings();
    let sweep = prepare(&plan, &data, settings.clone(), provenance.commit.clone())?;
    let episodes = in_folder(recordings.as_ref(), "a recording", &sweep.recording_names())?;
    let reports = in_folder(strikes.as_ref(), "a report", &sweep.report_names())?;
    Outputs {
        files: [std::slice::from_ref(&out), &episodes, &reports].concat(),
        folders: recordings.iter().chain(&strikes).cloned().collect(),
    }
    .check()?;

    let recordings = recordings.as_ref().map(|folder| folder.path.as_path());
    let strikes = strikes.as_ref().map(|folder| folder.path.as_path());
    let episodes: Vec<PathBuf> = episodes.into_iter().map(|file| file.path).collect();
    let run = || sweep.run(recordings).context("the sweep failed");
    let write = |outcome| {
        log(&outcome);
        let files = texts(&out.path, strikes, provenance, settings, outcome)?;
        files::write_all(strikes.as_slice(), &files)
    };
    all_or_nothing(&Recordings::before(recordings), &episodes, run, write)
}

/// The sweep of the plan file `plan`, with everything it needs loaded and checked.
fn prepare(
    plan: &Path,
    data: &Path,
    settings: PhysicsSettings,
    commit: String,
) -> anyhow::Result<Sweep> {
    let text = std::fs::read_to_string(plan).with_context(|| {
        format!(
            "cannot read the plan {}; run from the root of the checkout",
            plan.display()
        )
    })?;
    let parsed =
        Plan::parse(&text).with_context(|| format!("the plan {} is not valid", plan.display()))?;
    Sweep::prepare(parsed, Path::new("."), data, settings, commit)
        .context("the sweep cannot be prepared")
}

/// The files `names` in `folder`; none without a folder.
fn in_folder(
    folder: Option<&Output>,
    role: &'static str,
    names: &[String],
) -> anyhow::Result<Vec<Output>> {
    let Some(folder) = folder else {
        return Ok(Vec::new());
    };
    names.iter().map(|name| folder.file(role, name)).collect()
}

/// Runs and then writes; when either fails, the `episodes` that `run` recorded and the folders it
/// made are removed again.
fn all_or_nothing<T>(
    made: &Recordings,
    episodes: &[PathBuf],
    run: impl FnOnce() -> anyhow::Result<T>,
    write: impl FnOnce(T) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    run().and_then(write).inspect_err(|_| made.remove(episodes))
}

fn log(outcome: &Outcome) {
    tracing::info!(
        usable = outcome.usable,
        best = ?outcome.best,
        punches = outcome.reports.len(),
        "the sweep is done"
    );
}

/// The files to write, the reports first and the results file last.
fn texts(
    out: &Path,
    strikes: Option<&Path>,
    provenance: Provenance,
    settings: PhysicsSettings,
    outcome: Outcome,
) -> anyhow::Result<Vec<NewFile>> {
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
    Ok(files)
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

    type TestResultOf<T> = Result<T, Box<dyn std::error::Error>>;

    /// What is left below the root after [`all_or_nothing`] with these results of the two steps:
    /// `run` records an episode to `runs/rec`, and `runs` holds an old file when `is_there`.
    fn left(is_there: bool, run_fails: bool, write_fails: bool) -> TestResultOf<Vec<String>> {
        let root = tempfile::tempdir()?;
        let runs = root.path().join("runs");
        if is_there {
            std::fs::create_dir(&runs)?;
            std::fs::write(runs.join("old.json"), "old")?;
        }
        let folder = runs.join("rec");
        // The second episode is never recorded.
        let episodes = ["a", "b"].map(|name| folder.join(name));
        let step = |fails: bool, name: &'static str| {
            anyhow::ensure!(!fails, name);
            Ok(())
        };
        let run = || {
            std::fs::create_dir_all(&folder)?;
            std::fs::write(&episodes[0], "x")?;
            step(run_fails, "run")
        };
        let write = |()| {
            assert!(episodes[0].exists(), "the recording is there");
            step(write_fails, "write")
        };
        let result = all_or_nothing(&Recordings::before(Some(&folder)), &episodes, run, write);
        let failed = result.err().map(|error| error.to_string());
        let expected = [(run_fails, "run"), (write_fails, "write")];
        let expected = expected.iter().find(|(fails, _)| *fails);
        assert_eq!(failed.as_deref(), expected.map(|(_, name)| *name));
        let paths = ["runs", "runs/old.json", "runs/rec", "runs/rec/a"];
        let there = paths.iter().filter(|path| root.path().join(path).exists());
        Ok(there.map(ToString::to_string).collect())
    }

    #[test]
    fn a_failure_of_either_step_removes_what_the_run_made() -> TestResultOf<()> {
        for (run_fails, write_fails) in [(true, false), (false, true)] {
            assert_eq!(left(false, run_fails, write_fails)?, Vec::<String>::new());
            // What was there before stays.
            let left = left(true, run_fails, write_fails)?;
            assert_eq!(left, ["runs", "runs/old.json"]);
        }
        Ok(())
    }

    #[test]
    fn success_removes_nothing() -> TestResultOf<()> {
        let left = left(true, false, false)?;
        assert_eq!(left, ["runs", "runs/old.json", "runs/rec", "runs/rec/a"]);
        Ok(())
    }
}
