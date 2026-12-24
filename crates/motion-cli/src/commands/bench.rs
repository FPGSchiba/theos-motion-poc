//! `motion bench`: times a step of the simulation with several dolls in one world.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use clap::Args as ClapArgs;
use motion_formats::body;
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::results::{self, Physics, Results};
use motion_sim::bench::{GROUND_SEED, Plan, measures, run as time};
use motion_sim::settings::standard;

/// The body file, relative to the root of the repository like every path of the contracts.
const BODY_FILE: &str = "bodies/human.body.ron";

/// The arguments of `motion bench`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The results file to write; it must not exist yet.
    #[arg(long)]
    out: PathBuf,
    /// The numbers of dolls to time, one world each.
    #[arg(long, value_delimiter = ',', default_values_t = [1, 9, 30])]
    dolls: Vec<u32>,
    /// The steps timed for each number of dolls.
    #[arg(long, default_value_t = 600)]
    steps: u32,
}

/// Measures and writes the results file.
///
/// # Errors
/// A plan that makes no sense, an `--out` that exists or has no folder, a folder that is no
/// git repository, an unreadable body, or a file that cannot be written.
pub fn run(args: Args) -> anyhow::Result<()> {
    let Args { out, dolls, steps } = args;
    let plan = Plan::new(&dolls, steps).context("the bench plan makes no sense")?;
    check_out(&out)?;
    let provenance =
        motion_provenance::of_process().context("cannot tell where the run is from")?;
    let text = std::fs::read_to_string(BODY_FILE)
        .with_context(|| format!("cannot read {BODY_FILE}; run from the root of the checkout"))?;
    let body = body::load(&text).with_context(|| format!("{BODY_FILE} is not a valid body"))?;
    let times = time(&body, &plan).context("the bench failed")?;
    let results = Results {
        format: FormatName::default(),
        version: FormatVersion::default(),
        question: None,
        command: provenance.command,
        commit: provenance.commit,
        dirty: provenance.dirty,
        machine: provenance.machine,
        physics: Physics::Rapier(standard()),
        seeds: vec![GROUND_SEED],
        values: measures(&times),
    };
    let json = results::save(&results).context("the results are not valid")?;
    write_new(&out, &json)
}

/// Refuses an `--out` that exists or whose folder is missing, before anything is measured.
fn check_out(out: &Path) -> anyhow::Result<()> {
    if out.exists() {
        bail!("{} exists; it is not overwritten", out.display());
    }
    let folder = match out.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    if !folder.is_dir() {
        bail!(
            "the folder {} of {} does not exist",
            folder.display(),
            out.display()
        );
    }
    Ok(())
}

/// Writes a file that must not exist yet. A file that was created but not written is removed.
fn write_new(out: &Path, text: &str) -> anyhow::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out)
        .with_context(|| format!("cannot create {}", out.display()))?;
    let Err(written) = file.write_all(text.as_bytes()) else {
        return Ok(());
    };
    drop(file);
    let write_error =
        anyhow::Error::new(written).context(format!("cannot write {}", out.display()));
    match std::fs::remove_file(out) {
        Ok(()) => Err(write_error),
        Err(removed) => Err(write_error.context(format!(
            "and cannot remove {} again: {removed}",
            out.display()
        ))),
    }
}
