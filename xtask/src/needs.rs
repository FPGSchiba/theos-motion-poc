//! `cargo xtask needs <check>,…`: whether a run needs any of some checks.
//!
//! CI asks before it installs what a job's checks need, so a pull request that changes no code does
//! not pay for them. The answer is the one `gate` gives: the scope of the run ([`RunScope::runs`]).

use std::io::Write;
use std::path::Path;

use crate::ci::CiEvent;
use crate::github_output::{OUTPUT_FILE, append_output, not_set};
use crate::scope::{self, RunScope};
use crate::verdict::Check;
use crate::{Error, Result};

/// Whether any of `checks` runs under `scope`.
#[must_use]
pub fn needed_under(scope: &RunScope, checks: &[Check]) -> bool {
    checks.iter().any(|&check| scope.runs(check))
}

/// [`run_with`] with the step output file that GitHub Actions names in `GITHUB_OUTPUT`.
///
/// # Errors
///
/// The errors of [`run_with`].
pub fn run(
    root: &Path,
    ci: Option<&CiEvent>,
    checks: &[Check],
    out: &mut dyn Write,
) -> Result<bool> {
    let output_file = std::env::var_os(OUTPUT_FILE);
    run_with(root, ci, checks, output_file.as_deref(), out)
}

/// Writes `true` or `false` to `out` and, under GitHub Actions, `needed=<answer>` to
/// `output_file`, the file of the step outputs. The answer is true when any of `checks` is needed
/// ([`needed_under`]). The command itself succeeds whatever the answer, so it returns `true`.
///
/// # Errors
///
/// Fails when `out` or the step output file cannot be written, and under GitHub Actions when
/// there is no step output file: the steps that wait for the answer would all be skipped, and a
/// required job would end green without running its check.
pub fn run_with(
    root: &Path,
    ci: Option<&CiEvent>,
    checks: &[Check],
    output_file: Option<&std::ffi::OsStr>,
    out: &mut dyn Write,
) -> Result<bool> {
    let answer = needed_under(&scope::for_run(root, ci), checks);
    writeln!(out, "{answer}").map_err(|source| Error::Io {
        path: "stdout".into(),
        source,
    })?;
    if ci.is_some() {
        let file = output_file.ok_or_else(not_set)?;
        append_output(Path::new(file), &format!("needed={answer}"))?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::ci::{PullRequestEvent, PushEvent};
    use crate::git::testing::{TestResult, commit, git, init_repo};

    const REAL_LISTS: &str = include_str!("../../gate/code-paths.toml");

    fn write(dir: &Path, path: &str, text: &str) -> TestResult {
        let full = dir.join(path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(full, text)?;
        Ok(())
    }

    /// A repository with `origin/main` at a first commit and a branch `docs/x` that adds
    /// `docs/a.md`; the base and head commits.
    fn docs_branch() -> TestResult<(tempfile::TempDir, String, String)> {
        let dir = init_repo()?;
        let path = dir.path();
        write(path, "gate/code-paths.toml", REAL_LISTS)?;
        write(path, "README.md", "x\n")?;
        let base = commit(path, "chore: initial")?;
        git(path, &["update-ref", "refs/remotes/origin/main", &base])?;
        git(path, &["switch", "-q", "-c", "docs/x"])?;
        write(path, "docs/a.md", "a\n")?;
        let head = commit(path, "docs: a")?;
        Ok((dir, base, head))
    }

    fn pull_request(action: &str, base: &str, head: &str) -> CiEvent {
        CiEvent::PullRequest(PullRequestEvent {
            action: action.to_owned(),
            number: 1,
            title: "docs: a".to_owned(),
            body: None,
            base_sha: base.to_owned(),
            head_sha: head.to_owned(),
            head_ref: "docs/x".to_owned(),
            label: (action == "labeled").then(|| "approved".to_owned()),
        })
    }

    fn answer(root: &Path, ci: Option<&CiEvent>, checks: &[Check]) -> TestResult<String> {
        // Under CI the step output file is needed; the answer is read from stdout.
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("output");
        let mut out = Vec::new();
        assert!(run_with(
            root,
            ci,
            checks,
            Some(file.as_os_str()),
            &mut out
        )?);
        Ok(String::from_utf8(out)?)
    }

    // AC: MP-00.3
    #[test]
    fn a_docs_only_pull_request_needs_no_check_but_commit_msg() -> TestResult {
        let (dir, base, head) = docs_branch()?;
        let event = pull_request("opened", &base, &head);
        for checks in [
            vec![Check::Clippy, Check::Docs],
            vec![Check::Test],
            vec![Check::Deny, Check::AcTrace],
        ] {
            assert_eq!(answer(dir.path(), Some(&event), &checks)?, "false\n");
        }
        assert_eq!(
            answer(dir.path(), Some(&event), &[Check::Clippy, Check::CommitMsg])?,
            "true\n"
        );
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn a_pull_request_that_changes_code_needs_the_checks() -> TestResult {
        let (dir, base, _) = docs_branch()?;
        let path = dir.path();
        write(path, "crates/a/src/lib.rs", "// a\n")?;
        let head = commit(path, "feat: a")?;
        let event = pull_request("opened", &base, &head);
        assert_eq!(answer(path, Some(&event), &[Check::Clippy])?, "true\n");
        assert_eq!(answer(path, Some(&event), &[Check::Test])?, "true\n");
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn a_push_and_a_manual_run_need_every_check() -> TestResult {
        let (dir, base, head) = docs_branch()?;
        let path = dir.path();
        let push = CiEvent::Push(PushEvent {
            before: base.clone(),
            after: head.clone(),
        });
        assert_eq!(answer(path, Some(&push), &[Check::Clippy])?, "true\n");
        assert_eq!(
            answer(path, Some(&CiEvent::Other), &[Check::Test])?,
            "true\n"
        );
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn a_run_outside_ci_decides_from_the_working_tree() -> TestResult {
        let (dir, _, _) = docs_branch()?;
        let path = dir.path();
        assert_eq!(answer(path, None, &[Check::Clippy])?, "false\n");
        write(path, "crates/a/src/b.rs", "// b\n")?;
        assert_eq!(answer(path, None, &[Check::Clippy])?, "true\n");
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn a_gate_document_needs_the_checks_that_read_it() -> TestResult {
        for document in [
            "docs/specs/00-umbrella.md",
            "docs/gate.md",
            "CLAUDE.md",
            ".claude/skills/motion-phase/SKILL.md",
        ] {
            let (dir, base, _) = docs_branch()?;
            let path = dir.path();
            write(path, document, "u\n")?;
            let head = commit(path, "docs: change")?;
            let event = pull_request("opened", &base, &head);
            let answer = |check| answer(path, Some(&event), &[check]);
            assert_eq!(answer(Check::Test)?, "true\n", "{document}");
            assert_eq!(answer(Check::Clippy)?, "false\n", "{document}");
        }
        Ok(())
    }

    // AC: MP-00.9
    #[test]
    fn data_licences_is_needed_for_a_change_of_docs_only() -> TestResult {
        for added in ["docs/a.BVH", "reference/a.fbx"] {
            let (dir, base, _) = docs_branch()?;
            let path = dir.path();
            write(path, added, "x\n")?;
            let head = commit(path, "docs: a")?;
            let event = pull_request("opened", &base, &head);
            assert_eq!(
                answer(path, Some(&event), &[Check::DataLicences])?,
                "true\n"
            );
            assert_eq!(answer(path, Some(&event), &[Check::Clippy])?, "false\n");
        }
        Ok(())
    }

    // AC: MP-01.7
    #[test]
    fn results_is_needed_for_a_change_of_docs_only() -> TestResult {
        let (dir, base, _) = docs_branch()?;
        let path = dir.path();
        write(path, "docs/results/a.json", "{}\n")?;
        let head = commit(path, "docs: a")?;
        let event = pull_request("opened", &base, &head);
        assert_eq!(answer(path, Some(&event), &[Check::Results])?, "true\n");
        assert_eq!(answer(path, Some(&event), &[Check::Clippy])?, "false\n");
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn python_is_needed_only_when_python_changed() -> TestResult {
        let (dir, base, _) = docs_branch()?;
        let path = dir.path();
        write(path, "crates/a/src/lib.rs", "// a\n")?;
        let head = commit(path, "feat: a")?;
        let event = pull_request("opened", &base, &head);
        assert_eq!(answer(path, Some(&event), &[Check::Python])?, "false\n");
        assert_eq!(
            answer(path, Some(&event), &[Check::Python, Check::Test])?,
            "true\n"
        );
        write(path, "uv.lock", "version = 1\n")?;
        let head = commit(path, "build: lock")?;
        let event = pull_request("opened", &base, &head);
        assert_eq!(answer(path, Some(&event), &[Check::Python])?, "true\n");
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn under_ci_a_missing_step_output_file_is_an_error() -> TestResult {
        let (dir, base, head) = docs_branch()?;
        let event = pull_request("opened", &base, &head);
        let mut out = Vec::new();
        let error = run_with(dir.path(), Some(&event), &[Check::Test], None, &mut out)
            .err()
            .ok_or("no error")?;
        assert!(error.to_string().contains("GITHUB_OUTPUT"), "{error}");

        // With the file, the same run writes the answer there; outside CI no file is needed.
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("output");
        let mut out = Vec::new();
        run_with(
            dir.path(),
            Some(&event),
            &[Check::Test],
            Some(file.as_os_str()),
            &mut out,
        )?;
        assert_eq!(fs::read_to_string(&file)?, "needed=false\n");
        assert!(run_with(dir.path(), None, &[Check::Test], None, &mut out)?);
        Ok(())
    }
}
