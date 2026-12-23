//! The rule that ruff is configured in the root `pyproject.toml` and nowhere else.
//!
//! ruff reads the configuration closest to a file, so a `ruff.toml` or a `[tool.ruff]` table in a
//! folder would replace the rules of the gate there.

use std::fs;
use std::path::Path;

use crate::files::{is_fixture, is_outside, repo_files};
use crate::verdict::Finding;
use crate::{Error, Result};

/// The project file that configures ruff.
const ROOT_PROJECT: &str = "pyproject.toml";

/// The configurations of ruff in the repository at `root` that are not the one of the root
/// project. Old probes and fixtures may have their own.
///
/// # Errors
///
/// Fails when the files cannot be listed or a project file cannot be read.
pub(super) fn findings(root: &Path) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    for path in repo_files(root)? {
        if is_outside(&path) || is_fixture(&path) || path == ROOT_PROJECT {
            continue;
        }
        // File systems that ignore case find `Ruff.toml` as `ruff.toml`.
        let name = path.rsplit('/').next().unwrap_or(&path);
        let message = match name.to_ascii_lowercase().as_str() {
            "ruff.toml" | ".ruff.toml" => Some(
                "a ruff configuration outside the root `pyproject.toml`: ruff would use it \
                 instead for the files below it",
            ),
            ROOT_PROJECT => judge_project(root, &path)?,
            _ => None,
        };
        findings.extend(message.map(|message| Finding {
            file: Some(path),
            line: None,
            message: message.to_owned(),
        }));
    }
    Ok(findings)
}

/// What is wrong with the project file `path`, which is not the one of the root.
fn judge_project(root: &Path, path: &str) -> Result<Option<&'static str>> {
    let full = root.join(path);
    let bytes = fs::read(&full).map_err(|source| Error::Io { path: full, source })?;
    let project = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok());
    Ok(match project {
        None => Some("this file is not valid TOML, so its ruff configuration cannot be checked"),
        Some(project) => project
            .get("tool")
            .and_then(|tool| tool.get("ruff"))
            .map(|_| {
                "a `[tool.ruff]` table outside the root `pyproject.toml`: ruff would use it \
                 instead for the files below it"
            }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

    /// The findings for a repository of these files, as file and message.
    fn found(files: &[(&str, &[u8])]) -> TestResult<Vec<(String, String)>> {
        let dir = tempfile::tempdir()?;
        for (path, text) in files {
            let full = dir.path().join(path);
            fs::create_dir_all(full.parent().ok_or("no parent")?)?;
            fs::write(full, text)?;
        }
        Ok(findings(dir.path())?
            .into_iter()
            .map(|finding| (finding.file.unwrap_or_default(), finding.message))
            .collect())
    }

    // AC: MP-00.7
    #[test]
    fn a_ruff_configuration_outside_the_root_project_is_a_finding() -> TestResult {
        for (path, text) in [
            ("ruff.toml", ""),
            (".ruff.toml", ""),
            ("sub/.ruff.toml", ""),
            ("sub/Ruff.toml", ""),
            ("sub/pyproject.toml", "[tool.ruff]\nline-length = 200\n"),
            ("sub/pyproject.toml", "[tool.ruff.lint]\nselect = []\n"),
            ("sub/pyproject.toml", "tool = { ruff = {} }\n"),
        ] {
            let found = found(&[(path, text.as_bytes())])?;
            assert_eq!(found.len(), 1, "{path} {text:?}: {found:?}");
            assert_eq!(found[0].0, path);
        }
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn the_root_project_old_probes_and_fixtures_may_configure_ruff() -> TestResult {
        let table = b"[tool.ruff]\nline-length = 100\n";
        let found = found(&[
            ("pyproject.toml", table),
            ("sub/pyproject.toml", b"[project]\nname = \"ruff\"\n"),
            ("sub/not-ruff.toml", table),
            ("reference/ruff.toml", b""),
            ("reference/x/pyproject.toml", table),
            ("tests/fixtures/ruff.toml", b""),
        ])?;
        assert_eq!(found, []);
        Ok(())
    }

    #[test]
    fn a_project_file_that_cannot_be_read_as_toml_is_a_finding_without_its_text() -> TestResult {
        for text in [
            b"[tool]\nSECRET = = 1\n".as_slice(),
            b"[tool]\nx = \"SECRET \xff\"\n",
        ] {
            let found = found(&[("sub/pyproject.toml", text)])?;
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].0, "sub/pyproject.toml");
            assert!(!found[0].1.contains("SECRET"), "{}", found[0].1);
        }
        Ok(())
    }
}
