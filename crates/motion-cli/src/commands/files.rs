//! The files a command writes: nothing is overwritten, and either all of them are there or none.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};

/// A file to write: its path and its whole text.
#[derive(Debug, Clone)]
pub struct NewFile {
    pub path: PathBuf,
    pub text: String,
}

/// Fails before a long run for what would fail after it: an `out` that exists, and a folder for it
/// that is missing. The folder of `out` may be missing only when the command creates it: it is one
/// of the `created` folders or above one of them, since only those and the folders above them are
/// made.
///
/// # Errors
/// An `out` that exists or has no folder.
pub fn check_out(out: &Path, created: &[&Path]) -> anyhow::Result<()> {
    refuse_existing(out)?;
    let is_made = |parent: &Path| created.iter().any(|folder| folder.starts_with(parent));
    let parent = out.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent.filter(|p| !p.is_dir() && !is_made(p)) {
        bail!(
            "cannot write {}: the folder {} does not exist",
            out.display(),
            parent.display()
        );
    }
    Ok(())
}

/// `path` made absolute without touching the file system; `.` components are gone. Paths are
/// compared in this form, so that `./runs/x` and `runs/x` are one.
///
/// # Errors
/// A path that cannot be made absolute, such as an empty one.
pub fn absolute(path: &Path) -> anyhow::Result<PathBuf> {
    std::path::absolute(path).with_context(|| format!("cannot make {} absolute", path.display()))
}

/// Fails before a long run for a folder that [`write_all`] could not create: `folder` or the
/// nearest folder above it that exists must not be a file. A folder that is missing is fine.
///
/// # Errors
/// A file where the folder is, or on the way to it.
pub fn check_folder(folder: &Path) -> anyhow::Result<()> {
    let nearest = folder
        .ancestors()
        .find(|path| !path.as_os_str().is_empty() && path.exists());
    match nearest {
        Some(found) if !found.is_dir() => bail!(
            "cannot use the folder {}: {} is a file",
            folder.display(),
            found.display()
        ),
        _ => Ok(()),
    }
}

/// Refuses a path where something is, also a link that leads nowhere.
fn refuse_existing(path: &Path) -> anyhow::Result<()> {
    if path.symlink_metadata().is_ok() {
        bail!("{} exists already: it is not overwritten", path.display());
    }
    Ok(())
}

/// Writes `files` in order, each with `create_new`, after creating the folders in `folders`.
///
/// Before anything is created, every file is checked: if one exists, nothing is written.
///
/// When anything fails, the files and the folders that this call created are removed again, and
/// the error names the file or folder that failed. A file that was there before is never
/// changed or removed.
///
/// # Errors
/// A folder that cannot be created, a file that exists or cannot be written.
pub fn write_all(folders: &[&Path], files: &[NewFile]) -> anyhow::Result<()> {
    for file in files {
        refuse_existing(&file.path)?;
    }
    let mut made = Made::default();
    let result = write_into(&mut made, folders, files);
    if result.is_err() {
        made.remove();
    }
    result
}

/// What a call of [`write_all`] created, to remove it again.
#[derive(Debug, Default)]
struct Made {
    files: Vec<PathBuf>,
    /// In the order of their creation.
    folders: Vec<PathBuf>,
}

impl Made {
    fn remove(&self) {
        for file in &self.files {
            // Best effort: the error that led here is the one to report.
            if let Err(error) = fs::remove_file(file) {
                tracing::warn!("cannot remove {}: {error}", file.display());
            }
        }
        // `remove_dir` refuses a folder with content, so nothing that was there is lost.
        for folder in self.folders.iter().rev() {
            if let Err(error) = fs::remove_dir(folder) {
                tracing::warn!("cannot remove {}: {error}", folder.display());
            }
        }
    }
}

fn write_into(made: &mut Made, folders: &[&Path], files: &[NewFile]) -> anyhow::Result<()> {
    for folder in folders {
        create_folder(made, folder)?;
    }
    for file in files {
        write_new(made, file)?;
    }
    Ok(())
}

/// Creates `folder` and the folders above it that are missing.
fn create_folder(made: &mut Made, folder: &Path) -> anyhow::Result<()> {
    let mut missing: Vec<&Path> = folder.ancestors().take_while(|p| !p.exists()).collect();
    missing.reverse();
    for path in missing {
        if path.as_os_str().is_empty() {
            continue;
        }
        fs::create_dir(path)
            .with_context(|| format!("cannot create the folder {}", path.display()))?;
        made.folders.push(path.to_path_buf());
    }
    if !folder.is_dir() {
        bail!("{} is not a folder", folder.display());
    }
    Ok(())
}

fn write_new(made: &mut Made, file: &NewFile) -> anyhow::Result<()> {
    let path = &file.path;
    let mut open = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("cannot create {}", path.display()))?;
    made.files.push(path.clone());
    open.write_all(file.text.as_bytes())
        .with_context(|| format!("cannot write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(folder: &Path, name: &str, text: &str) -> NewFile {
        NewFile {
            path: folder.join(name),
            text: text.to_owned(),
        }
    }

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn writes_the_files_and_creates_the_folders() -> TestResult {
        let root = tempfile::tempdir()?;
        let reports = root.path().join("a").join("b");
        let files = [
            file(&reports, "x.json", "x"),
            file(root.path(), "out.json", "out"),
        ];
        write_all(&[&reports], &files)?;
        assert_eq!(fs::read_to_string(reports.join("x.json"))?, "x");
        assert_eq!(fs::read_to_string(root.path().join("out.json"))?, "out");
        Ok(())
    }

    #[test]
    fn an_existing_file_stops_everything_before_a_folder_is_made() -> TestResult {
        let root = tempfile::tempdir()?;
        let reports = root.path().join("new");
        fs::write(root.path().join("out.json"), "keep")?;
        let files = [
            file(&reports, "x.json", "x"),
            file(root.path(), "out.json", "out"),
        ];
        let error = write_all(&[&reports], &files).expect_err("out.json exists");
        assert!(format!("{error:#}").contains("out.json"), "{error:#}");
        assert!(!reports.exists());
        Ok(())
    }

    #[test]
    fn a_failing_write_removes_the_earlier_files_and_new_folders() -> TestResult {
        let root = tempfile::tempdir()?;
        let reports = root.path().join("new").join("reports");
        let files = [
            file(&reports, "x.json", "x"),
            file(&root.path().join("missing"), "out.json", "out"),
        ];
        let error = write_all(&[&reports], &files).expect_err("no folder for out.json");
        assert!(format!("{error:#}").contains("out.json"), "{error:#}");
        assert!(!root.path().join("new").exists());
        Ok(())
    }

    #[test]
    fn a_folder_that_was_there_stays_with_its_content() -> TestResult {
        let root = tempfile::tempdir()?;
        let reports = root.path().join("reports");
        fs::create_dir(&reports)?;
        fs::write(reports.join("old.json"), "old")?;
        let files = [
            file(&reports, "x.json", "x"),
            file(&root.path().join("missing"), "out.json", "out"),
        ];
        let error = write_all(&[&reports], &files).expect_err("no folder for out.json");
        assert!(format!("{error:#}").contains("out.json"), "{error:#}");
        let mut names: Vec<_> = fs::read_dir(&reports)?
            .map(|e| e.map(|e| e.file_name()))
            .collect::<Result<_, _>>()?;
        names.sort();
        assert_eq!(names, ["old.json"]);
        Ok(())
    }

    #[test]
    fn a_folder_that_is_a_file_is_refused() -> TestResult {
        let root = tempfile::tempdir()?;
        let blocked = root.path().join("reports");
        fs::write(&blocked, "a file")?;
        let error = write_all(&[&blocked], &[]).expect_err("not a folder");
        assert!(format!("{error:#}").contains("reports"), "{error:#}");
        assert_eq!(fs::read_to_string(&blocked)?, "a file");
        Ok(())
    }

    #[test]
    fn a_folder_that_can_be_made_is_accepted() -> TestResult {
        let root = tempfile::tempdir()?;
        check_folder(root.path())?;
        check_folder(&root.path().join("a").join("b"))?;
        fs::create_dir(root.path().join("c"))?;
        check_folder(&root.path().join("c"))?;
        Ok(())
    }

    #[test]
    fn a_file_in_the_place_of_the_folder_or_above_it_is_refused() -> TestResult {
        let root = tempfile::tempdir()?;
        let file = root.path().join("reports");
        fs::write(&file, "a file")?;
        for folder in [
            file.clone(),
            file.join("sub"),
            file.join("sub").join("deeper"),
        ] {
            let error = check_folder(&folder).expect_err("a file is in the way");
            let text = format!("{error:#}");
            assert!(text.contains("is a file"), "{text}");
            assert!(text.contains("reports"), "{text}");
        }
        assert_eq!(fs::read_to_string(&file)?, "a file");
        Ok(())
    }

    #[test]
    fn an_out_below_a_created_folder_needs_that_folder_not_deeper_ones() -> TestResult {
        let root = tempfile::tempdir()?;
        let created = root.path().join("rec");
        let created = created.as_path();
        // The created folder itself, and one above it that is made on the way.
        check_out(&created.join("out.json"), &[created])?;
        check_out(
            &root.path().join("x").join("out.json"),
            &[&root.path().join("x").join("y")],
        )?;
        // A folder below the created one is never made.
        let error = check_out(&created.join("sub").join("out.json"), &[created])
            .expect_err("sub is not made");
        assert!(format!("{error:#}").contains("sub"), "{error:#}");
        // Nothing is created: a missing folder is refused.
        assert!(check_out(&created.join("out.json"), &[]).is_err());
        // Either of two created folders will do.
        let other = root.path().join("other");
        check_out(&other.join("out.json"), &[created, &other])?;
        Ok(())
    }

    #[test]
    fn paths_are_made_absolute_without_dots() -> TestResult {
        assert_eq!(absolute(Path::new("./a/b"))?, absolute(Path::new("a/b"))?);
        assert!(absolute(Path::new("a"))?.is_absolute());
        Ok(())
    }
}
