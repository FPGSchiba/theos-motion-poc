//! The file recorder: the episode record of P01 on disk.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

use motion_formats::FormatError;
use motion_formats::episode::{EndReason, EpisodeWriter, Header, Step};

use crate::{RecordError, Recorder};

/// Writes an episode into a new file.
///
/// Dropping the recorder, dead or not, leaves the steps so far in the file and no end record,
/// which the reader reports as incomplete.
#[derive(Debug)]
pub struct FileRecorder {
    recording: Recording<BufWriter<File>>,
}

impl FileRecorder {
    /// Checks the header, creates the missing folders and the file, and writes the header.
    ///
    /// A path that exists is refused, so no recording is lost without anyone noticing. When the
    /// header is invalid, no file is created.
    ///
    /// # Errors
    /// [`RecordError::File`] when the header breaks a rule, or the folders or the file cannot be
    /// created or written.
    pub fn create(path: impl Into<PathBuf>, header: &Header) -> Result<Self, RecordError> {
        let path = path.into();
        let at = |source: FormatError| RecordError::File {
            path: path.clone(),
            source,
        };
        EpisodeWriter::new(io::sink(), header).map_err(at)?;
        if let Some(folder) = path
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
        {
            fs::create_dir_all(folder).map_err(|e| at(e.into()))?;
        }
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| at(e.into()))?;
        let recording = Recording::new(BufWriter::new(file), header, path)?;
        Ok(Self { recording })
    }
}

impl Recorder for FileRecorder {
    fn step(&mut self, step: &Step) -> Result<(), RecordError> {
        self.recording.step(step)
    }

    fn finish(self: Box<Self>, reason: EndReason) -> Result<(), RecordError> {
        self.recording.finish(reason)
    }
}

/// An episode on any writer, with the dead state.
#[derive(Debug)]
struct Recording<W: Write> {
    path: PathBuf,
    /// `None` once a call failed.
    writer: Option<EpisodeWriter<W>>,
}

impl<W: Write> Recording<W> {
    /// Writes the header. When that fails, the error is returned.
    fn new(write: W, header: &Header, path: PathBuf) -> Result<Self, RecordError> {
        match EpisodeWriter::new(write, header) {
            Ok(writer) => Ok(Self {
                path,
                writer: Some(writer),
            }),
            Err(source) => Err(RecordError::File { path, source }),
        }
    }

    fn step(&mut self, step: &Step) -> Result<(), RecordError> {
        let writer = self.writer.as_mut().ok_or(RecordError::Dead)?;
        writer.step(step).map_err(|source| {
            self.writer = None;
            RecordError::File {
                path: self.path.clone(),
                source,
            }
        })
    }

    fn finish(mut self, reason: EndReason) -> Result<(), RecordError> {
        let writer = self.writer.take().ok_or(RecordError::Dead)?;
        writer
            .finish(reason)
            .map(drop)
            .map_err(|source| RecordError::File {
                path: self.path,
                source,
            })
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::{BufReader, Error};
    use std::path::Path;

    use motion_formats::episode::EpisodeReader;

    use super::*;

    /// A writer that takes `budget` bytes, then fails; flushing fails when `fail_flush`.
    struct Failing {
        budget: usize,
        fail_flush: bool,
    }

    impl Write for Failing {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.budget == 0 {
                return Err(Error::other("the disk is full"));
            }
            let taken = bytes.len().min(self.budget);
            self.budget -= taken;
            Ok(taken)
        }

        fn flush(&mut self) -> io::Result<()> {
            if self.fail_flush {
                Err(Error::other("the last bytes did not go out"))
            } else {
                Ok(())
            }
        }
    }

    /// The header and steps of the example episode, and the size of the header record and of one
    /// step record.
    fn example() -> (Header, Vec<Step>, usize, usize) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/contracts/examples/fall.episode.msgpack");
        let file = File::open(path).expect("the example opens");
        let reader = EpisodeReader::new(BufReader::new(file)).expect("a header");
        let header = reader.header().clone();
        let steps = reader.collect::<Result<Vec<_>, _>>().expect("steps");
        let size = |count: usize| {
            let mut writer = EpisodeWriter::new(Vec::new(), &header).expect("header");
            for step in steps.iter().take(count) {
                writer.step(step).expect("step");
            }
            writer.finish(EndReason::Fell).expect("end").len()
        };
        let end = size(0) - header_len(&header);
        let header_size = header_len(&header);
        let step_size = size(1) - header_size - end;
        (header, steps, header_size, step_size)
    }

    fn header_len(header: &Header) -> usize {
        let mut sink = Counting(0);
        EpisodeWriter::new(&mut sink, header).expect("header");
        sink.0
    }

    struct Counting(usize);

    impl Write for Counting {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn recording(budget: usize, fail_flush: bool, header: &Header) -> Recording<Failing> {
        Recording::new(
            Failing { budget, fail_flush },
            header,
            PathBuf::from("x.msgpack"),
        )
        .expect("the header fits")
    }

    fn assert_io_failure(result: Result<(), RecordError>) {
        match result {
            Err(RecordError::File {
                path,
                source: FormatError::Io(_),
            }) => {
                assert_eq!(path, Path::new("x.msgpack"));
            }
            other => panic!("expected a file error, got {other:?}"),
        }
    }

    #[test]
    fn a_write_that_fails_in_the_middle_of_a_step_kills_the_recording() {
        let (header, steps, header_size, step_size) = example();
        let mut recording = recording(header_size + step_size / 2, false, &header);
        assert_io_failure(recording.step(&steps[0]));
        assert!(matches!(recording.step(&steps[0]), Err(RecordError::Dead)));
        assert!(matches!(
            recording.finish(EndReason::Fell),
            Err(RecordError::Dead)
        ));
    }

    #[test]
    fn a_write_that_fails_in_the_end_record_is_an_error_and_kills_the_recording() {
        let (header, steps, header_size, step_size) = example();
        let mut recording = recording(header_size + step_size + 1, false, &header);
        recording.step(&steps[0]).expect("the step fits");
        assert_io_failure(recording.finish(EndReason::Fell));
    }

    #[test]
    fn a_flush_that_fails_alone_is_an_error() {
        let (header, steps, header_size, step_size) = example();
        let mut recording = recording(header_size + step_size + 1000, true, &header);
        recording.step(&steps[0]).expect("the step fits");
        assert_io_failure(recording.finish(EndReason::Fell));
    }

    #[test]
    fn a_header_that_does_not_fit_is_returned_as_an_error() {
        let (header, _, header_size, _) = example();
        let result = Recording::new(
            Failing {
                budget: header_size / 2,
                fail_flush: false,
            },
            &header,
            PathBuf::from("x.msgpack"),
        );
        assert!(matches!(
            result,
            Err(RecordError::File {
                source: FormatError::Io(_),
                ..
            })
        ));
    }
}
