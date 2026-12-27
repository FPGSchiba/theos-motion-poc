//! `motion compare look`: shows the ten pairs in the viewer, asks which side walks better, and
//! writes the answers as a `look.json`.
//!
//! The file holds a judgement. It is written only after a yes at the end, and never in the place of
//! another file.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::PathBuf;

use anyhow::{Context, anyhow, bail};
use motion_compare::look::values;
use motion_formats::physics::PhysicsSettings;
use motion_formats::results::Question;
use motion_provenance::Provenance;
use motion_viewer::replay::Titled;

use super::ask::{Answers, Final, ask, is_no_uvx};
use super::results_text::results_text;
use super::sides::{Scene, SideArgs};
use super::terminal::Lines;
use crate::commands::files::{NewFile, write_all};
use crate::commands::outputs::{Output, Outputs};
use crate::commands::replay::view;

/// Opens the viewer with P08's recording and P10's, and waits until it is closed.
type View<'a> = dyn Fn(&Titled, &Titled) -> anyhow::Result<()> + 'a;

const STOPPED: Final = Final("stopped by Ctrl+C");

/// The error without `uvx`. That of the viewer offers `--save`, which this command does not have.
const NO_UVX: &str = "`uvx` was not found: the viewer is started with uv, \
                      see https://docs.astral.sh/uv/ to install it";

/// Arguments of `motion compare look`.
#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(flatten)]
    sides: SideArgs,
    /// The file for the answers. It must not exist.
    #[arg(long, value_name = "FILE", default_value = "docs/results/look.json")]
    out: PathBuf,
}

/// Runs the command.
///
/// # Errors
/// A file at `--out`, inputs that cannot be read or do not belong together, a viewer that is not
/// installed, and every stop. Nothing is written then.
pub fn run(args: &Args) -> anyhow::Result<()> {
    let to = Output::new("--out", &args.out)?;
    Outputs {
        files: vec![to.clone()],
        folders: Vec::new(),
    }
    .check()?;
    tracing::info!("checking the recordings");
    let (sides, scenes) = args.sides.load()?;
    // Only now, so that Ctrl+C ends the program at once while it reads.
    let lines = Lines::start()?;
    let view = |p08: &Titled, p10: &Titled| view(p08, Some(p10));
    let physics = sides.physics();
    session(&scenes, physics, &to, &lines, &mut io::stdout(), &view)
}

/// Asks about the scenes and writes the answers to `to`.
///
/// # Errors
/// Every stop, and whatever else keeps the answers from being written. The message says that
/// nothing was written.
pub fn session(
    scenes: &[Scene],
    physics: &PhysicsSettings,
    to: &Output,
    lines: &Lines,
    out: &mut dyn Write,
    view: &View<'_>,
) -> anyhow::Result<()> {
    let text = answered(scenes, physics, to, lines, out, view);
    let path = to.path.clone();
    text.and_then(|text| write_all(&[], &[NewFile { path, text }]))
        .context("nothing was written")?;
    tracing::info!("wrote {}", to.path.display());
    Ok(())
}

/// Asks about the scenes and gives the text of the file, once it may be written.
fn answered(
    scenes: &[Scene],
    physics: &PhysicsSettings,
    to: &Output,
    lines: &Lines,
    out: &mut dyn Write,
    view: &View<'_>,
) -> anyhow::Result<String> {
    writeln!(
        out,
        "{} pairs follow. Close the viewer to get to the question about a pair.\n\
         An answer counts only after its question is asked: type nothing before.",
        scenes.len()
    )?;
    out.flush()?;
    let names: Vec<_> = scenes.iter().map(|scene| scene.pair.scene()).collect();
    let mut provenance = None;
    let mut show_scene = |index: usize| {
        let scene = scenes.get(index).context("there is no such scene")?;
        show(scene, lines, view)?;
        // Before the first question, so that a missing git costs no answers, but after the viewer,
        // so that a missing `uvx` is what a user without either of them reads first.
        if provenance.is_none() {
            let found = motion_provenance::of_process();
            provenance = Some(found.context(Final("cannot read the provenance"))?);
        }
        Ok(())
    };
    let path = to.path.display().to_string();
    let answers = ask(&names, &path, &mut || lines.next(), out, &mut show_scene);
    let answers = answers.map_err(|error| {
        if is_no_uvx(&error) {
            anyhow!(NO_UVX)
        } else {
            error
        }
    })?;
    let (Some(answers), Some(provenance)) = (answers, provenance) else {
        bail!("stopped");
    };
    text(scenes, &answers, physics.clone(), provenance)
}

/// Shows the pair of `scene`, if its recordings are still the ones that were checked.
///
/// # Errors
/// A recording that changed or cannot be read, and a viewer that fails: both may work the next
/// time. With [`Final`]: Ctrl+C before the viewer was opened or while it was open.
pub fn show(scene: &Scene, lines: &Lines, view: &View<'_>) -> anyhow::Result<()> {
    let [p08, p10] = scene.titled()?;
    if lines.is_stopped() {
        return Err(anyhow!(STOPPED));
    }
    let viewed = view(&p08, &p10);
    // The viewer gets Ctrl+C too, so this comes before how the viewer ended.
    if lines.is_stopped_after_viewer() {
        return Err(anyhow!(STOPPED));
    }
    viewed
}

/// The text of the `look.json` with these answers.
///
/// # Errors
/// Values that break a rule of the format.
pub fn text(
    scenes: &[Scene],
    answers: &Answers,
    physics: PhysicsSettings,
    provenance: Provenance,
) -> anyhow::Result<String> {
    let pairs = scenes.iter().map(|scene| scene.pair.clone());
    let judged: Vec<_> = pairs.zip(answers.scenes.iter().copied()).collect();
    results_text(
        Some(Question::R3),
        provenance,
        physics,
        seeds(scenes),
        values(&judged, answers.overall),
    )
}

/// The seeds of the scenes, sorted, each once.
pub fn seeds(scenes: &[Scene]) -> Vec<u64> {
    let seeds: BTreeSet<_> = scenes.iter().map(|scene| scene.pair.seed()).collect();
    seeds.into_iter().collect()
}
