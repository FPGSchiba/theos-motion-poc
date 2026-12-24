//! Replaying episode files into a recording of rerun (§7).

mod unfinished;

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use motion_formats::FormatError;
use motion_formats::episode::{EndReason, EpisodeReader};
use motion_record::{RecordError, Recorder};
use rerun::sink::FileSink;
use rerun::{RecordingStream, RecordingStreamBuilder};

use crate::error::ViewerError;
use crate::layout::layout;
use crate::rerun_recorder::{RerunRecorder, Side};
use unfinished::{Unfinished, Writer};

/// The name under which rerun keeps what a user changes in the views.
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
    first: &Path,
    second: Option<&Path>,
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
    side: Side,
    reader: EpisodeReader<BufReader<File>>,
}

impl Episode {
    fn open(path: &Path, side: Side) -> Result<Self, ViewerError> {
        let reader = File::open(path)
            .map_err(FormatError::from)
            .and_then(|file| EpisodeReader::new(BufReader::new(file)))
            .map_err(|source| ViewerError::Episode {
                path: path.to_owned(),
                source,
            })?;
        Ok(Self {
            path: path.to_owned(),
            side,
            reader,
        })
    }

    /// The name of its view: the name of the file.
    fn name(&self) -> String {
        let name = self.path.file_name().unwrap_or(self.path.as_os_str());
        name.to_string_lossy().into_owned()
    }

    /// Writes the steps to the stream, one at a time. `out` is only for the error.
    fn replay(mut self, stream: RecordingStream, out: &Path) -> Result<Shown, ViewerError> {
        let refused = |source: RecordError| ViewerError::Record {
            path: self.path.clone(),
            source,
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
    let names: Vec<_> = episodes.iter().map(|e| (e.side, e.name())).collect();
    // Otherwise `RERUN=off` in the environment drops everything without an error.
    let mut builder = RecordingStreamBuilder::new(APPLICATION).enabled(true);
    // rerun makes the layout in a stream of its own, which `RERUN=off` does switch off, and panics.
    if rerun::decide_logging_enabled(true) {
        builder = builder.with_default_blueprint(layout(&names));
    } else {
        tracing::warn!("RERUN is off in the environment: the recording has no layout of its views");
    }
    let sink = FileSink::new_stream(writer, "episodes").map_err(|e| save(out, &e))?;
    let stream = builder.set_sinks((sink,)).map_err(|e| save(out, &e))?;
    let shown = episodes
        .into_iter()
        .map(|episode| episode.replay(stream.clone(), out))
        .collect();
    // Writes the end of the file and waits for it. The writer is dropped with the stream, here.
    stream.finalize_deferred_sinks();
    shown
}

fn save(out: &Path, error: &dyn std::error::Error) -> ViewerError {
    ViewerError::Save {
        path: out.to_owned(),
        message: error.to_string(),
    }
}
