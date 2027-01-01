//! `motion replay`: shows one or two recorded episodes in the viewer, or saves the recording.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use motion_viewer::launch::open_viewer;
use motion_viewer::replay::{Shown, Titled, write_rrd};
use tempfile::TempDir;

/// The name of the recording in the temporary folder.
const TEMPORARY_RECORDING: &str = "replay.rrd";

/// Arguments of `motion replay`.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The episode file to show.
    episode: PathBuf,
    /// A second episode, shown next to the first.
    second: Option<PathBuf>,
    /// Write the recording to this `.rrd` file and open no viewer.
    #[arg(long, value_name = "FILE.rrd")]
    save: Option<PathBuf>,
}

/// Replays the episodes: into `--save`, or into a temporary recording that the viewer opens.
///
/// # Errors
/// A `--save` that is no `.rrd`, an episode that cannot be read or shown, a recording that cannot
/// be written, or a viewer that cannot be started or fails.
pub fn run(args: Args) -> anyhow::Result<()> {
    let Args {
        episode,
        second,
        save,
    } = args;
    if let Some(save) = save.as_deref().filter(|save| !is_rrd(save)) {
        bail!(
            "--save takes a file that ends in .rrd, not {}",
            save.display()
        );
    }
    let first = Titled::by_file_name(&episode);
    let second = second.as_deref().map(Titled::by_file_name);
    match save {
        Some(out) => {
            warn_if_cut(&write_rrd(&first, second.as_ref(), &out)?);
            Ok(())
        }
        None => view(&first, second.as_ref()),
    }
}

/// Whether the extension of `path` is `rrd`, in any case.
fn is_rrd(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("rrd"))
}

/// Writes the recording to a temporary folder, opens the viewer and removes the folder when the
/// viewer is closed, also when it failed. A folder that cannot be removed is only a warning: the
/// episodes were shown.
pub(super) fn view(first: &Titled, second: Option<&Titled>) -> anyhow::Result<()> {
    in_temporary_folder(|folder| viewed(&folder.join(TEMPORARY_RECORDING), first, second))
}

/// Runs `show` with a new folder, and removes the folder.
fn in_temporary_folder(show: impl FnOnce(&Path) -> anyhow::Result<()>) -> anyhow::Result<()> {
    let folder = TempDir::new().context("cannot make a temporary folder for the recording")?;
    let path = folder.path().to_owned();
    let shown = show(&path);
    if let Err(error) = folder.close() {
        let path = path.display();
        tracing::warn!("cannot remove the temporary folder {path} of the recording: {error}");
    }
    shown
}

fn viewed(rrd: &Path, first: &Titled, second: Option<&Titled>) -> anyhow::Result<()> {
    warn_if_cut(&write_rrd(first, second, rrd)?);
    tracing::info!("opening the viewer; the first start may download it with uvx (about 200 MB)");
    open_viewer(rrd)?;
    Ok(())
}

/// Warns of every episode that is cut off, with its file and its number of steps.
fn warn_if_cut(shown: &[Shown]) {
    for episode in shown.iter().filter(|episode| episode.end.is_none()) {
        tracing::warn!(
            "{} is cut off after {} steps: shown as far as it goes",
            episode.path.display(),
            episode.steps
        );
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use anyhow::anyhow;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn the_folder_is_gone_afterwards_and_a_failure_stays_one() {
        for fails in [false, true] {
            let mut used = PathBuf::new();
            let shown = in_temporary_folder(|folder| {
                folder.clone_into(&mut used);
                fs::write(folder.join(TEMPORARY_RECORDING), "a recording")?;
                if fails {
                    Err(anyhow!("no window"))
                } else {
                    Ok(())
                }
            });
            assert_eq!(shown.is_err(), fails);
            assert!(used.is_absolute() && !used.exists());
        }
    }

    #[test]
    fn a_folder_that_cannot_be_removed_is_no_failure() -> TestResult {
        // What is gone already cannot be removed, on any system.
        in_temporary_folder(|folder| Ok(fs::remove_dir(folder)?))?;
        let failed = in_temporary_folder(|folder| {
            fs::remove_dir(folder)?;
            Err(anyhow!("no window"))
        });
        let error = failed.expect_err("the viewer failed");
        assert_eq!(error.to_string(), "no window");
        Ok(())
    }
}
