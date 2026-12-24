//! The writer of an episode: records are checked, encoded and then written.

use std::io::Write;

use serde::Serialize;

use super::check::{Shape, check_step, too_many_steps, validate_header};
use super::records::{End, EndReason, Header, Record, Step};
use crate::error::FormatError;

/// Writes an episode into any [`Write`]: the header first, then the steps as they happen, then the
/// end.
///
/// A record is checked by the rules of the reader and encoded before a byte of it is written, so a
/// refused step leaves the stream as it was and the writer usable. The writer writes each record
/// with one call and flushes only in [`finish`](Self::finish): hand it a buffered writer (for
/// example `BufWriter<File>`) when the target is a file.
///
/// When writing or flushing fails, a record may be half written. The writer is then failed for
/// good: [`step`](Self::step) and [`finish`](Self::finish) return [`FormatError::Io`], so a stream
/// that cannot be read is never reported as written.
#[derive(Debug)]
pub struct EpisodeWriter<W: Write> {
    write: W,
    shape: Shape,
    steps: u32,
    failed: bool,
}

impl<W: Write> EpisodeWriter<W> {
    /// Checks the header and writes it.
    ///
    /// # Errors
    /// [`FormatError::Invalid`] when the header breaks a rule, with the paths of
    /// [`Header::validate`] behind `header.`; [`FormatError::Io`] when writing fails.
    pub fn new(mut write: W, header: &Header) -> Result<Self, FormatError> {
        validate_header(header)?;
        write.write_all(&encode(&Record::Header(header))?)?;
        Ok(Self {
            write,
            shape: Shape::of(header),
            steps: 0,
            failed: false,
        })
    }

    /// Checks the next step and writes it. Its `step` must be the number of steps written so far.
    ///
    /// # Errors
    /// [`FormatError::Invalid`] when the step does not fit the header, with paths such as
    /// `step[3].parts`; nothing was written then. [`FormatError::Io`] when writing fails.
    pub fn step(&mut self, step: &Step) -> Result<(), FormatError> {
        self.ensure_usable()?;
        check_step(self.shape, step, self.steps)?;
        let next = self.steps.checked_add(1).ok_or_else(too_many_steps)?;
        let bytes = encode(&Record::Step(step))?;
        self.put(&bytes)?;
        self.steps = next;
        Ok(())
    }

    /// Writes the end record, flushes and gives the writer back.
    ///
    /// # Errors
    /// [`FormatError::Io`] when writing or flushing fails.
    pub fn finish(mut self, reason: EndReason) -> Result<W, FormatError> {
        self.ensure_usable()?;
        let end = End {
            steps: self.steps,
            reason,
        };
        let bytes = encode(&Record::End(&end))?;
        self.put(&bytes)?;
        self.write.flush()?;
        Ok(self.write)
    }

    /// Writes one record; a failure leaves the writer failed.
    fn put(&mut self, bytes: &[u8]) -> Result<(), FormatError> {
        self.write.write_all(bytes).map_err(|e| {
            self.failed = true;
            FormatError::Io(e)
        })
    }

    fn ensure_usable(&self) -> Result<(), FormatError> {
        if self.failed {
            Err(FormatError::Io(std::io::Error::other(
                "an earlier write failed, so the stream cannot be read",
            )))
        } else {
            Ok(())
        }
    }
}

/// One record as `MessagePack`: maps with the names of the fields, which is what the reader's
/// `deny_unknown_fields` needs. The only place that sets how a record is written.
fn encode(record: &Record<'_>) -> Result<Vec<u8>, FormatError> {
    let mut bytes = Vec::new();
    record
        .serialize(&mut rmp_serde::Serializer::new(&mut bytes).with_struct_map())
        .map_err(|e| FormatError::Parse {
            path: String::new(),
            line: None,
            message: e.to_string(),
        })?;
    Ok(bytes)
}
