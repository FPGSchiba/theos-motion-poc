//! The working folder of the tests of `motion eval imitation`, and how they read a results file.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use motion_formats::conditions::ConditionValue;
use motion_formats::results::{self, Measure, Results};
use motion_formats::scene::{self, Scene};

use crate::{FIXED, ResultOf, TestResult};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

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
}

impl Repo {
    /// A repository with everything the command reads and one commit.
    pub fn new() -> ResultOf<Self> {
        let dir = tempfile::Builder::new().prefix("motion eval ").tempdir()?;
        let at = dir.path();
        for folder in ["bodies", "docs/results"] {
            fs::create_dir_all(at.join(folder))?;
        }
        for file in ["bodies/human.body.ron", "docs/results/r1.json"] {
            fs::copy(root().join(file), at.join(file))?;
        }
        copy_dir(&root().join("scenes"), &at.join("scenes"))?;
        copy_dir(&fixture("imitation-data"), &at.join("data"))?;
        copy_dir(&fixture("imitation-run"), &at.join("runs/imitation"))?;
        git(at, &["init", "--quiet"])?;
        git(at, &["add", "."])?;
        git(at, &["commit", "--quiet", "--message", "first"])?;
        Ok(Self { dir })
    }

    /// [`Repo::new`] with scenes of 2 s, whose shoves are one at 1 s. The generated scenes are as
    /// long as the one they are made from, and have no shove that early.
    pub fn short() -> ResultOf<Self> {
        let repo = Self::new()?;
        for name in FIXED {
            let mut scene = repo.scene(name)?;
            scene.steps = 120;
            if let Some(shoves) = &mut scene.shoves {
                shoves.truncate(1);
                shoves[0].start_step = 60;
            }
            for clip in scene.clips.iter_mut().flatten().skip(1) {
                clip.start_step = 30;
            }
            fs::write(repo.scene_file(name), scene::save(&scene)?)?;
        }
        Ok(repo)
    }

    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn scene_file(&self, name: &str) -> PathBuf {
        self.path(&format!("scenes/{name}.scene.ron"))
    }

    pub fn scene(&self, name: &str) -> ResultOf<Scene> {
        Ok(scene::load(&fs::read_to_string(self.scene_file(name))?)?)
    }

    /// Replaces `from`, which must be there, in the file `name`.
    pub fn edit(&self, name: &str, from: &str, to: &str) -> TestResult {
        let text = fs::read_to_string(self.path(name))?;
        let edited = text.replace(from, to);
        assert_ne!(edited, text, "{name} has no {from:?}");
        fs::write(self.path(name), edited)?;
        Ok(())
    }

    /// Says in the checkpoint `name` that its level was not passed.
    pub fn not_passed(&self, name: &str) -> TestResult {
        let file = format!("runs/imitation/checkpoints/{name}/curriculum.json");
        self.edit(&file, "\"passed\": true", "\"passed\": false")
    }

    pub fn motion(&self, args: &[&str]) -> std::io::Result<Output> {
        Command::new(env!("CARGO_BIN_EXE_motion"))
            .current_dir(self.dir.path())
            .env_remove("RUST_LOG")
            .args(args)
            .output()
    }

    /// `motion eval imitation --run runs/imitation --out <out>` and `more`.
    pub fn eval(&self, out: &str, more: &[&str]) -> std::io::Result<Output> {
        let args = ["eval", "imitation", "--run", "runs/imitation", "--out", out];
        self.motion(&[args.as_slice(), more].concat())
    }

    pub fn results(&self, name: &str) -> ResultOf<Results> {
        Ok(results::load(&fs::read_to_string(self.path(name))?)?)
    }
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn succeeded(output: &Output) {
    assert!(output.status.success(), "motion failed: {}", stderr(output));
}

/// The text of the condition `name` of `measure`.
pub fn text<'a>(measure: &'a Measure, name: &str) -> Option<&'a str> {
    match measure.conditions.as_ref()?.get(name)? {
        ConditionValue::Text(text) => Some(text),
        ConditionValue::Number(_) => None,
    }
}

/// The value `name` that belongs to no group.
pub fn single<'a>(results: &'a Results, name: &str) -> &'a Measure {
    let found = results.values.iter().find(|m| m.name == name);
    found.unwrap_or_else(|| panic!("no value {name}"))
}

/// The values of a controller and a group, in the order of the file.
pub fn group<'a>(results: &'a Results, controller: &str, scenes: &str) -> Vec<&'a Measure> {
    let is_of = |m: &&Measure| {
        text(m, "controller") == Some(controller) && text(m, "scenes") == Some(scenes)
    };
    results.values.iter().filter(is_of).collect()
}

pub fn number(values: &[&Measure], name: &str) -> Option<f64> {
    values.iter().find(|m| m.name == name).map(|m| m.value)
}
