//! The rules every validator shares.
//!
//! A validator makes a [`Checks`], runs its rules on it and ends with [`Checks::finish`], which
//! reports every broken rule at once. Messages are fixed text of ours and never repeat a value
//! from the file. Paths are anything that displays, so `format_args!("parts[{i}].mass")` works
//! without allocating when the rule holds.

use std::collections::HashSet;
use std::fmt::Display;

use crate::error::{FormatError, Problem};

/// How far from 1 the length of a unit quaternion or vector may be.
pub const UNIT_TOLERANCE: f64 = 1e-3;

/// Collects the problems of one value.
#[derive(Debug, Default)]
pub struct Checks {
    problems: Vec<Problem>,
}

impl Checks {
    /// An empty collection: no problem found yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Ends the validation: `Ok` when no rule was broken, otherwise `Invalid` with every problem
    /// in the order found.
    ///
    /// # Errors
    ///
    /// `FormatError::Invalid` when a rule was broken.
    pub fn finish(self) -> Result<(), FormatError> {
        if self.problems.is_empty() {
            Ok(())
        } else {
            Err(FormatError::Invalid(self.problems))
        }
    }

    /// Records a problem at `path` unless `ok` holds.
    pub fn require(&mut self, ok: bool, path: impl Display, message: &'static str) {
        if !ok {
            self.problems.push(Problem {
                path: path.to_string(),
                message: message.to_owned(),
            });
        }
    }

    /// Every number is finite: not NaN, not infinite.
    pub fn finite(&mut self, path: impl Display, values: &[f32]) {
        self.require(values.iter().all(|v| v.is_finite()), path, "must be finite");
    }

    /// The number is finite and greater than 0.
    pub fn positive(&mut self, path: impl Display, value: f32) {
        self.require(
            value.is_finite() && value > 0.0,
            path,
            "must be positive and finite",
        );
    }

    /// The number is finite and at least 0.
    pub fn not_negative(&mut self, path: impl Display, value: f32) {
        self.require(
            value.is_finite() && value >= 0.0,
            path,
            "must not be negative and must be finite",
        );
    }

    /// The quaternion has length 1 within [`UNIT_TOLERANCE`].
    pub fn unit_quaternion(&mut self, path: impl Display, q: &[f32; 4]) {
        self.require(is_unit(q), path, "must be a unit quaternion");
    }

    /// The vector has length 1 within [`UNIT_TOLERANCE`].
    pub fn unit_vector(&mut self, path: impl Display, v: &[f32; 3]) {
        self.require(is_unit(v), path, "must be a unit vector");
    }

    /// The text is not empty.
    pub fn not_empty(&mut self, path: impl Display, text: &str) {
        self.require(!text.is_empty(), path, "must not be empty");
    }

    /// Names in a list are non-empty and unique. The path of a problem is
    /// `{list_path}[{index}].{key}`, so a duplicate is reported at the later entry.
    pub fn names<'a>(
        &mut self,
        list_path: impl Display,
        key: impl Display,
        names: impl IntoIterator<Item = &'a str>,
    ) {
        let mut seen = HashSet::new();
        for (index, name) in names.into_iter().enumerate() {
            let path = format_args!("{list_path}[{index}].{key}");
            self.not_empty(path, name);
            if !name.is_empty() {
                self.require(seen.insert(name), path, "must be unique within its list");
            }
        }
    }

    /// The text is a plain relative path: not empty, not absolute (also not `C:`), no `..`
    /// component and no backslash.
    pub fn relative_path(&mut self, path: impl Display, text: &str) {
        self.require(
            is_plain_relative(text),
            path,
            "must be a plain relative path",
        );
    }

    /// The text is a git commit: 40 lower-case hex digits.
    pub fn commit(&mut self, path: impl Display, text: &str) {
        self.require(
            is_lower_hex(text, 40),
            path,
            "must be 40 lower-case hex digits",
        );
    }

    /// The text is a SHA-256: 64 lower-case hex digits.
    pub fn sha256(&mut self, path: impl Display, text: &str) {
        self.require(
            is_lower_hex(text, 64),
            path,
            "must be 64 lower-case hex digits",
        );
    }

    /// Adds the problems of a nested value's validation with their paths below `prefix`. A path
    /// that is empty becomes `prefix` itself and one that starts with `[` is appended without a
    /// dot. An error that is not a list of problems becomes one problem at `prefix`.
    pub fn nested(&mut self, prefix: impl Display, result: Result<(), FormatError>) {
        match result {
            Ok(()) => {}
            Err(FormatError::Invalid(problems)) => {
                for problem in problems {
                    let path = match problem.path.as_str() {
                        "" => prefix.to_string(),
                        inner if inner.starts_with('[') => format!("{prefix}{inner}"),
                        inner => format!("{prefix}.{inner}"),
                    };
                    self.problems.push(Problem {
                        path,
                        message: problem.message,
                    });
                }
            }
            Err(_) => self.require(false, prefix, "is not valid"),
        }
    }
}

/// Whether the numbers form a vector of length 1 within [`UNIT_TOLERANCE`].
pub(crate) fn is_unit(parts: &[f32]) -> bool {
    let squares: f64 = parts.iter().map(|&p| f64::from(p) * f64::from(p)).sum();
    squares.is_finite() && (squares.sqrt() - 1.0).abs() <= UNIT_TOLERANCE
}

fn is_plain_relative(text: &str) -> bool {
    let drive = text.as_bytes().get(1) == Some(&b':') && text.as_bytes()[0].is_ascii_alphabetic();
    !text.is_empty()
        && !text.starts_with('/')
        && !drive
        && !text.contains('\\')
        && !text.split('/').any(|part| part == "..")
}

fn is_lower_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests;
