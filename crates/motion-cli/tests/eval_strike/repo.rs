//! The working folder of the tests of `motion eval strike`, and how they read a results file.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use motion_formats::conditions::ConditionValue;
use motion_formats::results::{self, Measure, Results};
use motion_tasks::strike::files::Files;
use motion_tasks::strike::settings::Settings;

use crate::{ResultOf, TestResult};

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
        for folder in ["bodies", "docs/results", "scenes"] {
            fs::create_dir_all(at.join(folder))?;
        }
        for file in [
            "bodies/human.body.ron",
            "docs/results/r1.json",
            "scenes/r1.sweep.ron",
        ] {
            fs::copy(root().join(file), at.join(file))?;
        }
        copy_dir(&fixture("imitation-data"), &at.join("data"))?;
        copy_dir(&fixture("strike-run"), &at.join("runs/strike"))?;
        git(at, &["init", "--quiet"])?;
        git(at, &["add", "."])?;
        git(at, &["commit", "--quiet", "--message", "first"])?;
        Ok(Self { dir })
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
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
        let file = format!("runs/strike/checkpoints/{name}/curriculum.json");
        self.edit(&file, "\"passed\": true", "\"passed\": false")
    }

    /// The settings of the run and the files they name.
    pub fn task(&self) -> ResultOf<(Settings, Files)> {
        let config = fs::read_to_string(self.path("runs/strike/config.toml"))?;
        let settings = Settings::from_training_config(&config)?;
        let files = Files::load(&settings, self.dir.path())?;
        Ok((settings, files))
    }

    /// `motion eval strike --run runs/strike --out <out>` and `more`, not started yet.
    pub fn command(&self, out: &str, more: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_motion"));
        command
            .current_dir(self.dir.path())
            .env_remove("RUST_LOG")
            .args(["eval", "strike", "--run", "runs/strike", "--out", out])
            .args(more);
        command
    }

    pub fn eval(&self, out: &str, more: &[&str]) -> std::io::Result<Output> {
        self.command(out, more).output()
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

/// The value `name` that belongs to no controller.
pub fn single<'a>(results: &'a Results, name: &str) -> &'a Measure {
    let found = results.values.iter().find(|m| m.name == name);
    found.unwrap_or_else(|| panic!("no value {name}"))
}

/// The values of a controller over all strikes, or those of a band of the notice, in the order of the
/// file.
pub fn group<'a>(results: &'a Results, controller: &str, notice: Option<&str>) -> Vec<&'a Measure> {
    let is_of =
        |m: &&Measure| text(m, "controller") == Some(controller) && text(m, "notice") == notice;
    results.values.iter().filter(is_of).collect()
}

pub fn number(values: &[&Measure], name: &str) -> Option<f64> {
    values.iter().find(|m| m.name == name).map(|m| m.value)
}

/// The names, parts, bits and units of `values`, without the other conditions.
pub fn bits<'a>(
    values: impl IntoIterator<Item = &'a Measure>,
) -> Vec<(String, Option<String>, u64, String)> {
    let of = |m: &Measure| {
        let part = text(m, "part").map(str::to_owned);
        (m.name.clone(), part, m.value.to_bits(), m.unit.clone())
    };
    values.into_iter().map(of).collect()
}
