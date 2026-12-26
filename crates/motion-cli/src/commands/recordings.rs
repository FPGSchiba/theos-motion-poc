//! Episodes a command records while it runs, and their removal when the command fails afterwards:
//! the files it recorded and the folders the recorders made, never what was there before.

use std::path::{Path, PathBuf};

/// Runs and then writes; when either fails, the `episodes` that `run` recorded and the folders it
/// made are removed again.
pub fn all_or_nothing<T>(
    made: &Recordings,
    episodes: &[PathBuf],
    run: impl FnOnce() -> anyhow::Result<T>,
    write: impl FnOnce(T) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    run().and_then(write).inspect_err(|_| made.remove(episodes))
}

/// What the recorders may create: the folders that were missing before the run.
pub struct Recordings {
    missing: Vec<PathBuf>,
}

impl Recordings {
    /// Notes which of `folder` and the folders above it do not exist yet.
    pub fn before(folder: Option<&Path>) -> Self {
        let mut missing: Vec<PathBuf> = folder
            .into_iter()
            .flat_map(Path::ancestors)
            .take_while(|path| !path.as_os_str().is_empty() && !path.exists())
            .map(Path::to_path_buf)
            .collect();
        missing.reverse();
        Self { missing }
    }

    /// Removes the `files` that exist (none did before the run) and the folders that were made.
    pub fn remove(&self, files: &[PathBuf]) {
        for file in files.iter().filter(|file| file.exists()) {
            if let Err(error) = std::fs::remove_file(file) {
                tracing::warn!("cannot remove {}: {error}", file.display());
            }
        }
        // `remove_dir` refuses a folder with content, so nothing that was there is lost.
        for folder in self.missing.iter().rev().filter(|folder| folder.exists()) {
            if let Err(error) = std::fs::remove_dir(folder) {
                tracing::warn!("cannot remove {}: {error}", folder.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResultOf<T> = Result<T, Box<dyn std::error::Error>>;

    /// What is left below the root after [`all_or_nothing`] with these results of the two steps:
    /// `run` records an episode to `runs/rec`, and `runs` holds an old file when `is_there`.
    fn left(is_there: bool, run_fails: bool, write_fails: bool) -> TestResultOf<Vec<String>> {
        let root = tempfile::tempdir()?;
        let runs = root.path().join("runs");
        if is_there {
            std::fs::create_dir(&runs)?;
            std::fs::write(runs.join("old.json"), "old")?;
        }
        let folder = runs.join("rec");
        // The second episode is never recorded.
        let episodes = ["a", "b"].map(|name| folder.join(name));
        let step = |fails: bool, name: &'static str| {
            anyhow::ensure!(!fails, name);
            Ok(())
        };
        let run = || {
            std::fs::create_dir_all(&folder)?;
            std::fs::write(&episodes[0], "x")?;
            step(run_fails, "run")
        };
        let write = |()| {
            assert!(episodes[0].exists(), "the recording is there");
            step(write_fails, "write")
        };
        let result = all_or_nothing(&Recordings::before(Some(&folder)), &episodes, run, write);
        let failed = result.err().map(|error| error.to_string());
        let expected = [(run_fails, "run"), (write_fails, "write")];
        let expected = expected.iter().find(|(fails, _)| *fails);
        assert_eq!(failed.as_deref(), expected.map(|(_, name)| *name));
        let paths = ["runs", "runs/old.json", "runs/rec", "runs/rec/a"];
        let there = paths.iter().filter(|path| root.path().join(path).exists());
        Ok(there.map(ToString::to_string).collect())
    }

    #[test]
    fn a_failure_of_either_step_removes_what_the_run_made() -> TestResultOf<()> {
        for (run_fails, write_fails) in [(true, false), (false, true)] {
            assert_eq!(left(false, run_fails, write_fails)?, Vec::<String>::new());
            // What was there before stays.
            let left = left(true, run_fails, write_fails)?;
            assert_eq!(left, ["runs", "runs/old.json"]);
        }
        Ok(())
    }

    #[test]
    fn success_removes_nothing() -> TestResultOf<()> {
        let left = left(true, false, false)?;
        assert_eq!(left, ["runs", "runs/old.json", "runs/rec", "runs/rec/a"]);
        Ok(())
    }
}
