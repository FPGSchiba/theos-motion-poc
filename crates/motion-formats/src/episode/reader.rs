//! The reader of an episode: the header first, then one step at a time.

use std::io::{self, ErrorKind, Read};

use rmp_serde::decode::Error as DecodeError;
use serde::de::DeserializeOwned;

use super::check::{Shape, check_end, check_step, too_many_steps, validate_header};
use super::records::{End, Header, Incoming, Opening, OpeningHeader, Step};
use crate::error::FormatError;
use crate::text::path_text;

/// Reads an episode from any [`Read`]: [`new`](Self::new) reads the header and the iterator gives
/// the steps one by one.
///
/// Every step is checked against the header. The iterator ends after the first error, and
/// [`end`](Self::end) is `Some` only once the whole stream was read and was right: the end record
/// counts the steps, and no byte follows it. A stream that ends before its end record gives every
/// whole step and then [`FormatError::Incomplete`], never a complete episode. The reader takes no
/// byte more than the records it returns, except the one byte it asks for after the end record.
///
/// Pass a `BufReader<File>`, not a plain `File`: the reader asks for few bytes at a time, and a
/// plain file is about 30 times slower.
#[derive(Debug)]
pub struct EpisodeReader<R: Read> {
    read: R,
    header: Header,
    shape: Shape,
    steps: u32,
    state: State,
}

#[derive(Debug, Clone, Copy)]
enum State {
    Reading,
    Ended(End),
    Failed,
}

impl<R: Read> EpisodeReader<R> {
    /// Reads and checks the header.
    ///
    /// The first record is read twice: once for its `format` and `version` alone, so that a file of
    /// another version says so and not "unknown key", and then, from the bytes that were read, as a
    /// header. Only the bytes of that record are kept.
    ///
    /// # Errors
    /// [`FormatError::Incomplete`] for a stream that ends inside the header (also an empty one),
    /// [`FormatError::WrongFormat`] and [`FormatError::UnsupportedVersion`] from the envelope,
    /// [`FormatError::Parse`] for a stream that does not start with a header, and
    /// [`FormatError::Invalid`] when the header breaks a rule, with paths behind `header.`.
    pub fn new(read: R) -> Result<Self, FormatError> {
        let mut keeping = Keeping {
            read,
            kept: Vec::new(),
        };
        let Opening::Header(envelope) =
            read_record(&mut keeping).map_err(|e| failure(e, 0, None))?;
        envelope.check()?;
        let Keeping { read, kept } = keeping;
        let OpeningHeader::Header(header) =
            read_record(kept.as_slice()).map_err(|e| failure(e, 0, None))?;
        validate_header(&header)?;
        Ok(Self {
            read,
            shape: Shape::of(&header),
            header,
            steps: 0,
            state: State::Reading,
        })
    }

    /// The header of the episode.
    #[must_use]
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The end record; `Some` only once the whole stream was read and was right.
    #[must_use]
    pub fn end(&self) -> Option<End> {
        match self.state {
            State::Ended(end) => Some(end),
            State::Reading | State::Failed => None,
        }
    }

    /// Reads the next record: `Some` for a step, `None` for the end.
    fn advance(&mut self) -> Result<Option<Step>, FormatError> {
        let record =
            read_record(&mut self.read).map_err(|e| failure(e, self.steps, Some(self.steps)))?;
        match record {
            Incoming::Header(_) => Err(stream_error("the stream holds a second header")),
            Incoming::Step(step) => {
                check_step(self.shape, &step, self.steps)?;
                self.steps = self.steps.checked_add(1).ok_or_else(too_many_steps)?;
                Ok(Some(step))
            }
            Incoming::End(end) => {
                check_end(end, self.steps)?;
                self.expect_no_more()?;
                self.state = State::Ended(end);
                Ok(None)
            }
        }
    }

    /// Asks for one more byte: a byte after the end record is an error.
    fn expect_no_more(&mut self) -> Result<(), FormatError> {
        let mut byte = [0_u8; 1];
        loop {
            match self.read.read(&mut byte) {
                Ok(0) => return Ok(()),
                Ok(_) => return Err(stream_error("the stream holds data after the end record")),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(FormatError::Io(e)),
            }
        }
    }
}

impl<R: Read> Iterator for EpisodeReader<R> {
    type Item = Result<Step, FormatError>;

    fn next(&mut self) -> Option<Self::Item> {
        if !matches!(self.state, State::Reading) {
            return None;
        }
        match self.advance() {
            Ok(Some(step)) => Some(Ok(step)),
            Ok(None) => None,
            Err(error) => {
                self.state = State::Failed;
                Some(Err(error))
            }
        }
    }
}

/// A reader that keeps the bytes it hands out.
struct Keeping<R> {
    read: R,
    kept: Vec<u8>,
}

impl<R: Read> Read for Keeping<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.read.read(buf)?;
        self.kept.extend_from_slice(&buf[..n]);
        Ok(n)
    }
}

/// How deeply a record may nest; real records nest below 10. The parser's own default of 1024
/// overflows the stack of a thread in a debug build.
const MAX_DEPTH: usize = 64;

type RecordError = serde_path_to_error::Error<DecodeError>;

/// Reads one record from the stream: exactly its bytes, and the path of the key that failed.
fn read_record<T: DeserializeOwned>(read: impl Read) -> Result<T, RecordError> {
    let mut de = rmp_serde::Deserializer::new(read);
    de.set_max_depth(MAX_DEPTH);
    serde_path_to_error::deserialize(&mut de)
}

/// What a failed record means. The end of the stream is [`FormatError::Incomplete`] with the steps
/// read so far; any other failure of the source is [`FormatError::Io`]; the rest is a parse error.
/// A path inside a step is `step[n]` and then the path inside it.
fn failure(error: RecordError, steps: u32, step: Option<u32>) -> FormatError {
    let path = path_text(&error);
    match error.into_inner() {
        DecodeError::InvalidMarkerRead(io) | DecodeError::InvalidDataRead(io) => {
            if io.kind() == ErrorKind::UnexpectedEof {
                FormatError::Incomplete { steps }
            } else {
                FormatError::Io(io)
            }
        }
        other => FormatError::Parse {
            path: step.map_or(path.clone(), |n| number_the_step(&path, n)),
            line: None,
            message: other.to_string(),
        },
    }
}

/// `step.parts[0]` becomes `step[3].parts[0]`; any other path stays.
fn number_the_step(path: &str, n: u32) -> String {
    match path.strip_prefix("step") {
        Some(rest) if rest.is_empty() || rest.starts_with(['.', '[']) => format!("step[{n}]{rest}"),
        _ => path.to_owned(),
    }
}

fn stream_error(message: &str) -> FormatError {
    FormatError::Parse {
        path: String::new(),
        line: None,
        message: message.to_owned(),
    }
}
