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
use super::recordings::{Recordings, all_or_nothing};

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
