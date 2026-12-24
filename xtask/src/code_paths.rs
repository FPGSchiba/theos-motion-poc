//! Which paths no check reads, and which the `python` check reads: `gate/code-paths.toml`
//! (`docs/gate.md` §1).
//!
//! A path is non-code when it matches `non_code` and not `always_code`. Everything else is code, so
//! a new path counts as code until someone lists it. `non_code` matches exactly, `always_code`
//! ignores letter case, because the tool configs it names are found in any case. The old probes
//! under `reference/` ([`is_outside`]) are never code, whatever `always_code` says.
//!
//! `gate_docs` is a third list: the documents only the gate's own checks and tests read. Each
//! entry stays in `always_code`, so every other rule still treats it as code. It matches exactly.
//!
//! `python` is the fourth: the files whose change makes the `python` check run. It ignores letter
//! case, and nothing under `reference/` counts.
//!
//! Errors never quote the file; a bad glob is named by its list and place in it.

use std::fs;
use std::path::Path;

use globset::GlobSet;
use serde::Deserialize;

use crate::checks::lints;
use crate::files::is_outside;
use crate::globs;
use crate::{Error, Result};

/// The lists file, relative to the root of the checkout the gate runs from.
pub const FILE: &str = "gate/code-paths.toml";

/// The four lists of `gate/code-paths.toml`.
#[derive(Debug)]
pub struct CodePaths {
    non_code: Vec<String>,
    always_code: Vec<String>,
    gate_docs: Vec<String>,
    non_code_set: GlobSet,
    always_code_set: GlobSet,
    gate_docs_set: GlobSet,
    python_set: GlobSet,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lists {
    non_code: Vec<String>,
    always_code: Vec<String>,
    gate_docs: Vec<String>,
    python: Vec<String>,
}

impl CodePaths {
    /// Reads `gate/code-paths.toml` of the checkout at `root`.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read, is not TOML of the expected shape or has a pattern that
    /// is not a glob.
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join(FILE);
        let text = fs::read_to_string(&path).map_err(|source| Error::Io { path, source })?;
        Self::parse(&text)
    }

    /// Reads the lists from the text of `gate/code-paths.toml`.
    ///
    /// # Errors
    ///
    /// The same as [`CodePaths::load`], but for reading the file.
    pub fn parse(text: &str) -> Result<Self> {
        // The TOML error would quote the line, so only its place is passed on.
        let table = lints::parse(FILE, text).map_err(|error| match error {
            Error::Parse { message, .. } => config_error(message),
            other => other,
        })?;
        let lists: Lists = table.try_into().map_err(|_| {
            config_error(
                "has an unexpected shape: `non_code`, `always_code`, `gate_docs` and `python` are \
                 lists of patterns",
            )
        })?;
        let set = |list: &str, patterns: &[String], ignore_case: bool| {
            globs::glob_set(list, patterns, ignore_case)
                .map_err(|error| globs::in_file(error, FILE))
        };
        Ok(Self {
            non_code_set: set("non_code", &lists.non_code, false)?,
            always_code_set: set("always_code", &lists.always_code, true)?,
            gate_docs_set: set("gate_docs", &lists.gate_docs, false)?,
            python_set: set("python", &lists.python, true)?,
            non_code: lists.non_code,
            always_code: lists.always_code,
            gate_docs: lists.gate_docs,
        })
    }

    /// Whether `path` (repo-relative, with `/`) is a gate document: a document only the gate's own
    /// checks and tests read. Matches exactly, including case.
    #[must_use]
    pub fn is_gate_doc(&self, path: &str) -> bool {
        self.gate_docs_set.is_match(path)
    }

    /// The `gate_docs` patterns, in file order.
    #[must_use]
    pub fn gate_docs(&self) -> &[String] {
        &self.gate_docs
    }

    /// Whether no check reads `path` (repo-relative, with `/`): it is outside every check
    /// ([`is_outside`]), or it matches `non_code` and not `always_code`. The lists file itself is
    /// always code, so a pull request cannot make its own change to the lists skip the tests that
    /// guard them.
    #[must_use]
    pub fn is_non_code(&self, path: &str) -> bool {
        is_outside(path)
            || (path != FILE
                && self.non_code_set.is_match(path)
                && !self.always_code_set.is_match(path))
    }

    /// Whether `path` (repo-relative, with `/`) is a Python file or configures the Python project,
    /// so that a change to it needs the `python` check. Ignores letter case; false for a path
    /// outside every check ([`is_outside`]).
    #[must_use]
    pub fn is_python(&self, path: &str) -> bool {
        !is_outside(path) && self.python_set.is_match(path)
    }

    /// The `non_code` patterns, in file order.
    #[must_use]
    pub fn non_code(&self) -> &[String] {
        &self.non_code
    }

    /// The `always_code` patterns, in file order.
    #[must_use]
    pub fn always_code(&self) -> &[String] {
        &self.always_code
    }
}

fn config_error(message: impl Into<String>) -> Error {
    Error::Config {
        file: FILE.to_owned(),
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> Result<CodePaths> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent();
        CodePaths::load(root.unwrap_or_else(|| Path::new(".")))
    }

    #[test]
    fn every_input_a_check_reads_is_code() -> Result<()> {
        let paths = real()?;
        for path in [
            "docs/specs/00-umbrella.md",
            "docs/gate.md",
            "CLAUDE.md",
            ".claude/skills/motion-phase/SKILL.md",
            "CONTRIBUTING.md",
            ".github/workflows/ci.yml",
            ".github/pull_request_template.md",
            "docs/x/Cargo.toml",
            ".claude/Cargo.lock",
            "docs/CLIPPY.TOML",
            "docs/.clippy.toml",
            "docs/x/rustfmt.toml",
            ".claude/.rustfmt.toml",
            ".claude/rust-toolchain",
            "docs/rust-toolchain.toml",
            "docs/Rust-Toolchain",
            "docs/.cargo/config.toml",
            "docs/.gitignore",
            ".claude/.gitattributes",
            "crates/a/src/main.rs",
            "xtask/src/main.rs",
            "gate/tools.toml",
            "gate/code-paths.toml",
            "Cargo.toml",
            "docs/x.py",
            "docs/x.pyi",
            "docs/x/pyproject.toml",
            "pyproject.toml",
            "uv.lock",
            "docs/ruff.toml",
            ".claude/.ruff.toml",
            "docs/contracts/body.md",
            "docs/contracts/examples/x.json",
        ] {
            assert!(!paths.is_non_code(path), "{path}");
        }
        Ok(())
    }

    #[test]
    fn docs_reference_and_notes_are_non_code() -> Result<()> {
        let paths = real()?;
        for path in [
            "docs/status.md",
            "docs/specs/phases/P00-foundation-and-gate.md",
            "docs/plans/P00-foundation-and-gate.md",
            "reference/README.md",
            "README.md",
            ".claude/skills/other/SKILL.md",
            ".claude/skills/motion-phase/notes.md",
            "docs/results/r1.png",
        ] {
            assert!(paths.is_non_code(path), "{path}");
        }
        Ok(())
    }

    #[test]
    fn a_path_outside_every_check_is_non_code_whatever_always_code_says() -> Result<()> {
        let paths = real()?;
        for path in [
            "reference/x/Cargo.toml",
            "reference/probes/runtime/mujoco/compare.py",
            "reference/.gitignore",
        ] {
            assert!(paths.is_non_code(path), "{path}");
        }
        let empty =
            CodePaths::parse("non_code = []\nalways_code = [\"**\"]\ngate_docs = []\npython = []")?;
        assert!(empty.is_non_code("reference/x.rs"));
        assert!(!empty.is_non_code("docs/x.md"));
        Ok(())
    }

    #[test]
    fn non_code_matches_exactly() -> Result<()> {
        let paths = real()?;
        assert!(!paths.is_non_code("Docs/status.md"));
        assert!(!paths.is_non_code("readme.md"));
        Ok(())
    }

    #[test]
    fn a_list_cannot_make_its_own_file_non_code() -> Result<()> {
        let paths = CodePaths::parse(
            "non_code = [\"gate/**\", \"**\"]
always_code = []
gate_docs = []
python = []",
        )?;
        assert!(paths.is_non_code("gate/tools.toml"));
        assert!(!paths.is_non_code(FILE));
        Ok(())
    }

    #[test]
    fn the_gate_documents_are_listed() -> Result<()> {
        let paths = real()?;
        let documents = [
            "docs/specs/00-umbrella.md",
            "docs/gate.md",
            "CLAUDE.md",
            ".claude/skills/motion-phase/SKILL.md",
        ];
        assert_eq!(paths.gate_docs(), documents);
        for path in documents {
            assert!(paths.is_gate_doc(path), "{path}");
        }
        for path in [
            "docs/status.md",
            "docs/specs/phases/P00-foundation-and-gate.md",
            "CONTRIBUTING.md",
            ".claude/skills/other/SKILL.md",
            "docs/GATE.md",
        ] {
            assert!(!paths.is_gate_doc(path), "{path}");
        }
        Ok(())
    }

    #[test]
    fn every_gate_document_is_always_code() -> Result<()> {
        let paths = real()?;
        for path in paths.gate_docs() {
            assert!(!paths.is_non_code(path), "{path}");
        }
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn python_files_and_the_files_of_the_python_project_are_python() -> Result<()> {
        let paths = real()?;
        for path in [
            "a.py",
            "pkg/sub/b.pyi",
            "docs/x.py",
            "tests/A.PY",
            "pyproject.toml",
            "sub/pyproject.toml",
            "uv.lock",
            ".python-version",
            "ruff.toml",
            "docs/ruff.toml",
            "sub/.ruff.toml",
            "sub/Ruff.toml",
        ] {
            assert!(paths.is_python(path), "{path}");
            assert!(!paths.is_non_code(path), "{path} must count as code too");
        }
        for path in [
            "xtask/src/python_source.rs",
            "a.pyc",
            "sub/uv.lock",
            "Cargo.toml",
            "docs/python.md",
            "reference/x.py",
            "reference/pyproject.toml",
        ] {
            assert!(!paths.is_python(path), "{path}");
        }
        Ok(())
    }

    #[test]
    fn the_lists_are_kept_in_file_order() -> Result<()> {
        let paths = CodePaths::parse(
            "non_code = [\"b/**\", \"a\"]\nalways_code = [\"z\", \"y\"]\ngate_docs = [\"x\", \"w\"]\npython = []",
        )?;
        assert_eq!(paths.non_code(), ["b/**", "a"]);
        assert_eq!(paths.always_code(), ["z", "y"]);
        assert_eq!(paths.gate_docs(), ["x", "w"]);
        Ok(())
    }

    #[test]
    fn a_bad_glob_is_named_by_its_list() {
        let message = |text: &str| match CodePaths::parse(text) {
            Err(Error::Config { file, message }) => {
                assert_eq!(file, FILE);
                message
            }
            other => panic!("expected a config error for {text:?}, got {other:?}"),
        };
        let bad = message(
            "non_code = [\"ok\", \"SECRET[\"]\nalways_code = []\ngate_docs = []\npython = []",
        );
        assert!(bad.contains("`non_code` pattern 2"), "{bad}");
        assert!(!bad.contains("SECRET"), "{bad}");
        let bad =
            message("non_code = []\nalways_code = [\"SECRET{a\"]\ngate_docs = []\npython = []");
        assert!(bad.contains("`always_code` pattern 1"), "{bad}");
        assert!(!bad.contains("SECRET"), "{bad}");
        let bad = message(
            "non_code = []\nalways_code = []\ngate_docs = [\"a\", \"SECRET{a\"]\npython = []",
        );
        assert!(bad.contains("`gate_docs` pattern 2"), "{bad}");
        assert!(!bad.contains("SECRET"), "{bad}");
        let bad =
            message("non_code = []\nalways_code = []\ngate_docs = []\npython = [\"SECRET{a\"]");
        assert!(bad.contains("`python` pattern 1"), "{bad}");
        assert!(!bad.contains("SECRET"), "{bad}");
    }

    #[test]
    fn missing_keys_are_an_error() {
        for text in [
            "non_code = [\"a\"]",
            "always_code = [\"a\"]",
            "",
            "non_code = [\"a\"]\nalways_code = []",
            "non_code = [\"a\"]\nalways_code = []\ngate_docs = []",
            "non_code = [\"a\"]\nalways_code = []\ngate_docs = []\npython = []\nother = 1",
            "non_code = \"a\"\nalways_code = []\ngate_docs = []\npython = []",
        ] {
            let result = CodePaths::parse(text);
            assert!(
                matches!(&result, Err(Error::Config { message, .. }) if message.contains("unexpected shape")),
                "{text:?}: {result:?}"
            );
        }
        let result = CodePaths::parse("this is not toml");
        assert!(
            matches!(&result, Err(Error::Config { message, .. }) if message.contains("near line 1")),
            "{result:?}"
        );
    }

    #[test]
    fn a_missing_file_is_an_io_error() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|source| Error::Io {
            path: "temporary directory".into(),
            source,
        })?;
        let result = CodePaths::load(dir.path());
        assert!(matches!(result, Err(Error::Io { .. })), "{result:?}");
        Ok(())
    }
}
