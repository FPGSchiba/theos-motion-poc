//! What the commands that evaluate a task that follows clips write, and the order in which they play
//! and write.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use motion_tasks::tracking::Rules;

use super::player::{Player, TaskLevel};
use crate::commands::files::{self, NewFile};
use crate::commands::outputs::{Output, Outputs};
use crate::commands::recordings::{Recordings, all_or_nothing};

/// What `--out` and `--record` say a command will write, checked as far as it is known: the
/// recordings are added by [`recordings`].
///
/// # Errors
/// A path that cannot be written to.
pub fn outputs(out: &Path, record: Option<&Path>) -> anyhow::Result<Outputs> {
    let record = record.map(|p| Output::new("--record", p)).transpose()?;
    let outputs = Outputs {
        files: vec![Output::new("--out", out)?],
        folders: record.into_iter().collect(),
    };
    outputs.check()?;
    Ok(outputs)
}

/// The files of the policy's episodes of `scenes`, by scene; none without `--record`. They are added
/// to `outputs`, which is checked again.
///
/// # Errors
/// A recording that cannot be written, such as one that exists.
pub fn recordings<'a>(
    outputs: &mut Outputs,
    scenes: impl IntoIterator<Item = &'a str>,
) -> anyhow::Result<BTreeMap<String, PathBuf>> {
    let mut paths = BTreeMap::new();
    if let Some(folder) = outputs.folders.first() {
        for name in scenes {
            let file = folder.file("a recording", &format!("{name}.episode.msgpack"))?;
            paths.insert(name.to_owned(), file.path.clone());
            outputs.files.push(file);
        }
    }
    outputs.check()?;
    Ok(paths)
}

/// Where a command writes.
pub struct Target {
    /// The results file.
    out: PathBuf,
    /// The folder of the recordings.
    record: Option<PathBuf>,
}

impl Target {
    /// The results file and the folder of `outputs`, as [`outputs`] made them.
    pub fn of(mut outputs: Outputs) -> Self {
        Self {
            out: outputs.files.swap_remove(0).path,
            record: outputs.folders.pop().map(|folder| folder.path),
        }
    }
}

impl<R: Rules, L: TaskLevel> Player<R, L> {
    /// Plays `episodes` episodes with `play`, which gets the number of threads, and writes the text that
    /// `text` makes of them to the results file. When either fails, the recordings and the folders made
    /// for them are removed again. `checkpoint` is the iteration, for the log.
    ///
    /// # Errors
    /// What `play` and `text` report, and a results file that cannot be written.
    pub fn play_and_write<P>(
        &self,
        target: &Target,
        checkpoint: u64,
        episodes: usize,
        threads: Option<NonZeroUsize>,
        play: impl FnOnce(usize) -> anyhow::Result<Vec<P>>,
        text: impl FnOnce(&[P]) -> anyhow::Result<String>,
    ) -> anyhow::Result<()> {
        let threads = threads.map_or_else(motion_env::default_threads, NonZeroUsize::get);
        let recordings: Vec<PathBuf> = self.recordings.values().cloned().collect();
        tracing::info!(
            threads,
            checkpoint,
            level = self.level_number,
            "playing {episodes} episodes"
        );
        let write = |played: Vec<P>| {
            let text = text(&played)?;
            let path = target.out.clone();
            files::write_all(&[], &[NewFile { path, text }])
        };
        let made = Recordings::before(target.record.as_deref());
        all_or_nothing(&made, &recordings, || play(threads), write)
    }
}
