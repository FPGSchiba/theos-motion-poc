//! The `results` check (`docs/gate.md` §1, MP-01.7): every `*.json` in `docs/results/`, at any
//! depth, is a valid results file of the contract (`docs/contracts/results.md`), and nothing else
//! is there but `.gitkeep` and the `answer.md` that MP-11.2 generates.
//!
//! It looks at the files git tracks and at new files git does not ignore. A tracked file that is
//! deleted on disk is no file any more. A link is a finding whatever it is called, because the
//! check would judge another file than the one that is committed.
//!
//! Findings name the file and the path of the key and never repeat a value, because the CI runner
//! reads commands from output. A key can be free text too, so `shown_path` leaves out every key
//! that is not a plain word, and the parser's own text is shown only for a missing key, whose name
//! is ours.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use motion_formats::{FormatError, results};

use crate::Result;
use crate::git::Git;
use crate::verdict::{Check, Finding, Verdict};

/// The folder of the results, repo-relative.
const RESULTS_DIR: &str = "docs/results";

/// The one Markdown file of the folder, relative to it.
const ANSWER: &str = "answer.md";

/// The file that keeps a folder in git while it is empty.
const PLACEHOLDER: &str = ".gitkeep";

const OTHER_FILE: &str = "only results files (`*.json`, in lower case) belong in `docs/results/`, \
     besides `.gitkeep` and the generated `docs/results/answer.md`";
const NOT_REGULAR: &str =
    "the path is a link or not a regular file: put the results file itself here";
const BAD_NAME: &str = "the name is not valid UTF-8, so the file cannot be judged: rename it";
const UNREADABLE: &str = "the file cannot be read, so it cannot be judged";

/// What is at a path of the folder.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Content {
    /// A regular file with these bytes.
    File(Vec<u8>),
    /// A link, a folder (a repository inside this one) or a special file.
    NotRegular,
    /// Something that cannot be read.
    Unreadable,
}

/// Checks the entries of `docs/results/`: each with its repo-relative path and what is there.
#[must_use]
pub fn check(entries: &[(String, Content)]) -> Verdict {
    let findings = entries
        .iter()
        .filter_map(|(path, content)| {
            judge(path, content).map(|(line, message)| Finding {
                file: Some(path.clone()),
                line,
                message,
            })
        })
        .collect();
    Verdict::with(Check::Results, findings)
}

/// What is wrong with the entry at `path`, with the line when it is known.
fn judge(path: &str, content: &Content) -> Option<(Option<u32>, String)> {
    let bytes = match content {
        Content::File(bytes) => bytes,
        Content::NotRegular => return Some((None, NOT_REGULAR.to_owned())),
        Content::Unreadable => return Some((None, UNREADABLE.to_owned())),
    };
    if !is_results_file(path) {
        return (!is_allowed_beside(path)).then(|| (None, OTHER_FILE.to_owned()));
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Some((None, "the file is not valid UTF-8".to_owned()));
    };
    results::load(text).err().map(|error| describe(&error))
}

/// Whether `path` is a file the contract decides about: `*.json`, in lower case.
fn is_results_file(path: &str) -> bool {
    file_name(path)
        .rsplit_once('.')
        .is_some_and(|(_, extension)| extension == "json")
}

/// Whether `path` may be in the folder without being a results file.
fn is_allowed_beside(path: &str) -> bool {
    file_name(path) == PLACEHOLDER || path.strip_prefix(RESULTS_DIR) == Some(&format!("/{ANSWER}"))
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The line and the message of a finding for `error`, without any value of the file.
fn describe(error: &FormatError) -> (Option<u32>, String) {
    match error {
        FormatError::WrongFormat { expected } => {
            (None, format!("format: the format is not `{expected}`"))
        }
        FormatError::UnsupportedVersion { format, .. } => (
            None,
            format!("version: this version of the `{format}` format is not supported"),
        ),
        FormatError::Parse {
            path,
            line,
            message,
        } => {
            // Any other text of the parser may quote the file.
            let what = if message.starts_with("missing field `") {
                message
            } else {
                "the key is unknown or given twice, or the text here is not what \
                 `docs/contracts/results.md` asks for"
            };
            (
                line.and_then(|line| u32::try_from(line).ok()),
                format!("{}: {what}", shown_path(path)),
            )
        }
        FormatError::Invalid(problems) => {
            let lines: Vec<String> = problems
                .iter()
                .map(|problem| format!("{}: {}", shown_path(&problem.path), problem.message))
                .collect();
            (None, lines.join("\n"))
        }
        // Reading a text gives neither of them; their own text can quote the system's.
        FormatError::Io(_) | FormatError::Incomplete { .. } => (None, UNREADABLE.to_owned()),
    }
}

/// The path of a key as a finding shows it. A key with a character that no key of the format has
/// becomes `?` as a whole: replacing the character alone would still repeat the file's text.
fn shown_path(path: &str) -> String {
    if path.is_empty() {
        return "the file".to_owned();
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '[' | ']' | '-');
    let keys: Vec<&str> = path
        .split('.')
        .map(|key| if key.chars().all(plain) { key } else { "?" })
        .collect();
    keys.join(".")
}

/// Runs the check on the repository at `root`.
///
/// # Errors
///
/// Fails when git cannot list the files, also when `root` is not a git work tree.
pub fn run(root: &Path) -> Result<Verdict> {
    let git = Git::new(root);
    let mut paths = git.tracked_files()?;
    paths.extend(git.untracked()?);
    paths.retain(|path| is_in_folder(path));
    paths.sort();
    paths.dedup();
    let (bad_names, paths): (Vec<String>, Vec<String>) = paths
        .into_iter()
        .partition(|path| path.contains(char::REPLACEMENT_CHARACTER));
    let entries: Vec<(String, Content)> = paths
        .into_iter()
        .filter_map(|path| read(&root.join(&path)).map(|content| (path, content)))
        .collect();
    let mut verdict = check(&entries);
    // Such a name was changed when git's output was read, so on disk it would look deleted.
    verdict
        .findings
        .extend(bad_names.into_iter().map(|path| Finding {
            file: Some(path),
            line: None,
            message: BAD_NAME.to_owned(),
        }));
    Ok(verdict)
}

/// Whether `path` is in the folder, or is the folder itself: git lists a link in its place so.
fn is_in_folder(path: &str) -> bool {
    path.strip_prefix(RESULTS_DIR)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// What is at `path`, or `None` when nothing is: a tracked file that was deleted.
fn read(path: &Path) -> Option<Content> {
    // The metadata of the path itself: a link is not followed.
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            Some(fs::read(path).map_or(Content::Unreadable, Content::File))
        }
        Ok(_) => Some(Content::NotRegular),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            None
        }
        Err(_) => Some(Content::Unreadable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // AC: MP-01.7
    #[test]
    fn a_path_shows_plain_keys_only() {
        for (path, shown) in [
            ("", "the file"),
            ("values[0].conditions", "values[0].conditions"),
            ("machine.max-force_2", "machine.max-force_2"),
            (
                "values[0].conditions.::error::boom",
                "values[0].conditions.?",
            ),
            ("a\n::error::b", "?"),
            ("machine.##[error]x", "machine.?"),
            ("l\u{e4}uft", "?"),
        ] {
            assert_eq!(shown_path(path), shown, "{path:?}");
        }
    }

    // AC: MP-01.7
    #[test]
    fn what_cannot_be_read_is_a_finding_without_the_text_of_the_system() {
        let entries = [
            ("docs/results/a.json".to_owned(), Content::Unreadable),
            ("docs/results/answer.md".to_owned(), Content::NotRegular),
        ];
        let messages: Vec<String> = check(&entries)
            .findings
            .into_iter()
            .map(|finding| finding.message)
            .collect();
        assert_eq!(messages, [UNREADABLE, NOT_REGULAR]);
    }
}
