//! The files in `data/` on this machine, at any depth, with their SHA-256.
//!
//! `data` itself may be a link to a folder, which is followed: worktrees can share their data. Below
//! it, a link to a file counts as the file, and a link to a folder is a finding and is not
//! followed. A name that is not UTF-8, a file that is not a regular file and a path that cannot be
//! read are findings too, and the scan goes on. Findings name the path and nothing else.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::verdict::Finding;
use crate::{Error, Result};

/// The folder that holds motion data, under the repository root.
pub const DATA_DIR: &str = "data";

/// The one file of `data/` that is not data.
const LICENCES_NAME: &str = "LICENSES.md";

const UNREADABLE: &str = "the path cannot be read, so its hash cannot be checked";
const NOT_REGULAR: &str = "the path is not a regular file (a pipe, a device or a socket)";

/// How much of a file is read at a time: clips can be large.
const CHUNK: usize = 64 * 1024;

/// A file in `data/`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DataFile {
    /// The path relative to `data/`, with `/`.
    pub path: String,
    /// The SHA-256 of the content, as lower-case hex.
    pub sha256: String,
}

/// The files of `data/` and the entries of it that the check cannot read.
#[derive(Debug, Default)]
pub struct Scan {
    /// The files, sorted by path.
    pub files: Vec<DataFile>,
    /// The paths that cannot be listed or followed, sorted.
    pub findings: Vec<Finding>,
}

/// Lists and hashes the files under `root/data`. A missing `data/` is no files.
///
/// # Errors
///
/// Fails only when `data/` itself cannot be read.
pub fn scan(root: &Path) -> Result<Scan> {
    let mut scan = Scan::default();
    let dir = root.join(DATA_DIR);
    match fs::metadata(&dir) {
        Ok(_) => walk(&dir, "", &mut scan)?,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {}
        Err(source) => return Err(Error::Io { path: dir, source }),
    }
    Ok(scan)
}

/// Reads the folder `dir`, whose path relative to `data/` is `prefix` (empty or ending in `/`).
///
/// What cannot be read below `data/` is a finding for that path, so one bad file does not hide the
/// findings about the others. A failure to read `data/` itself is an error.
fn walk(dir: &Path, prefix: &str, scan: &mut Scan) -> Result<()> {
    let listed = fs::read_dir(dir)
        .and_then(Iterator::collect::<std::io::Result<Vec<_>>>)
        .map_err(|source| Error::Io {
            path: dir.to_path_buf(),
            source,
        });
    let mut entries = match listed {
        Ok(entries) => entries,
        Err(error) if prefix.is_empty() => return Err(error),
        Err(_) => {
            scan.findings
                .push(problem(prefix.trim_end_matches('/'), UNREADABLE));
            return Ok(());
        }
    };
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            let lossy = format!("{prefix}{}", entry.file_name().to_string_lossy());
            scan.findings.push(problem(
                &lossy,
                "the name is not valid UTF-8, so no table entry can name it",
            ));
            continue;
        };
        let relative = format!("{prefix}{name}");
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            scan.findings.push(problem(&relative, UNREADABLE));
            continue;
        };
        if kind.is_dir() {
            walk(&path, &format!("{relative}/"), scan)?;
        } else if kind.is_file() {
            add_file(&path, relative, scan);
        } else if kind.is_symlink() {
            match fs::metadata(&path) {
                Ok(target) if target.is_file() => add_file(&path, relative, scan),
                Ok(target) if target.is_dir() => scan.findings.push(problem(
                    &relative,
                    "the path is a link to a folder, which is not followed: list the files itself",
                )),
                Ok(_) => scan.findings.push(problem(&relative, NOT_REGULAR)),
                Err(_) => scan.findings.push(problem(
                    &relative,
                    "the path is a link that cannot be followed",
                )),
            }
        } else {
            scan.findings.push(problem(&relative, NOT_REGULAR));
        }
    }
    Ok(())
}

fn add_file(path: &Path, relative: String, scan: &mut Scan) {
    if relative == LICENCES_NAME {
        return;
    }
    match sha256_of(path) {
        Ok(sha256) => scan.files.push(DataFile {
            path: relative,
            sha256,
        }),
        // The operating system's text quotes the path, so it is left out.
        Err(_) => scan.findings.push(problem(&relative, UNREADABLE)),
    }
}

fn problem(relative: &str, message: &str) -> Finding {
    Finding {
        file: Some(format!("{DATA_DIR}/{relative}")),
        line: None,
        message: message.to_owned(),
    }
}

/// The SHA-256 of the file at `path` as lower-case hex, read in chunks.
fn sha256_of(path: &Path) -> Result<String> {
    let io = |source| Error::Io {
        path: path.to_path_buf(),
        source,
    };
    let mut file = File::open(path).map_err(io)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; CHUNK];
    loop {
        let read = file.read(&mut buffer).map_err(io)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex(&hasher.finalize()))
}

/// `bytes` as lower-case hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        // Writing to a `String` cannot fail.
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    // AC: MP-00.9
    #[test]
    fn it_lists_files_at_any_depth_with_their_hash_and_leaves_out_the_table() -> TestResult {
        let dir = tempfile::tempdir()?;
        let data = dir.path().join("data");
        fs::create_dir_all(data.join("a/b"))?;
        fs::write(data.join("LICENSES.md"), "table")?;
        fs::write(data.join("a/b/c.bvh"), "abc")?;
        fs::write(data.join("z.bin"), "")?;
        // Only the top-level table is the table.
        fs::write(data.join("a/LICENSES.md"), "abc")?;
        let scan = scan(dir.path())?;
        let found: Vec<(&str, &str)> = scan
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.sha256.as_str()))
            .collect();
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(
            found,
            [("a/LICENSES.md", ABC), ("a/b/c.bvh", ABC), ("z.bin", empty)]
        );
        assert_eq!(scan.findings, []);
        Ok(())
    }

    // AC: MP-00.9
    #[test]
    fn a_missing_data_folder_has_no_files() -> TestResult {
        let dir = tempfile::tempdir()?;
        let scan = scan(dir.path())?;
        assert!(scan.files.is_empty() && scan.findings.is_empty());
        Ok(())
    }

    // AC: MP-00.9
    #[test]
    fn a_file_larger_than_a_chunk_is_hashed_whole() -> TestResult {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("big.bin");
        fs::write(&path, vec![b'a'; CHUNK * 2 + 1])?;
        let mut whole = Sha256::new();
        whole.update(vec![b'a'; CHUNK * 2 + 1]);
        let expected = hex(&whole.finalize());
        assert_eq!(sha256_of(&path)?, expected);
        Ok(())
    }

    // AC: MP-00.9
    #[cfg(unix)]
    #[test]
    fn links_count_as_files_but_links_to_folders_are_findings() -> TestResult {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir()?;
        let data = dir.path().join("data");
        fs::create_dir_all(data.join("real"))?;
        fs::write(data.join("real/f.bin"), "abc")?;
        symlink(data.join("real/f.bin"), data.join("link.bin"))?;
        symlink(data.join("real"), data.join("dir-link"))?;
        symlink(data.join("nowhere"), data.join("broken"))?;
        let scan = scan(dir.path())?;
        let paths: Vec<&str> = scan.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["link.bin", "real/f.bin"]);
        assert_eq!(scan.files[0].sha256, ABC);
        let flagged: Vec<Option<&str>> = scan.findings.iter().map(|f| f.file.as_deref()).collect();
        assert_eq!(flagged, [Some("data/broken"), Some("data/dir-link")]);
        Ok(())
    }

    // AC: MP-00.9
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_that_is_not_utf8_is_a_finding_not_a_crash() -> TestResult {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let dir = tempfile::tempdir()?;
        let data = dir.path().join("data");
        fs::create_dir_all(&data)?;
        fs::write(data.join(OsStr::from_bytes(b"bad\xff.bvh")), "abc")?;
        let scan = scan(dir.path())?;
        assert!(scan.files.is_empty());
        assert_eq!(scan.findings.len(), 1);
        Ok(())
    }

    // AC: MP-00.9
    #[cfg(unix)]
    #[test]
    fn a_data_link_to_a_folder_is_followed() -> TestResult {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir()?;
        let shared = dir.path().join("shared");
        fs::create_dir_all(&shared)?;
        fs::write(shared.join("f.bin"), "abc")?;
        symlink(&shared, dir.path().join("data"))?;
        let scan = scan(dir.path())?;
        let paths: Vec<&str> = scan.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["f.bin"]);
        Ok(())
    }

    // AC: MP-00.9
    #[cfg(unix)]
    #[test]
    fn a_pipe_is_a_finding_and_an_unreadable_file_hides_nothing() -> TestResult {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir()?;
        let data = dir.path().join("data");
        fs::create_dir_all(&data)?;
        let made = std::process::Command::new("mkfifo")
            .arg(data.join("pipe"))
            .status()?;
        assert!(made.success(), "mkfifo failed");
        fs::write(data.join("locked.bin"), "abc")?;
        fs::set_permissions(data.join("locked.bin"), fs::Permissions::from_mode(0o000))?;
        fs::write(data.join("ok.bin"), "abc")?;
        let scan = scan(dir.path())?;
        let readable = File::open(data.join("locked.bin")).is_ok();
        let flagged: Vec<(Option<&str>, &str)> = scan
            .findings
            .iter()
            .map(|f| (f.file.as_deref(), f.message.as_str()))
            .collect();
        let paths: Vec<&str> = scan.files.iter().map(|f| f.path.as_str()).collect();
        assert!(
            flagged.contains(&(Some("data/pipe"), NOT_REGULAR)),
            "{flagged:?}"
        );
        assert!(paths.contains(&"ok.bin"), "{paths:?}");
        if !readable {
            assert!(
                flagged.contains(&(Some("data/locked.bin"), UNREADABLE)),
                "{flagged:?}"
            );
        }
        Ok(())
    }
}
