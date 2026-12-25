//! What a command will write, declared before it does anything, and the one check of it.
//!
//! A command lists its files and the folders it creates in [`Outputs`] and calls
//! [`Outputs::check`] before a long run, so that the run cannot end in a path that cannot be
//! written.

use std::fmt;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, bail};

/// A path a command writes, with the option or the kind of file it stands for.
#[derive(Debug, Clone)]
pub struct Output {
    role: &'static str,
    /// The path to write to: absolute, without `.` components and without a separator at its end.
    pub path: PathBuf,
    /// The path to compare: links in the part that exists are followed.
    real: PathBuf,
}

impl Output {
    /// `path`, given for `role`, such as `--out`.
    ///
    /// # Errors
    /// A path that cannot be made absolute, such as an empty one, or that has `..` after a folder
    /// that does not exist.
    pub fn new(role: &'static str, path: &Path) -> anyhow::Result<Self> {
        let absolute = std::path::absolute(path)
            .with_context(|| format!("cannot make {role} ({}) absolute", path.display()))?;
        let path: PathBuf = absolute.components().collect();
        let real =
            real(&path).with_context(|| format!("cannot use {role} ({})", path.display()))?;
        Ok(Self { role, path, real })
    }

    /// The file `name` in this folder.
    ///
    /// # Errors
    /// Those of [`Output::new`].
    pub fn file(&self, role: &'static str, name: &str) -> anyhow::Result<Self> {
        Self::new(role, &self.path.join(name))
    }

    /// Whether this file is `other` or lies above it. Case does not count, since on Windows and
    /// macOS it makes no other file.
    fn is_in_the_way_of(&self, other: &Self) -> bool {
        folded(&other.real).starts_with(folded(&self.real))
    }
}

impl fmt::Display for Output {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.role, self.path.display())
    }
}

/// Everything a command will write.
#[derive(Debug, Clone, Default)]
pub struct Outputs {
    /// The files; none may exist.
    pub files: Vec<Output>,
    /// The folders that are created with those above them where they are missing.
    pub folders: Vec<Output>,
}

impl Outputs {
    /// Refuses what could not be written, without touching anything.
    ///
    /// # Errors
    /// A file that is listed twice, exists, lies in the place of another file or folder, or whose
    /// folder neither exists nor is created; a folder that is or lies below something else.
    pub fn check(&self) -> anyhow::Result<()> {
        for (index, file) in self.files.iter().enumerate() {
            self.check_place(index, file)?;
        }
        for folder in &self.folders {
            check_folder(folder)?;
        }
        for file in &self.files {
            self.check_file(file)?;
        }
        Ok(())
    }

    /// Compares `file`, the one at `index`, with everything else in the list.
    fn check_place(&self, index: usize, file: &Output) -> anyhow::Result<()> {
        let files = self.files.iter().enumerate();
        let others = files.filter_map(|(i, other)| (i != index).then_some(other));
        // The folders first: they are options, which say more than the names of the files in them.
        for other in self.folders.iter().chain(others) {
            if !file.is_in_the_way_of(other) {
                continue;
            }
            if other.is_in_the_way_of(file) {
                bail!("{file} is also {other}");
            }
            bail!("{file} is a file, but {other} needs a folder there");
        }
        Ok(())
    }

    fn check_file(&self, file: &Output) -> anyhow::Result<()> {
        // Also a link that leads nowhere is something.
        if file.path.symlink_metadata().is_ok() {
            bail!("{file} exists already: it is not overwritten");
        }
        let is_made = |parent: &Path| self.folders.iter().any(|f| f.real.starts_with(parent));
        match (file.path.parent(), file.real.parent()) {
            (Some(parent), Some(real)) if !parent.is_dir() && !is_made(real) => bail!(
                "cannot write {file}: the folder {} does not exist",
                parent.display()
            ),
            _ => Ok(()),
        }
    }
}

/// Refuses a folder that cannot be created: the nearest thing that exists at it or above it is no
/// folder.
fn check_folder(folder: &Output) -> anyhow::Result<()> {
    let nearest = folder
        .path
        .ancestors()
        .find(|path| path.symlink_metadata().is_ok());
    match nearest {
        Some(found) if !found.is_dir() => {
            let what = if found.is_file() {
                "a file"
            } else {
                "not a folder"
            };
            bail!("cannot use {folder}: {} is {what}", found.display())
        }
        _ => Ok(()),
    }
}

/// The absolute `path` with the links in the part that exists followed.
fn real(path: &Path) -> anyhow::Result<PathBuf> {
    let found = path
        .ancestors()
        .find(|path| path.exists())
        .context("nothing above it exists")?;
    let missing = path.strip_prefix(found)?;
    if missing.components().any(|c| c == Component::ParentDir) {
        bail!("`..` follows a folder that does not exist");
    }
    let found = found
        .canonicalize()
        .with_context(|| format!("cannot resolve {}", found.display()))?;
    // Joining nothing would add a separator.
    Ok(found.components().chain(missing.components()).collect())
}

/// `path` in lower case, for comparisons only.
fn folded(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().to_lowercase())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// The check of `files` and `folders` below `root`, with the roles `file 0`, `folder 0`, ….
    fn check(root: &Path, files: &[&str], folders: &[&str]) -> anyhow::Result<()> {
        let listed = |roles: [&'static str; 2], names: &[&str]| {
            let named = roles.into_iter().zip(names);
            named
                .map(|(role, name)| Output::new(role, &root.join(name)))
                .collect::<anyhow::Result<Vec<_>>>()
        };
        Outputs {
            files: listed(["file 0", "file 1"], files)?,
            folders: listed(["folder 0", "folder 1"], folders)?,
        }
        .check()
    }

    /// Checks that the message of `result` has every one of `words`.
    fn refused(result: anyhow::Result<()>, words: &[&str]) {
        let text = format!("{:#}", result.expect_err("it is refused"));
        for word in words {
            assert!(text.contains(word), "`{word}` is not in: {text}");
        }
    }

    // `a` is the first path; the others are equal to it, below, deeper below and above it. Only
    // the root exists.
    const RELATIONS: [(&str, &str); 4] = [
        ("equal", "s/a"),
        ("below", "s/a/b"),
        ("deeper below", "s/a/b/c"),
        ("above", "s"),
    ];

    #[test]
    fn every_pair_of_roles_in_every_relation() -> TestResult {
        let root = tempfile::tempdir()?;
        let root = root.path();
        for (relation, other) in RELATIONS {
            // Two files: one is always in the way of the other.
            for files in [["s/a", other], [other, "s/a"]] {
                refused(check(root, &files, &[]), &["file 0 (", "file 1 ("]);
            }
            // A file and a folder: only the folder above the file is fine.
            let result = check(root, &["s/a"], &[other]);
            if relation == "above" {
                result?;
            } else {
                refused(result, &["file 0 (", "folder 0 ("]);
            }
            // Two folders are always fine.
            check(root, &[], &["s/a", other])?;
            check(root, &[], &[other, "s/a"])?;
        }
        Ok(())
    }

    #[test]
    fn a_file_needs_a_folder_that_exists_or_is_created() -> TestResult {
        let root = tempfile::tempdir()?;
        let root = root.path();
        fs::create_dir(root.join("there"))?;
        check(root, &["o", "there/o"], &[])?;
        refused(
            check(root, &["new/o"], &[]),
            &["file 0 (", "does not exist"],
        );
        // The created folder and the missing ones above it, of either folder.
        check(root, &["new/o", "new/rec/o"], &["new/rec"])?;
        check(root, &["new/o"], &["other", "new"])?;
        // A folder below the created one, or next to it, is never made.
        for file in ["new/rec/sub/o", "new/rec/sub/deeper/o", "new/record/o"] {
            refused(
                check(root, &[file], &["new/rec"]),
                &["file 0 (", "does not exist"],
            );
        }
        Ok(())
    }

    #[test]
    fn a_file_that_exists_is_refused() -> TestResult {
        let root = tempfile::tempdir()?;
        fs::write(root.path().join("o"), "keep")?;
        fs::create_dir(root.path().join("folder"))?;
        for file in ["o", "folder"] {
            let result = check(root.path(), &["new", file], &[]);
            refused(result, &["file 1 (", "exists already"]);
        }
        Ok(())
    }

    #[test]
    fn a_folder_needs_a_folder_as_the_nearest_thing_that_exists() -> TestResult {
        let root = tempfile::tempdir()?;
        let root = root.path();
        fs::create_dir(root.join("there"))?;
        fs::write(root.join("file"), "keep")?;
        check(root, &[], &["there", "there/new/deeper"])?;
        for folder in ["file", "file/sub", "file/sub/deeper"] {
            let result = check(root, &[], &["there", folder]);
            refused(result, &["folder 1 (", "is a file"]);
        }
        Ok(())
    }

    #[test]
    fn one_place_written_in_two_ways_is_one() -> TestResult {
        let root = tempfile::tempdir()?;
        let root = root.path();
        fs::create_dir(root.join("there"))?;
        for other in ["./there/o", "there/../there/o", "there/o/", "there/O"] {
            refused(check(root, &["there/o", other], &[]), &["is also"]);
        }
        let relative = Output::new("--out", Path::new("./a/b/"))?;
        assert_eq!(relative.path, std::env::current_dir()?.join("a").join("b"));
        assert!(!relative.path.to_string_lossy().ends_with(['/', '\\']));
        Ok(())
    }

    // Windows takes `..` out of a path before it looks at the disk, and lets only some users make
    // links.
    #[cfg(unix)]
    #[test]
    fn links_are_followed_and_a_dangling_one_is_in_the_way() -> TestResult {
        use std::os::unix::fs::symlink;

        let root = tempfile::tempdir()?;
        let root = root.path();
        fs::create_dir(root.join("there"))?;
        symlink(root.join("there"), root.join("link"))?;
        symlink(root.join("nowhere"), root.join("dangling"))?;
        refused(check(root, &["there/o", "link/o"], &[]), &["is also"]);
        refused(check(root, &["dangling"], &[]), &["exists already"]);
        for folder in ["dangling", "dangling/sub"] {
            refused(check(root, &[], &[folder]), &["not a folder"]);
        }
        refused(check(root, &["new/../o"], &["new"]), &["file 0 (", "`..`"]);
        Ok(())
    }
}
