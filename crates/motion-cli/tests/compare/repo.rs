//! The working folder of the tests of `motion compare`, and how they run it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use motion_compare::answer::FIRST_LINE;
use motion_compare::recordings::{FIXED_SCENES, file_name};
use motion_drive::clips::sha256_hex;
use motion_formats::results::{self, Measure, Results};

use crate::inputs::{P08, P10, write_inputs};
use crate::results::{conditions_of, text};
use crate::{ResultOf, TestResult};

fn git(dir: &Path, args: &[&str]) -> TestResult {
    let output = Command::new("git")
        .args(["-c", "user.name=Test"])
        .args(["-c", "user.email=test@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "git {args:?}: {stderr}");
    Ok(())
}

/// A working folder for the command.
pub struct Repo {
    dir: tempfile::TempDir,
    look: Results,
}

impl Repo {
    /// A repository with one commit, the results files, the recordings, and no judgement.
    pub fn new() -> ResultOf<Self> {
        let dir = tempfile::Builder::new()
            .prefix("motion compare ")
            .tempdir()?;
        let at = dir.path();
        let look = write_inputs(at)?;
        git(at, &["init", "--quiet"])?;
        let commit = ["commit", "--quiet", "--allow-empty", "--message", "first"];
        git(at, &commit)?;
        let look = look.ok_or("the synthetic files have a judgement")?;
        Ok(Self { dir, look })
    }

    /// [`Repo::new`] with what an earlier run left: the smallest files that pass for its own.
    pub fn with_old() -> ResultOf<Self> {
        let repo = Self::new()?;
        let mut report = repo.results("docs/results/r3.json")?;
        report.question = None;
        report.values = vec![Measure {
            name: "answer".to_owned(),
            value: 0.0,
            unit: "1".to_owned(),
            conditions: conditions_of(&[("verdict", text("open"))]),
        }];
        repo.write("docs/results/comparison.json", &results::save(&report)?)?;
        let page = format!("{FIRST_LINE}\nan older page\n");
        repo.write("docs/results/answer.md", &page)?;
        fs::create_dir(repo.path("runs/comparison"))?;
        for scene in FIXED_SCENES {
            repo.write(&format!("runs/comparison/{scene}.rrd"), "an older one")?;
        }
        Ok(repo)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn write(&self, name: &str, text: &str) -> std::io::Result<()> {
        fs::write(self.path(name), text)
    }

    pub fn read(&self, name: &str) -> std::io::Result<String> {
        fs::read_to_string(self.path(name))
    }

    pub fn results(&self, name: &str) -> ResultOf<Results> {
        Ok(results::load(&self.read(name)?)?)
    }

    /// Writes a judgement whose hashes are those of no recording.
    pub fn write_other_look(&self, name: &str) -> TestResult {
        Ok(self.write(name, &results::save(&self.look)?)?)
    }

    /// Writes a judgement of the recordings of this folder: P10 in every scene and over all.
    pub fn write_look(&self, name: &str) -> TestResult {
        let hash = |folder: &str, scene: &str| {
            let bytes = fs::read(self.path(folder).join(file_name(scene)))?;
            Ok::<_, std::io::Error>(text(&sha256_hex(&bytes)))
        };
        let mut look = self.look.clone();
        // The value over all scenes comes after those of the scenes, and stays as it is.
        for (value, scene) in look.values.iter_mut().zip(FIXED_SCENES) {
            value.conditions = conditions_of(&[
                ("scene", text(scene)),
                ("answer", text("P10")),
                ("p08_sha256", hash(P08, scene)?),
                ("p10_sha256", hash(P10, scene)?),
            ]);
        }
        Ok(self.write(name, &results::save(&look)?)?)
    }

    /// `motion compare <args>` in this folder.
    pub fn compare(&self, args: &[&str]) -> std::io::Result<Output> {
        self.command(args).output()
    }

    /// `motion compare <args>` in this folder, not started yet.
    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_motion"));
        command
            .current_dir(self.dir.path())
            .env_remove("RUST_LOG")
            .arg("compare")
            .args(args);
        command
    }

    /// Every file with its bytes and every folder, but for git's.
    pub fn everything(&self) -> std::io::Result<BTreeMap<PathBuf, Option<Vec<u8>>>> {
        let mut found = BTreeMap::new();
        let mut folders = vec![self.dir.path().to_owned()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder)? {
                let entry = entry?;
                let path = entry.path();
                if entry.file_name() == ".git" {
                    continue;
                }
                if entry.file_type()?.is_dir() {
                    found.insert(path.clone(), None);
                    folders.push(path);
                } else {
                    let bytes = fs::read(&path)?;
                    found.insert(path, Some(bytes));
                }
            }
        }
        Ok(found)
    }
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn succeeded(output: &Output) {
    assert!(output.status.success(), "motion failed: {}", stderr(output));
}
