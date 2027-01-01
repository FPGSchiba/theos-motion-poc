//! `motion compare`: judges the results of R1 to R3, and of R4 when its file is given, and writes the
//! report `comparison.json`, its page `answer.md` and one recording per fixed scene with P08 next to
//! P10.
//!
//! The rules are those of `motion_compare`; this reads the files, supplies the provenance and
//! writes. Everything is read and checked before the first file is written.
//!
//! Unlike the other commands it replaces its own files, since they follow from its inputs and it
//! runs again once somebody has looked at the scenes. A report or a page that is not its own is
//! never replaced (`compare/replace.rs`), so no results file is lost.
//!
//! `motion compare look` (`compare/look.rs`) asks which side walks better. Its file holds a
//! judgement, so it replaces nothing.

mod ask;
mod look;
mod replace;
mod results_text;
mod sides;
mod terminal;
#[cfg(test)]
mod tests;

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use motion_compare::answer::answer;
use motion_compare::look::Judgement;
use motion_compare::recordings::{FIXED_SCENES, Pair};
use motion_compare::report::{values, verdict};
use motion_compare::{Inputs, Source};
use motion_formats::results::{self, Results};
use motion_viewer::replay::write_rrd;

use super::outputs::{Output, Outputs};
use replace::{check_answer, check_report, replace};
use results_text::results_text;
use sides::{Scene, SideArgs, source};

/// Where the judgement of the scenes is when `--look` is not given.
const LOOK: &str = "docs/results/look.json";

/// Arguments of `motion compare`.
#[derive(Debug, clap::Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct Args {
    #[command(subcommand)]
    action: Option<Action>,
    #[command(flatten)]
    sides: SideArgs,
    /// The results file of R2: the policy that stands.
    #[arg(long, value_name = "FILE", default_value = "docs/results/r2.json")]
    r2: PathBuf,
    /// The judgement of the ten scenes [default: docs/results/look.json, if it is there]. Without
    /// one the preference is open.
    #[arg(long, value_name = "FILE")]
    look: Option<PathBuf>,
    /// The results file of R4: the learned strike. R4 does not count for the answer, which rests on
    /// R2 and R3; without this option it is not measured.
    #[arg(long, value_name = "FILE")]
    r4: Option<PathBuf>,
    /// The folder for the pairs, one `<scene>.rrd` each; created when it is missing. It must not
    /// be in the folder of `--out` or `--answer`.
    #[arg(long, value_name = "FOLDER", default_value = "runs/comparison")]
    rrd: PathBuf,
    /// The report to write. An earlier report is replaced, any other file is not.
    #[arg(
        long,
        value_name = "FILE",
        default_value = "docs/results/comparison.json"
    )]
    out: PathBuf,
    /// The page to write from the report. An earlier page is replaced, any other file is not.
    #[arg(long, value_name = "FILE", default_value = "docs/results/answer.md")]
    answer: PathBuf,
}

/// What `motion compare` does instead of judging the results.
#[derive(Debug, clap::Subcommand)]
enum Action {
    /// Show the ten fixed scenes in the viewer, P08 next to P10, ask which walks better, and write
    /// the answers.
    ///
    /// Run it from the root of the repository. It never replaces a file, and stopping it writes
    /// nothing.
    Look(look::Args),
}

/// Runs the command.
///
/// # Errors
/// A target that may not be written, inputs that cannot be read or do not belong together, or a
/// file that cannot be written; for `look` also every stop.
pub fn run(args: &Args) -> anyhow::Result<()> {
    if let Some(Action::Look(args)) = &args.action {
        return look::run(args);
    }
    let targets = Targets::of(args)?;
    let (text, scenes) = report(args)?;
    targets.write(&scenes, &text)
}

/// Reads and checks everything: the text of the report, and the scenes.
fn report(args: &Args) -> anyhow::Result<(String, Vec<Scene>)> {
    let provenance = motion_provenance::of_process().context("cannot read the provenance")?;
    let r2 = source(&args.r2)?;
    let look = look(args.look.as_deref())?;
    let r4 = args.r4.as_deref().map(source).transpose()?;
    let (sides, scenes) = args.sides.load()?;
    let mut inputs = Inputs::new(sides, r2, look)?;
    if let Some(r4) = r4 {
        inputs = inputs.with_r4(r4)?;
    }
    if let Some(look) = inputs.look() {
        let pairs: Vec<Pair> = scenes.iter().map(|scene| scene.pair.clone()).collect();
        Judgement::of(look)?.check(&pairs)?;
    }
    let physics = inputs.sides().physics().clone();
    let text = results_text(None, provenance, physics, inputs.seeds(), values(&inputs)?)?;
    // A report that gives no page is found here, before anything is written.
    read_report(&text)?;
    Ok((text, scenes))
}

/// The judgement at `given`, which must exist, or the one at the default place, if there is one.
fn look(given: Option<&Path>) -> anyhow::Result<Option<Source>> {
    let path = given.unwrap_or(Path::new(LOOK));
    // Only where nothing is. What is there but cannot be read is an error of `source`.
    let is_missing = |error: &io::Error| error.kind() == ErrorKind::NotFound;
    if given.is_none() && path.symlink_metadata().is_err_and(|e| is_missing(&e)) {
        tracing::warn!("{LOOK} is not there: the preference is open");
        return Ok(None);
    }
    source(path).map(Some)
}

/// The report that `text` holds, and its page.
fn read_report(text: &str) -> anyhow::Result<(Results, String)> {
    let report = results::load(text)?;
    let page = answer(&report)?;
    Ok((report, page))
}

/// Makes the page `answer` from the report at `out`, and gives the report. It is read from the
/// file, so that the page says what a reader of the report finds.
fn write_page(out: &Path, answer: &Path) -> anyhow::Result<Results> {
    let written =
        fs::read_to_string(out).with_context(|| format!("cannot read {}", out.display()))?;
    let (report, page) = read_report(&written)?;
    replace(answer, &page)?;
    Ok(report)
}

/// Everything the command writes.
struct Targets {
    out: Output,
    answer: Output,
    rrd: Output,
}

impl Targets {
    /// The targets, when all of them may be written.
    fn of(args: &Args) -> anyhow::Result<Self> {
        let targets = Self {
            out: Output::new("--out", &args.out)?,
            answer: Output::new("--answer", &args.answer)?,
            rrd: Output::new("--rrd", &args.rrd)?,
        };
        targets.check()?;
        Ok(targets)
    }

    fn check(&self) -> anyhow::Result<()> {
        let Self { out, answer, rrd } = self;
        // The folder of the results holds results only.
        for file in [out, answer] {
            if rrd.is_in_the_folder_of(file) {
                bail!("{rrd} may not be in the folder of {file}");
            }
        }
        let mut replaced = vec![out.clone(), answer.clone()];
        for scene in FIXED_SCENES {
            replaced.push(self.pair(scene)?);
        }
        Outputs {
            files: Vec::new(),
            folders: vec![rrd.clone()],
        }
        .check_replacing(&replaced)?;
        check_report(&out.path)?;
        check_answer(&answer.path)
    }

    /// The recording with both sides of `scene`.
    fn pair(&self, scene: &str) -> anyhow::Result<Output> {
        self.rrd.file("a pair", &format!("{scene}.rrd"))
    }

    /// Writes the pairs, then the report `text`, and last the page.
    fn write(&self, scenes: &[Scene], text: &str) -> anyhow::Result<()> {
        for scene in scenes {
            let [p08, p10] = scene.titled()?;
            write_rrd(&p08, Some(&p10), &self.pair(scene.pair.scene())?.path)?;
        }
        let (out, answer) = (&self.out.path, &self.answer.path);
        replace(out, text)?;
        let report = write_page(out, answer).with_context(|| {
            format!(
                "the new report {} is written, but the page {} is still as it was: run the \
                 command again to make it",
                out.display(),
                answer.display()
            )
        })?;
        let (count, folder) = (scenes.len(), self.rrd.path.display());
        tracing::info!("wrote {count} pairs to {folder}");
        tracing::info!("wrote {} and {}", out.display(), answer.display());
        if let Some(verdict) = verdict(&report) {
            tracing::info!("the answer is `{verdict}`");
        }
        Ok(())
    }
}
