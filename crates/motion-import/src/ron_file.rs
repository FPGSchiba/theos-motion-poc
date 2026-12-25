//! Reading the small RON files of this crate (the joint map, and the clip list of
//! `motion fetch-clips`).
//!
//! The files are written by hand, so `Some` is left out (`implicit_some`, as in
//! `motion-formats`), unknown keys are refused by the types, and an error names the key and, where
//! the parser knows it, the line.

use std::fmt;

use ron::extensions::Extensions;
use serde::de::DeserializeOwned;

/// Why a RON file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileError {
    /// The line of the problem, counted from 1, where the parser knows it.
    pub line: Option<usize>,
    /// The path of the key that failed, such as `parts[2].x`; empty for the value as a whole.
    pub path: String,
    /// What the parser said.
    pub message: String,
}

impl FileError {
    fn new(path: String, line: usize, message: String) -> Self {
        Self {
            line: (line > 0).then_some(line),
            path,
            message,
        }
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(f, "line {line}: ")?;
        }
        if !self.path.is_empty() {
            write!(f, "`{}`: ", self.path)?;
        }
        f.write_str(&self.message)
    }
}

impl std::error::Error for FileError {}

/// The start of a message for a problem on `line`: `line 3: `, or nothing when it is not known.
pub(crate) fn at(line: Option<usize>) -> String {
    line.map_or_else(String::new, |l| format!("line {l}: "))
}

/// Reads a RON value of type `T`; a UTF-8 byte order mark at the start is skipped.
///
/// # Errors
/// A [`FileError`] for anything the parser or the type refuses, including text after the value.
pub(crate) fn read<T: DeserializeOwned>(text: &str) -> Result<T, FileError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let options = ron::Options::default().with_default_extension(Extensions::IMPLICIT_SOME);
    let mut de = ron::Deserializer::from_str_with_options(text, &options)
        .map_err(|e| FileError::new(String::new(), e.span.start.line, e.code.to_string()))?;
    let value = serde_path_to_error::deserialize(&mut de).map_err(|e| {
        let path = if e.path().iter().next().is_none() {
            String::new()
        } else {
            e.path().to_string()
        };
        let spanned = de.span_error(e.into_inner());
        FileError::new(path, spanned.span.start.line, spanned.code.to_string())
    })?;
    de.end().map_err(|e| {
        let spanned = de.span_error(e);
        FileError::new(
            String::new(),
            spanned.span.start.line,
            spanned.code.to_string(),
        )
    })?;
    Ok(value)
}
