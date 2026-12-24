//! Loading and saving the text formats, RON and JSON.
//!
//! Loading reads the `format` and `version` keys first, so a file of another format or version is
//! refused by name before its other keys are looked at. It then reads the value, which refuses
//! unknown keys and text after the value, and reports the path of the key that failed and, where
//! the parser knows it, the line. A UTF-8 byte order mark at the start is skipped; line ends do not
//! matter.
//!
//! These functions only parse. A format's own `load` calls them and then validates.

use std::fmt::Display;

use ron::extensions::Extensions;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::envelope::{Envelope, Format};
use crate::error::FormatError;

/// How [`save_json`] lays the text out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonStyle {
    /// Indented, one value per line, ends with a newline: for files people read.
    Pretty,
    /// One line without spaces: for files programs read.
    Compact,
}

/// Reads a RON file of format `T`.
///
/// # Errors
///
/// `WrongFormat` or `UnsupportedVersion` from the envelope, `Parse` for anything the parser
/// refuses, including unknown keys and text after the value.
pub fn load_ron<T: Format + DeserializeOwned>(text: &str) -> Result<T, FormatError> {
    let text = strip_bom(text);
    ron_read::<Envelope<T>>(text)?.check()?;
    ron_read::<T>(text)
}

/// Reads a JSON file of format `T`.
///
/// # Errors
///
/// As [`load_ron`].
pub fn load_json<T: Format + DeserializeOwned>(text: &str) -> Result<T, FormatError> {
    let text = strip_bom(text);
    json_read::<Envelope<T>>(text)?.check()?;
    json_read::<T>(text)
}

/// Reads a JSON value that is no file of its own: it has no `format` and `version` keys.
///
/// # Errors
///
/// `Parse` for anything the parser refuses, including unknown keys and text after the value.
pub fn read_json<T: DeserializeOwned>(text: &str) -> Result<T, FormatError> {
    json_read(strip_bom(text))
}

/// Writes a value as RON: indented, `Some` left out, a vector as `(x, y, z)`, ends with a newline.
///
/// # Errors
///
/// `Parse` with an empty path when the serialiser refuses the value.
pub fn save_ron<T: Serialize>(value: &T) -> Result<String, FormatError> {
    let config = ron::ser::PrettyConfig::default().new_line("\n");
    let mut text = ron_options()
        .to_string_pretty(value, config)
        .map_err(|e| parse_error(String::new(), None, e.to_string()))?;
    text.push('\n');
    Ok(text)
}

/// Writes a value as JSON. [`JsonStyle::Pretty`] ends with a newline.
///
/// # Errors
///
/// `Parse` with an empty path when the serialiser refuses the value.
pub fn save_json<T: Serialize>(value: &T, style: JsonStyle) -> Result<String, FormatError> {
    let written = match style {
        JsonStyle::Pretty => serde_json::to_string_pretty(value).map(|mut text| {
            text.push('\n');
            text
        }),
        JsonStyle::Compact => serde_json::to_string(value),
    };
    written.map_err(|e| parse_error(String::new(), None, e.to_string()))
}

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

fn ron_options() -> ron::Options {
    ron::Options::default().with_default_extension(Extensions::IMPLICIT_SOME)
}

fn ron_read<V: DeserializeOwned>(text: &str) -> Result<V, FormatError> {
    let mut de = ron::Deserializer::from_str_with_options(text, &ron_options())
        .map_err(|e| parse_error(String::new(), line(e.span.start.line), e.code.to_string()))?;
    let value = serde_path_to_error::deserialize(&mut de).map_err(|e| {
        let path = path_text(&e);
        let spanned = de.span_error(e.into_inner());
        parse_error(
            path,
            line(spanned.span.start.line),
            spanned.code.to_string(),
        )
    })?;
    de.end().map_err(|e| {
        let spanned = de.span_error(e);
        parse_error(
            String::new(),
            line(spanned.span.start.line),
            spanned.code.to_string(),
        )
    })?;
    Ok(value)
}

fn json_read<V: DeserializeOwned>(text: &str) -> Result<V, FormatError> {
    let mut de = serde_json::Deserializer::from_str(text);
    let value = serde_path_to_error::deserialize(&mut de).map_err(|e| {
        let path = path_text(&e);
        let inner = e.into_inner();
        parse_error(path, line(inner.line()), inner.to_string())
    })?;
    de.end()
        .map_err(|e| parse_error(String::new(), line(e.line()), e.to_string()))?;
    Ok(value)
}

/// The path of a failed key; empty for the value as a whole, where the library says ".".
pub(crate) fn path_text<E>(error: &serde_path_to_error::Error<E>) -> String {
    let path = error.path();
    if path.iter().next().is_none() {
        String::new()
    } else {
        path.to_string()
    }
}

/// A parser's line, counted from 1; 0 means the parser does not know.
fn line(line: usize) -> Option<usize> {
    (line > 0).then_some(line)
}

fn parse_error(path: String, line: Option<usize>, message: impl Display) -> FormatError {
    FormatError::Parse {
        path,
        line,
        message: message.to_string(),
    }
}

#[cfg(test)]
mod tests;
