//! Replacing the files of an earlier run, and only those.

use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::Path;

use anyhow::{Context, bail};
use motion_compare::answer::FIRST_LINE;
use motion_compare::report::is_report;
use motion_formats::results;

/// Refuses a file at `path` that is no report of `motion compare`. No file is fine.
///
/// # Errors
/// Such a file, or one that cannot be read.
pub fn check_report(path: &Path) -> anyhow::Result<()> {
    let Some(bytes) = existing(path)? else {
        return Ok(());
    };
    let text = str::from_utf8(&bytes).ok();
    let results = text.and_then(|text| results::load(text).ok());
    if results.is_some_and(|results| is_report(&results)) {
        return Ok(());
    }
    bail!(
        "--out ({}) is no report of `motion compare`: it is not replaced",
        path.display()
    )
}

/// Refuses a file at `path` that does not begin with the first line of the answer. No file is
/// fine, and so is a line that ends as on Windows, since git may check it out that way.
///
/// # Errors
/// Such a file, or one that cannot be read.
pub fn check_answer(path: &Path) -> anyhow::Result<()> {
    let Some(bytes) = existing(path)? else {
        return Ok(());
    };
    let line = bytes.split(|byte| *byte == b'\n').next().unwrap_or(&[]);
    if line.strip_suffix(b"\r").unwrap_or(line) == FIRST_LINE.as_bytes() {
        return Ok(());
    }
    bail!(
        "--answer ({}) is no answer of `motion compare`: it is not replaced",
        path.display()
    )
}

/// The bytes of the file at `path`, if there is one.
fn existing(path: &Path) -> anyhow::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

/// Writes `text` to a file beside `path` and renames it, so that `path` holds the old text or the
/// new one, never a part. After a failure the file beside it is gone.
///
/// # Errors
/// A file that cannot be written or renamed.
pub fn replace(path: &Path, text: &str) -> anyhow::Result<()> {
    write_beside(path, text).with_context(|| format!("cannot write {}", path.display()))
}

fn write_beside(path: &Path, text: &str) -> anyhow::Result<()> {
    let folder = path.parent().context("it has no folder")?;
    let mut file = tempfile::Builder::new()
        .prefix(".motion-compare-")
        // `tempfile` itself makes files that only their owner may read; a rename keeps that.
        .make_in(folder, |path| File::create_new(path))?;
    file.write_all(text.as_bytes())?;
    // This closes the file: Windows does not rename an open one.
    let renamed = file.into_temp_path().persist(path);
    // The whole error owns the file beside `path` and would keep it.
    renamed.map_err(|failed| failed.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn a_file_is_made_or_replaced_and_nothing_else_is_left() -> TestResult {
        let root = tempfile::tempdir()?;
        let path = root.path().join("answer.md");
        for text in ["a long first text\n", "second\n"] {
            replace(&path, text)?;
            assert_eq!(fs::read_to_string(&path)?, text);
            assert_eq!(fs::read_dir(root.path())?.count(), 1);
        }
        Ok(())
    }

    #[test]
    fn a_failing_rename_leaves_what_was_there() -> TestResult {
        let root = tempfile::tempdir()?;
        // A folder with content cannot be replaced by a file on any system.
        let path = root.path().join("answer.md");
        fs::create_dir(&path)?;
        fs::write(path.join("inside"), "keep")?;
        let error = replace(&path, "new").expect_err("a folder is there");
        assert!(format!("{error:#}").contains("answer.md"), "{error:#}");
        assert_eq!(fs::read_to_string(path.join("inside"))?, "keep");
        assert_eq!(fs::read_dir(root.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn only_an_answer_or_nothing_may_be_replaced() -> TestResult {
        let root = tempfile::tempdir()?;
        let path = root.path().join("answer.md");
        check_answer(&path)?;
        for end in ["", "\r", "\n", "\r\n", "\nmore\n", "\r\nmore\r\n"] {
            fs::write(&path, format!("{FIRST_LINE}{end}"))?;
            check_answer(&path)?;
        }
        for text in [
            String::new(),
            format!("{FIRST_LINE} more\n"),
            format!(" {FIRST_LINE}\n"),
            format!("\n{FIRST_LINE}\n"),
        ] {
            fs::write(&path, &text)?;
            let error = check_answer(&path).expect_err("not ours");
            assert!(error.to_string().contains("answer.md"), "{error}");
        }
        Ok(())
    }

    #[test]
    fn what_is_no_results_file_is_no_report() -> TestResult {
        let root = tempfile::tempdir()?;
        let path = root.path().join("comparison.json");
        check_report(&path)?;
        for bytes in [&b""[..], b"{}", b"\xff\xfe"] {
            fs::write(&path, bytes)?;
            let error = check_report(&path).expect_err("not ours");
            assert!(error.to_string().contains("comparison.json"), "{error}");
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn others_may_read_the_file_as_any_other() -> TestResult {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir()?;
        let (path, plain) = (root.path().join("answer.md"), root.path().join("plain"));
        replace(&path, "text")?;
        fs::write(&plain, "text")?;
        let mode = |path: &Path| fs::metadata(path).map(|data| data.permissions().mode());
        assert_eq!(mode(&path)?, mode(&plain)?);
        Ok(())
    }
}
