//! The error type of every format, and the problems an `Invalid` error lists.

use std::fmt;

use crate::envelope::{Format, versions_read};
use crate::scene::Scene;

/// One broken rule of a file: where it is and what is wrong.
///
/// The message is fixed text of ours. It never repeats a value from the file, so a hostile file
/// cannot put text of its own into a log line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// Where the problem is, as the parser names paths: `parts[3].shape.Capsule.radius`. Empty for
    /// the value as a whole.
    pub path: String,
    /// What is wrong with it.
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

/// Why a file or a value was refused.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    /// The file says it is another format than the one asked for.
    #[error("wrong format: expected `{expected}`")]
    WrongFormat {
        /// The `format` key this loader accepts.
        expected: &'static str,
    },
    /// The file is of a version this build does not read. There is no migration.
    #[error(
        "version {version} of the `{format}` format is not supported{}",
        read_note(format)
    )]
    UnsupportedVersion {
        /// The `format` key of the file.
        format: &'static str,
        /// The version the file has.
        version: u32,
    },
    /// The text is not valid for the format; parsing stops at the first error.
    ///
    /// Unlike a [`Problem`], the path and the message come from the parser and may hold key names
    /// from the file: do not log them where a hostile file's text must not appear.
    #[error("{}", parse_message(path, *line, message))]
    Parse {
        /// Path of the key the parser was reading; empty at the top.
        path: String,
        /// Line of the error, where the parser knows it (counted from 1).
        line: Option<usize>,
        /// What the parser said.
        message: String,
    },
    /// The file parses but breaks rules; every broken rule is listed.
    #[error("{}", problem_list(.0))]
    Invalid(Vec<Problem>),
    /// A file or stream could not be read or written.
    #[error("input or output failed: {0}")]
    Io(#[from] std::io::Error),
    /// An episode stream ends before its end record.
    #[error("the episode is incomplete after {steps} steps")]
    Incomplete {
        /// Steps read before the stream ended.
        steps: u32,
    },
}

/// Says which versions are read, for the one format that reads more than one. Every other format
/// reads only version 1, and its message stays short.
fn read_note(format: &str) -> String {
    if format == Scene::NAME {
        format!(", only {}", versions_read::<Scene>())
    } else {
        String::new()
    }
}

fn parse_message(path: &str, line: Option<usize>, message: &str) -> String {
    let at = if path.is_empty() { "the file" } else { path };
    match line {
        Some(line) => format!("{at} (line {line}): {message}"),
        None => format!("{at}: {message}"),
    }
}

fn problem_list(problems: &[Problem]) -> String {
    let lines: Vec<String> = problems.iter().map(ToString::to_string).collect();
    format!("{} problems: {}", problems.len(), lines.join("; "))
}
