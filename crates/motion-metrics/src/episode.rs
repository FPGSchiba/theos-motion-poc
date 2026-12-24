//! An episode in memory: header, steps and end.

use std::io::{self, Read};

use motion_formats::episode::{End, EndReason, EpisodeReader, EpisodeWriter, Header, Step};
use motion_formats::{FormatError, Problem};

/// One whole episode: the header, every step and the end record.
///
/// An episode is always valid by the rules of the file format, but its numbers may be NaN or
/// infinite: see [`first_broken`](crate::first_broken).
#[derive(Debug, Clone, PartialEq)]
pub struct Episode {
    header: Header,
    steps: Vec<Step>,
    end: End,
}

impl Episode {
    /// Builds an episode from collected parts. The rules are those of the file format: the
    /// parts are run through an [`EpisodeWriter`] that writes nowhere.
    ///
    /// # Errors
    /// [`FormatError::Invalid`] when the header breaks a rule or a step does not fit it, such as
    /// a wrong number or a missing part.
    pub fn new(header: Header, steps: Vec<Step>, reason: EndReason) -> Result<Self, FormatError> {
        let mut writer = EpisodeWriter::new(io::sink(), &header)?;
        for step in &steps {
            writer.step(step)?;
        }
        writer.finish(reason)?;
        let count = u32::try_from(steps.len()).map_err(|_| too_many_steps())?;
        Ok(Self {
            header,
            steps,
            end: End {
                steps: count,
                reason,
            },
        })
    }

    /// Reads a whole episode from `reader`.
    ///
    /// # Errors
    /// The error of the first record that fails; [`FormatError::Incomplete`] for a stream that
    /// ends before its end record.
    pub fn read<R: Read>(mut reader: EpisodeReader<R>) -> Result<Self, FormatError> {
        let steps = reader.by_ref().collect::<Result<Vec<_>, _>>()?;
        let end = reader.end().ok_or_else(|| FormatError::Incomplete {
            steps: u32::try_from(steps.len()).unwrap_or(u32::MAX),
        })?;
        Ok(Self {
            header: reader.header().clone(),
            steps,
            end,
        })
    }

    /// The header.
    #[must_use]
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The steps, in order.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The end record.
    #[must_use]
    pub fn end(&self) -> End {
        self.end
    }
}

fn too_many_steps() -> FormatError {
    FormatError::Invalid(vec![Problem {
        path: "step".to_owned(),
        message: "must not be the 2^32th step or later".to_owned(),
    }])
}
