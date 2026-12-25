//! Writing the files of a run so that a killed run leaves no half file (§5.5 of the phase spec).
//!
//! New content goes to `<name>.part` beside the target, is flushed to the disk and then renamed.
//! [`replace_all`] does this for several files as one step: every `.part` file is complete before
//! the first rename, and when a rename fails, the files renamed before it get their old content.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// Why a file could not be read or written.
#[derive(Debug, thiserror::Error)]
#[error("cannot {action} `{}`: {source}", path.display())]
pub struct StoreError {
    /// What was tried: `read` or `write`.
    pub action: &'static str,
    /// The file.
    pub path: PathBuf,
    /// What the system said.
    pub source: io::Error,
}

/// A file and the content it is to have.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Target<'a> {
    pub(crate) path: &'a Path,
    pub(crate) bytes: &'a [u8],
}

/// A target whose content differs from what is on the disk.
struct Change<'a> {
    target: Target<'a>,
    /// The content before; `None` when there was no file.
    before: Option<Vec<u8>>,
}

/// The SHA-256 of `bytes` as lower-case hex.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            // Writing to a `String` cannot fail.
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// The path of `relative`, written with `/`, below `base`. It is joined part by part, so the
/// separators are those of the system.
pub(crate) fn below(base: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(base.to_path_buf(), |path, part| path.join(part))
}

/// The content of the file, or `None` when there is none.
pub(crate) fn read_if_there(path: &Path) -> Result<Option<Vec<u8>>, StoreError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(source) if source.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(failed("read", path, source)),
    }
}

/// Removes the `.part` file that a killed run left beside `path`, if there is one.
pub(crate) fn remove_left_over(path: &Path) {
    remove(&part_of(path));
}

/// Gives every target its content, in this order, and says for each whether it was written. A
/// file that has the content already is not touched.
///
/// # Errors
/// A [`StoreError`]; then every file has the content it had before.
pub(crate) fn replace_all(targets: &[Target<'_>]) -> Result<Vec<bool>, StoreError> {
    let mut changes = Vec::new();
    let mut written = Vec::new();
    for target in targets {
        let before = read_if_there(target.path)?;
        let differs = before.as_deref() != Some(target.bytes);
        written.push(differs);
        if differs {
            changes.push(Change {
                target: *target,
                before,
            });
        }
    }
    let result = changes
        .iter()
        .try_for_each(|change| write_part(change.target))
        .and_then(|()| rename_all(&changes));
    if result.is_err() {
        for change in &changes {
            remove_left_over(change.target.path);
        }
    }
    result.map(|()| written)
}

fn write_part(target: Target<'_>) -> Result<(), StoreError> {
    let part = part_of(target.path);
    let write = || {
        if let Some(folder) = part.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut file = File::create(&part)?;
        file.write_all(target.bytes)?;
        file.sync_all()
    };
    write().map_err(|source| failed("write", &part, source))
}

fn rename_all(changes: &[Change<'_>]) -> Result<(), StoreError> {
    for (index, change) in changes.iter().enumerate() {
        let path = change.target.path;
        if let Err(source) = fs::rename(part_of(path), path) {
            changes[..index].iter().for_each(undo);
            return Err(failed("write", path, source));
        }
        tracing::debug!(file = %path.display(), "written");
    }
    Ok(())
}

/// Gives a renamed file its old content back. The error that led here is the one to report, so a
/// failure is only logged; the next run finds the wrong hash and makes the file again.
fn undo(change: &Change<'_>) {
    let path = change.target.path;
    let result = match &change.before {
        Some(bytes) => fs::write(path, bytes),
        None => fs::remove_file(path),
    };
    if let Err(error) = result {
        tracing::warn!(file = %path.display(), %error, "the old content could not be restored");
    }
}

fn remove(path: &Path) {
    match fs::remove_file(path) {
        Ok(()) => tracing::debug!(file = %path.display(), "removed a left-over file"),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(file = %path.display(), %error, "a left-over file could not be removed");
        }
    }
}

/// `<name>.part` beside `path`.
fn part_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().map_or_else(OsString::new, OsString::from);
    name.push(".part");
    path.with_file_name(name)
}

fn failed(action: &'static str, path: &Path, source: io::Error) -> StoreError {
    StoreError {
        action,
        path: path.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target<'a>(path: &'a Path, bytes: &'a [u8]) -> Target<'a> {
        Target { path, bytes }
    }

    // AC: MP-03.4
    #[test]
    fn files_are_written_with_their_folders_and_the_same_content_is_left_alone() {
        let dir = tempfile::tempdir().expect("a folder");
        let (a, b) = (below(dir.path(), "x/y/a.txt"), dir.path().join("b.txt"));
        fs::write(&b, "same").expect("writes");
        let targets = [target(&a, b"new"), target(&b, b"same")];
        assert_eq!(replace_all(&targets).expect("writes"), [true, false]);
        assert_eq!(fs::read(&a).expect("reads"), b"new");
        assert!(!part_of(&a).exists());
        assert_eq!(replace_all(&targets).expect("writes"), [false, false]);
    }

    // AC: MP-03.4
    #[test]
    fn a_part_that_cannot_be_written_changes_no_file() {
        let dir = tempfile::tempdir().expect("a folder");
        let (a, b) = (dir.path().join("a.txt"), dir.path().join("b.txt"));
        fs::write(&a, "old").expect("writes");
        fs::create_dir(part_of(&b)).expect("a folder in the way");
        let error = replace_all(&[target(&a, b"new"), target(&b, b"new")]).expect_err("fails");
        assert!(error.to_string().contains("b.txt.part"), "{error}");
        assert_eq!(fs::read(&a).expect("reads"), b"old");
        assert!(!b.exists() && !part_of(&a).exists());
    }

    // AC: MP-03.4
    #[test]
    fn a_failed_rename_gives_the_earlier_files_their_old_content() {
        let dir = tempfile::tempdir().expect("a folder");
        let paths = ["old.txt", "none.txt", "last.txt"].map(|name| dir.path().join(name));
        fs::write(&paths[0], "old").expect("writes");
        let changes: Vec<Change<'_>> = paths
            .iter()
            .zip([Some(b"old".to_vec()), None, None])
            .map(|(path, before)| Change {
                target: target(path, b"new"),
                before,
            })
            .collect();
        // The last `.part` file is missing, so its rename fails.
        for change in &changes[..2] {
            write_part(change.target).expect("writes");
        }
        let error = rename_all(&changes).expect_err("fails");
        assert_eq!(error.path, paths[2]);
        assert_eq!(fs::read(&paths[0]).expect("reads"), b"old");
        assert!(!paths[1].exists());
    }

    // AC: MP-03.4
    #[test]
    fn the_hash_is_lower_case_hex() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
