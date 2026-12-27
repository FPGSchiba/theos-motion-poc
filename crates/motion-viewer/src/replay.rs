//! Replaying episode files into a recording of rerun (§7).

mod unfinished;

use std::error::Error;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use motion_formats::FormatError;
use motion_formats::episode::{EndReason, EpisodeReader};
use motion_record::{RecordError, Recorder};
use rerun::sink::FileSink;
use rerun::{RecordingStream, RecordingStreamBuilder};

use crate::error::ViewerError;
use crate::layout::send_layout;
use crate::rerun_recorder::{RerunRecorder, Side};
use unfinished::{Unfinished, Writer};

/// The name under which rerun keeps the layout; every replay replaces the one before.
const APPLICATION: &str = "motion-replay";

/// An episode that was written into a recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The file of the episode.
    pub path: PathBuf,
    /// How many steps are shown.
    pub steps: u32,
    /// Why the episode ended; `None` when its file is cut off.
    pub end: Option<EndReason>,
}

/// An episode file to show and the name of its view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Titled {
    /// The file of the episode.
    pub path: PathBuf,
    /// The name of its view, after the letter of its side.
    pub name: String,
}

impl Titled {
    /// An episode file shown under `name`.
    #[must_use]
    pub fn new(path: &Path, name: &str) -> Self {
        Self {
            path: path.to_owned(),
            name: name.to_owned(),
        }
    }

    /// An episode file shown under the name of the file.
    #[must_use]
    pub fn by_file_name(path: &Path) -> Self {
        let name = path.file_name().unwrap_or(path.as_os_str());
        Self::new(path, &name.to_string_lossy())
    }
}

/// Writes one or two episodes into the recording `out`.
///
/// Missing folders are created and an old `out` is replaced, but only by a complete recording: it is
/// written to a temporary file in the same folder and renamed at the end. An episode that is cut
/// off after its header is shown as far as it goes.
///
/// # Errors
/// [`ViewerError::Episode`] when a file is no episode or breaks a rule of the format,
/// [`ViewerError::Record`] when an episode cannot be shown, and [`ViewerError::Save`] when the
/// recording cannot be written. `out` is then as it was, but a folder that was created for it
/// may stay.
pub fn write_rrd(
    first: &Titled,
    second: Option<&Titled>,
    out: &Path,
) -> Result<Vec<Shown>, ViewerError> {
    // The episodes are opened first, so a wrong file name creates no folder.
    let mut episodes = vec![Episode::open(first, Side::A)?];
    if let Some(second) = second {
        episodes.push(Episode::open(second, Side::B)?);
    }
    let (unfinished, writer) = Unfinished::beside(out).map_err(|e| save(out, &e))?;
    let shown = record(episodes, writer, out)?;
    unfinished.complete(out).map_err(|e| save(out, &e))?;
    Ok(shown)
}

/// An episode file whose header was read.
struct Episode {
    path: PathBuf,
    name: String,
    side: Side,
    reader: EpisodeReader<BufReader<File>>,
}

impl Episode {
    fn open(titled: &Titled, side: Side) -> Result<Self, ViewerError> {
        let path = &titled.path;
        let reader = File::open(path)
            .map_err(FormatError::from)
            .and_then(|file| EpisodeReader::new(BufReader::new(file)))
            .map_err(|source| ViewerError::Episode {
                path: path.to_owned(),
                source,
            })?;
        Ok(Self {
            path: path.clone(),
            name: titled.name.clone(),
            side,
            reader,
        })
    }

    /// Writes the steps to the stream, one at a time. `out` is only for the error.
    fn replay(mut self, stream: RecordingStream, out: &Path) -> Result<Shown, ViewerError> {
        let refused = |source: RecordError| ViewerError::Record {
            path: self.path.clone(),
            source: Box::new(source),
        };
        let mut recorder =
            RerunRecorder::new(stream, self.side, self.reader.header()).map_err(refused)?;
        let mut steps = 0;
        for step in &mut self.reader {
            match step {
                Ok(step) => recorder.step(&step).map_err(refused)?,
                // The file is cut off: `end` below is `None`.
                Err(FormatError::Incomplete { .. }) => break,
                Err(source) => {
                    return Err(ViewerError::Episode {
                        path: self.path,
                        source,
                    });
                }
            }
            steps += 1;
        }
        let end = self.reader.end().map(|end| end.reason);
        // After steps that all fit, only the writing of the recording can fail.
        match end {
            Some(reason) => Box::new(recorder).finish(reason),
            None => recorder.finish_cut_off(),
        }
        .map_err(|e| save(out, &e))?;
        Ok(Shown {
            path: self.path,
            steps,
            end,
        })
    }
}

/// Writes the episodes and closes the file. `out` is only for the error.
fn record(
    episodes: Vec<Episode>,
    writer: Writer<File>,
    out: &Path,
) -> Result<Vec<Shown>, ViewerError> {
    let names: Vec<_> = episodes.iter().map(|e| (e.side, e.name.clone())).collect();
    let sink = FileSink::new_stream(writer, "episodes").map_err(|e| save(out, &e))?;
    // Otherwise `RERUN=off` in the environment drops everything without an error.
    let stream = RecordingStreamBuilder::new(APPLICATION)
        .enabled(true)
        .set_sinks((sink,))
        .map_err(|e| save(out, &e))?;
    send_layout(&stream, &names).map_err(|e| save(out, &e))?;
    let shown = episodes
        .into_iter()
        .map(|episode| episode.replay(stream.clone(), out))
        .collect();
    // Writes the end of the file and waits for it. The writer is dropped with the stream, here.
    stream.finalize_deferred_sinks();
    shown
}

/// The error of a recording that cannot be saved. Its message holds the whole chain of causes.
fn save(out: &Path, error: &dyn Error) -> ViewerError {
    let mut message = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        let text = error.to_string();
        // The errors of rerun and of the format repeat their cause in their own message.
        if !message.contains(&text) {
            message = format!("{message}: {text}");
        }
        cause = error.source();
    }
    ViewerError::Save {
        path: out.to_owned(),
        message,
    }
}

#[cfg(test)]
mod tests {
    use rerun::sink::SinkFlushError;

    use super::*;

    #[test]
    fn a_save_error_says_every_cause_once() {
        let flush = ViewerError::Flush(SinkFlushError::failed("the disk is full"));
        let error = save(Path::new("x.rrd"), &RecordError::Viewer(Box::new(flush)));
        assert_eq!(
            error.to_string(),
            "cannot save the recording x.rrd: the viewer failed: \
             the recording was not written completely: the disk is full"
        );
        // This message holds its cause already.
        let format = FormatError::Io(std::io::Error::other("no room"));
        assert_eq!(
            save(Path::new("x.rrd"), &format).to_string(),
            "cannot save the recording x.rrd: input or output failed: no room"
        );
    }
}
