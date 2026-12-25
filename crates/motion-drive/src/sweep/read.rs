//! Reading the plan's RON text. The file is written by hand, so `Some` is left out, unknown keys are
//! refused by the types, and an error names the key and the line.
//!
//! The same few lines are in `motion-import`; this crate does not depend on it.

use ron::extensions::Extensions;
use serde::de::DeserializeOwned;

/// Reads a RON value of type `T`; a UTF-8 byte order mark at the start is skipped. The error is a
/// message such as ``line 3: `grid.stiffness`: …``.
pub(super) fn read<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let options = ron::Options::default().with_default_extension(Extensions::IMPLICIT_SOME);
    let mut de = ron::Deserializer::from_str_with_options(text, &options)
        .map_err(|e| message(&String::new(), e.span.start.line, &e.code.to_string()))?;
    let value = serde_path_to_error::deserialize(&mut de).map_err(|e| {
        let path = if e.path().iter().next().is_none() {
            String::new()
        } else {
            e.path().to_string()
        };
        let spanned = de.span_error(e.into_inner());
        message(&path, spanned.span.start.line, &spanned.code.to_string())
    })?;
    de.end().map_err(|e| {
        let spanned = de.span_error(e);
        message(
            &String::new(),
            spanned.span.start.line,
            &spanned.code.to_string(),
        )
    })?;
    Ok(value)
}

fn message(path: &String, line: usize, what: &str) -> String {
    let line = if line > 0 {
        format!("line {line}: ")
    } else {
        String::new()
    };
    if path.is_empty() {
        format!("{line}{what}")
    } else {
        format!("{line}`{path}`: {what}")
    }
}
