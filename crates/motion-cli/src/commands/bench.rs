//! `motion bench`: times a step of the simulation with several dolls in one world.

use std::path::PathBuf;

use anyhow::Context;
use clap::Args as ClapArgs;
use motion_formats::body;
use motion_formats::envelope::{FormatName, FormatVersion};
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::{self, Physics, Results};
use motion_sim::bench::{GROUND_SEED, Plan, measures, run as time};
use motion_sim::settings::standard;

use super::files::{self, NewFile};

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
    /// Rapier's `num_internal_pgs_iterations`, at least 1; the standard settings without it.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    internal_pgs_iterations: Option<u32>,
}

/// Measures and writes the results file.
///
/// # Errors
/// A plan that makes no sense, an `--out` that exists or has no folder, a folder that is no
/// git repository, an unreadable body, or a file that cannot be written.
pub fn run(args: Args) -> anyhow::Result<()> {
    let Args {
        out,
        dolls,
        steps,
        internal_pgs_iterations,
    } = args;
    let plan = Plan::new(&dolls, steps).context("the bench plan makes no sense")?;
    files::check_out(&out, None)?;
    let provenance =
        motion_provenance::of_process().context("cannot tell where the run is from")?;
    let text = std::fs::read_to_string(BODY_FILE)
        .with_context(|| format!("cannot read {BODY_FILE}; run from the root of the checkout"))?;
    let body = body::load(&text).with_context(|| format!("{BODY_FILE} is not a valid body"))?;
    let settings = PhysicsSettings {
        internal_pgs_iterations: internal_pgs_iterations
            .unwrap_or(standard().internal_pgs_iterations),
        ..standard()
    };
    let times = time(&body, &plan, &settings).context("the bench failed")?;
    let results = Results {
        format: FormatName::default(),
        version: FormatVersion::default(),
        question: None,
        command: provenance.command,
        commit: provenance.commit,
        dirty: provenance.dirty,
        machine: provenance.machine,
        physics: Physics::Rapier(settings),
        seeds: vec![GROUND_SEED],
        values: measures(&times),
    };
    let text = results::save(&results).context("the results are not valid")?;
    files::write_all(&[], &[NewFile { path: out, text }])
}
