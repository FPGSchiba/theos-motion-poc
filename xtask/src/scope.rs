//! Which checks a run needs: every one, only `commit-msg`, `data-licences` and `results` for a
//! docs-only change, or the gate's own checks for a change to non-code paths and gate documents
//! (`docs/gate.md` §1).
//! `python` has one more rule: it runs only when a Python file or a file of the Python project
//! changed, on a `phase/` branch too.
//!
//! CI jobs and the local `cargo xtask gate` decide here, so they decide alike. Every uncertain
//! case adds checks; none removes one.

use std::path::Path;

use crate::Result;
use crate::changes::{self, Changes};
use crate::checks::cargo_cmds::Packages;
use crate::ci::CiEvent;
use crate::code_paths::CodePaths;
use crate::git::Git;
use crate::verdict::Check;

/// Why a skipped check is not needed under [`Scope::DocsOnly`], for the verdict table.
pub const NOT_NEEDED_REASON: &str = "the change touches only paths of the non-code list of \
gate/code-paths.toml, which no check but `commit-msg`, `data-licences` and `results` reads \
(docs/gate.md §1)";

/// Why a skipped check is not needed under [`Scope::GateDocs`], for the verdict table.
pub const GATE_DOCS_REASON: &str = "the change touches only non-code paths and gate documents, \
which only the gate's own checks and tests, `data-licences` and `results` read (docs/gate.md §1)";

/// Why the `python` check is not needed under [`PythonNeed::NotNeeded`], for the verdict table.
pub const NO_PYTHON_REASON: &str = "the change touches no path of the list `python` of \
gate/code-paths.toml: no Python file and no file of the Python project (docs/gate.md §1)";

/// What a run has to check.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Scope {
    /// Every check runs, but `python` only when the change needs it ([`PythonNeed`]); `note` says
    /// why when the reason is not a change to code.
    Every {
        /// Why no check is left out as docs-only, when it is not because the change touches code.
        note: Option<String>,
    },
    /// Only `commit-msg`, `data-licences` and `results` run: the change touches no path another
    /// check reads.
    DocsOnly,
    /// Only the checks of the gate's own package run: the change touches non-code paths and gate
    /// documents, which only the gate's checks and tests read.
    GateDocs,
}

/// Whether the change needs the `python` check, on top of what the [`Scope`] says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PythonNeed {
    /// It does, or the changed paths are not known.
    Needed,
    /// The changed paths are known, and none of them is Python.
    NotNeeded,
}

/// What a run checks. `gate` and `needs` both ask [`RunScope::runs`], so they cannot disagree.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RunScope {
    /// The scope of the change, for every check.
    pub scope: Scope,
    /// Whether the change needs the `python` check.
    pub python: PythonNeed,
}

impl RunScope {
    /// Whether `check` runs: the scope runs it, and for `python` the change needs it too.
    #[must_use]
    pub fn runs(&self, check: Check) -> bool {
        runs(&self.scope, check) && (check != Check::Python || self.python == PythonNeed::Needed)
    }

    /// Why `check`, which this run leaves out, is not needed, for the verdict table.
    #[must_use]
    pub fn not_needed_reason(&self, check: Check) -> &'static str {
        if runs(&self.scope, check) {
            NO_PYTHON_REASON
        } else {
            not_needed_reason(&self.scope)
        }
    }
}

/// Why a check that `scope` does not run is not needed.
fn not_needed_reason(scope: &Scope) -> &'static str {
    match scope {
        Scope::GateDocs => GATE_DOCS_REASON,
        Scope::DocsOnly | Scope::Every { .. } => NOT_NEEDED_REASON,
    }
}

/// Why `scope` leaves out no check, when it says so (`python` may still not be needed, see
/// [`PythonNeed`]); the gate prints it and shows it in the job summary.
#[must_use]
pub fn every_note(scope: &Scope) -> Option<String> {
    match scope {
        Scope::Every { note } => note.clone(),
        Scope::DocsOnly | Scope::GateDocs => None,
    }
}

/// Whether `check` runs under `scope`: every check does, but for a change that touches no code
/// only those of [`runs_for_docs`], and for one that touches gate documents those of
/// [`runs_for_gate_docs`].
fn runs(scope: &Scope, check: Check) -> bool {
    match scope {
        Scope::Every { .. } => true,
        Scope::DocsOnly => runs_for_docs(check),
        Scope::GateDocs => runs_for_gate_docs(check),
    }
}

/// Whether `check` runs under [`Scope::DocsOnly`]: `commit-msg`, `data-licences`, which looks at
/// what git tracks (a motion file can be added under any path), and `results`, which reads
/// `docs/results/`.
///
/// The match has no wildcard, so that a new check has to decide here whether it reads a non-code
/// path.
fn runs_for_docs(check: Check) -> bool {
    match check {
        Check::CommitMsg | Check::DataLicences | Check::Results => true,
        Check::Tools
        | Check::Fmt
        | Check::Clippy
        | Check::Test
        | Check::Docs
        | Check::Deny
        | Check::Lints
        | Check::AcTrace
        | Check::Python
        | Check::PrTitle
        | Check::PrBody
        | Check::Approval
        | Check::Github => false,
    }
}

/// Whether `check` runs under [`Scope::GateDocs`]: the checks that read a gate document, and those
/// that every change needs. No wildcard here either, for the same reason.
fn runs_for_gate_docs(check: Check) -> bool {
    match check {
        Check::Tools
        | Check::CommitMsg
        | Check::DataLicences
        | Check::Results
        | Check::Lints
        | Check::AcTrace
        | Check::Test => true,
        Check::Fmt
        | Check::Clippy
        | Check::Docs
        | Check::Deny
        | Check::Python
        | Check::PrTitle
        | Check::PrBody
        | Check::Approval
        | Check::Github => false,
    }
}

/// The packages the `test` check tests under `scope`: the gate package only for
/// [`Scope::GateDocs`], the workspace otherwise.
#[must_use]
pub fn test_packages(scope: &Scope) -> Packages {
    match scope {
        Scope::GateDocs => Packages::Gate,
        Scope::DocsOnly | Scope::Every { .. } => Packages::Workspace,
    }
}

fn every() -> Scope {
    Scope::Every { note: None }
}

fn every_because(note: impl Into<String>) -> Scope {
    Scope::Every {
        note: Some(note.into()),
    }
}

/// A run of every check, `python` included, because the change is not known.
fn whole_run(note: impl Into<String>) -> RunScope {
    RunScope {
        scope: every_because(note),
        python: PythonNeed::Needed,
    }
}

/// What a change needs: its [`Scope`], and `python` unless the changed paths are known and none of
/// them is Python ([`CodePaths::is_python`]).
#[must_use]
pub fn decide(changes: Result<Changes>, paths: &CodePaths) -> RunScope {
    let without_python = changes.as_ref().is_ok_and(|changes| {
        !changes.paths.is_empty() && !changes.paths.iter().any(|path| paths.is_python(path))
    });
    RunScope {
        python: if without_python {
            PythonNeed::NotNeeded
        } else {
            PythonNeed::Needed
        },
        scope: decide_scope(changes, paths),
    }
}

/// The scope of a change, by these rules in order: an unreadable change list, a `phase/`
/// branch and no changed path each run every check, with a note; only non-code paths is
/// docs-only; only non-code paths and gate documents, at least one of them a gate document, is
/// the gate-documents scope; anything else (code) runs every check without a note.
fn decide_scope(changes: Result<Changes>, paths: &CodePaths) -> Scope {
    let changes = match changes {
        Ok(changes) => changes,
        Err(error) => {
            return every_because(format!("the changed paths could not be read: {error}"));
        }
    };
    if changes
        .branch
        .as_deref()
        .is_some_and(|branch| branch.starts_with("phase/"))
    {
        return every_because(
            "the branch is a phase branch, and `ac-trace` reads the phase from it",
        );
    }
    if changes.paths.is_empty() {
        return every_because("no changed path was found");
    }
    if changes.paths.iter().all(|path| paths.is_non_code(path)) {
        return Scope::DocsOnly;
    }
    let all_non_code_or_gate_doc = changes
        .paths
        .iter()
        .all(|path| paths.is_non_code(path) || paths.is_gate_doc(path));
    if all_non_code_or_gate_doc {
        return Scope::GateDocs;
    }
    every()
}

/// What this run checks in the checkout at `root`: a push or any other event runs every check, a
/// pull request decides from its commits since `origin/main` (not its base, which can change
/// without a new run), and a run outside CI decides from the working tree.
/// Every run of every check for a reason other than a code change carries a note that says why.
#[must_use]
pub fn for_run(root: &Path, ci: Option<&CiEvent>) -> RunScope {
    match ci {
        Some(CiEvent::Push(_)) => {
            whole_run("this is a push, which has no pull request to narrow by")
        }
        Some(CiEvent::Other) => {
            whole_run("this event is not a pull request (a manual or scheduled run, for example)")
        }
        Some(CiEvent::PullRequest(pr)) => with_lists(root, |git, paths| {
            decide(changes::of_pull_request_against_main(git, pr), paths)
        }),
        None => with_lists(root, |git, paths| match changes::of_worktree(git) {
            Ok(Changes { branch: None, .. }) => {
                whole_run("HEAD is detached, so there is no branch")
            }
            other => decide(other, paths),
        }),
    }
}

/// Runs `decide_with` over the non-code lists of `root`; lists that cannot be read run every check.
fn with_lists(root: &Path, decide_with: impl FnOnce(&Git, &CodePaths) -> RunScope) -> RunScope {
    match CodePaths::load(root) {
        Ok(paths) => decide_with(&Git::new(root), &paths),
        Err(error) => whole_run(format!("the non-code list could not be read: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::ci::{PullRequestEvent, PushEvent};
    use crate::git::testing::{TestResult, commit, git, init_repo};
    use crate::verdict::{GATE_ORDER, PR_ONLY};

    const REAL_LISTS: &str = include_str!("../../gate/code-paths.toml");

    fn lists() -> CodePaths {
        CodePaths::parse(REAL_LISTS).expect("the real lists parse")
    }

    fn scope_of(changes: Result<Changes>, paths: &CodePaths) -> Scope {
        decide(changes, paths).scope
    }

    fn scope_for_run(root: &Path, ci: Option<&CiEvent>) -> Scope {
        for_run(root, ci).scope
    }

    fn changes(branch: &str, paths: &[&str]) -> Changes {
        Changes {
            branch: Some(branch.to_owned()),
            paths: paths.iter().map(|path| (*path).to_owned()).collect(),
        }
    }

    fn write(dir: &Path, path: &str, text: &str) -> TestResult {
        let full = dir.join(path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(full, text)?;
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn gate_document_changes_with_non_code_paths_are_the_gate_docs_scope() {
        let umbrella = "docs/specs/00-umbrella.md";
        for paths in [
            vec![umbrella],
            vec![umbrella, "docs/status.md"],
            vec!["docs/gate.md", "README.md"],
            vec!["CLAUDE.md"],
            vec![".claude/skills/motion-phase/SKILL.md", "docs/status.md"],
            vec![
                "docs/gate.md",
                "docs/specs/phases/P00-foundation-and-gate.md",
            ],
        ] {
            let scope = scope_of(Ok(changes("docs/x", &paths)), &lists());
            assert_eq!(scope, Scope::GateDocs, "{paths:?}");
        }
    }

    // AC: MP-00.3
    #[test]
    fn non_code_paths_alone_stay_docs_only() {
        let scope = scope_of(Ok(changes("docs/x", &["docs/status.md"])), &lists());
        assert_eq!(scope, Scope::DocsOnly);
    }

    // AC: MP-00.3
    #[test]
    fn a_gate_document_with_code_or_the_lists_runs_every_check() {
        for paths in [
            vec!["docs/specs/00-umbrella.md", "xtask/src/x.rs"],
            vec!["docs/specs/00-umbrella.md", "gate/code-paths.toml"],
            vec!["docs/gate.md", "gate/code-paths.toml"],
        ] {
            let scope = scope_of(Ok(changes("docs/x", &paths)), &lists());
            assert_eq!(scope, every(), "{paths:?}");
        }
    }

    // AC: MP-00.3
    #[test]
    fn a_gate_document_on_a_phase_branch_runs_every_check_with_a_note() {
        let scope = scope_of(
            Ok(changes("phase/P00-foundation-and-gate", &["docs/gate.md"])),
            &lists(),
        );
        assert!(note_of(&scope).contains("phase branch"), "{scope:?}");
    }

    // AC: MP-00.3
    #[test]
    fn the_gate_docs_scope_runs_exactly_the_gates_own_checks() {
        let every_check = GATE_ORDER
            .iter()
            .chain(PR_ONLY.iter())
            .chain([Check::Github].iter());
        for check in every_check {
            let expected = matches!(
                check,
                Check::Tools
                    | Check::CommitMsg
                    | Check::DataLicences
                    | Check::Results
                    | Check::Lints
                    | Check::AcTrace
                    | Check::Test
            );
            assert_eq!(runs(&Scope::GateDocs, *check), expected, "{}", check.name());
        }
    }

    #[test]
    fn test_packages_are_the_gate_package_for_gate_documents_only() {
        assert_eq!(test_packages(&Scope::GateDocs), Packages::Gate);
        assert_eq!(test_packages(&Scope::DocsOnly), Packages::Workspace);
        assert_eq!(test_packages(&every()), Packages::Workspace);
        assert_eq!(test_packages(&every_because("x")), Packages::Workspace);
    }

    // AC: MP-00.3
    #[test]
    fn the_reasons_name_their_scope_and_the_gate_docs_scope_has_no_every_note() {
        let gate_docs = not_needed_reason(&Scope::GateDocs);
        assert!(gate_docs.contains("gate documents"), "{gate_docs}");
        assert!(gate_docs.contains("docs/gate.md §1"), "{gate_docs}");
        assert_eq!(not_needed_reason(&Scope::DocsOnly), NOT_NEEDED_REASON);
        for reason in [NOT_NEEDED_REASON, GATE_DOCS_REASON] {
            assert!(reason.contains("`data-licences`"), "{reason}");
            assert!(reason.contains("`results`"), "{reason}");
        }
        assert_eq!(every_note(&Scope::GateDocs), None);
    }

    // AC: MP-00.3
    #[test]
    fn a_committed_gate_document_change_on_a_docs_branch_is_the_gate_docs_scope() -> TestResult {
        let dir = docs_repo()?;
        let path = dir.path();
        git(path, &["switch", "-q", "-c", "docs/x"])?;
        write(path, "docs/specs/00-umbrella.md", "u\n")?;
        commit(path, "docs: umbrella")?;
        assert_eq!(scope_for_run(path, None), Scope::GateDocs);
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn a_docs_only_scope_runs_only_the_checks_that_read_non_code_paths() {
        assert!(runs(&Scope::DocsOnly, Check::CommitMsg));
        assert!(runs(&Scope::DocsOnly, Check::DataLicences));
        assert!(runs(&Scope::GateDocs, Check::DataLicences));
        assert!(runs(&Scope::DocsOnly, Check::Results));
        assert!(runs(&Scope::GateDocs, Check::Results));
        assert!(!runs(&Scope::DocsOnly, Check::Clippy));
        assert!(!runs(&Scope::DocsOnly, Check::Lints));
        assert!(runs(&every(), Check::Clippy));
        assert!(runs(&every_because("x"), Check::Lints));
    }

    // AC: MP-00.3
    #[test]
    fn docs_only_changes_on_a_docs_branch_need_only_commit_msg() {
        let scope = scope_of(Ok(changes("docs/x", &["docs/a.md", "README.md"])), &lists());
        assert_eq!(scope, Scope::DocsOnly);
    }

    /// The note of a scope that runs every check; fails the test for any other scope or no note.
    fn note_of(scope: &Scope) -> &str {
        match scope {
            Scope::Every { note: Some(note) } => note,
            other => panic!("expected Every with a note, got {other:?}"),
        }
    }

    // AC: MP-00.3
    #[test]
    fn a_phase_branch_runs_every_check_with_a_note() {
        let scope = scope_of(
            Ok(changes("phase/P00-foundation-and-gate", &["docs/x.md"])),
            &lists(),
        );
        assert!(note_of(&scope).contains("phase branch"), "{scope:?}");
    }

    // AC: MP-00.3
    #[test]
    fn a_malformed_phase_branch_runs_every_check_with_a_note() {
        let scope = scope_of(Ok(changes("phase/foo", &["docs/x.md"])), &lists());
        assert!(note_of(&scope).contains("phase branch"), "{scope:?}");
    }

    // AC: MP-00.3
    #[test]
    fn the_old_probes_are_docs_only_whatever_their_files_are_called() {
        let scope = scope_of(Ok(changes("docs/x", &["reference/x/Cargo.toml"])), &lists());
        assert_eq!(scope, Scope::DocsOnly);
        let scope = scope_of(Ok(changes("docs/x", &["docs/x.py"])), &lists());
        assert_eq!(scope, every());
    }

    // AC: MP-00.3
    #[test]
    fn a_code_path_runs_every_check() {
        let scope = scope_of(
            Ok(changes("docs/x", &["docs/a.md", "xtask/src/x.rs"])),
            &lists(),
        );
        assert_eq!(scope, every());
    }

    // AC: MP-00.3
    #[test]
    fn an_unreadable_change_list_runs_every_check() {
        let error = crate::Error::Config {
            file: "somewhere".to_owned(),
            message: "boom-text".to_owned(),
        };
        let scope = scope_of(Err(error), &lists());
        assert!(note_of(&scope).contains("boom-text"), "{scope:?}");
    }

    // AC: MP-00.3
    #[test]
    fn no_change_runs_every_check_with_a_note() {
        let scope = scope_of(Ok(changes("docs/x", &[])), &lists());
        assert!(note_of(&scope).contains("no changed path"), "{scope:?}");
    }

    fn docs_repo() -> TestResult<tempfile::TempDir> {
        let dir = init_repo()?;
        let path = dir.path();
        write(path, "gate/code-paths.toml", REAL_LISTS)?;
        write(path, "README.md", "x\n")?;
        let initial = commit(path, "chore: initial")?;
        git(path, &["update-ref", "refs/remotes/origin/main", &initial])?;
        Ok(dir)
    }

    // AC: MP-00.3
    #[test]
    fn a_push_runs_every_check_with_a_note() -> TestResult {
        let dir = docs_repo()?;
        let event = CiEvent::Push(PushEvent {
            before: "a".to_owned(),
            after: "b".to_owned(),
        });
        let scope = scope_for_run(dir.path(), Some(&event));
        assert!(note_of(&scope).contains("push"), "{scope:?}");
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn a_manual_or_scheduled_run_runs_every_check_with_a_note() -> TestResult {
        let dir = docs_repo()?;
        let scope = scope_for_run(dir.path(), Some(&CiEvent::Other));
        assert!(note_of(&scope).contains("not a pull request"), "{scope:?}");
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn uncommitted_code_on_a_docs_branch_runs_every_check() -> TestResult {
        let dir = docs_repo()?;
        let path = dir.path();
        git(path, &["switch", "-q", "-c", "docs/x"])?;
        write(path, "docs/a.md", "a\n")?;
        commit(path, "docs: a")?;
        assert_eq!(scope_for_run(path, None), Scope::DocsOnly);
        write(path, "crates/a/src/b.rs", "// b\n")?;
        assert_eq!(scope_for_run(path, None), every());
        Ok(())
    }

    #[test]
    fn a_detached_head_runs_every_check_with_a_note() -> TestResult {
        let dir = docs_repo()?;
        git(dir.path(), &["switch", "-q", "--detach"])?;
        let scope = scope_for_run(dir.path(), None);
        assert!(note_of(&scope).contains("detached"), "{scope:?}");
        Ok(())
    }

    #[test]
    fn missing_lists_run_every_check_with_a_note() -> TestResult {
        let dir = init_repo()?;
        commit(dir.path(), "chore: initial")?;
        let scope = scope_for_run(dir.path(), None);
        assert!(note_of(&scope).contains("non-code list"), "{scope:?}");
        Ok(())
    }

    /// A pull request event with `action`, from `base` to `head` on the branch `head_ref`.
    fn pull_request(action: &str, base: &str, head: &str, head_ref: &str) -> CiEvent {
        CiEvent::PullRequest(PullRequestEvent {
            action: action.to_owned(),
            number: 1,
            title: "docs: a".to_owned(),
            body: None,
            base_sha: base.to_owned(),
            head_sha: head.to_owned(),
            head_ref: head_ref.to_owned(),
            label: (action == "labeled").then(|| "approved".to_owned()),
        })
    }

    /// `docs_repo` with a branch `docs/x` that adds `docs/a.md`: its base and head commits.
    fn docs_branch(path: &Path) -> TestResult<(String, String)> {
        let base = git(path, &["rev-parse", "HEAD"])?;
        git(path, &["switch", "-q", "-c", "docs/x"])?;
        write(path, "docs/a.md", "a\n")?;
        let head = commit(path, "docs: a")?;
        Ok((base, head))
    }

    // AC: MP-00.3
    #[test]
    fn a_pull_request_event_decides_from_its_commits() -> TestResult {
        let dir = docs_repo()?;
        let path = dir.path();
        let (base, head) = docs_branch(path)?;
        let event = |head_ref: &str| pull_request("opened", &base, &head, head_ref);
        assert_eq!(scope_for_run(path, Some(&event("docs/x"))), Scope::DocsOnly);
        let phase = scope_for_run(path, Some(&event("phase/P00-x")));
        assert!(note_of(&phase).contains("phase branch"), "{phase:?}");
        Ok(())
    }

    #[test]
    fn a_label_does_not_change_the_scope_of_a_pull_request() -> TestResult {
        let dir = docs_repo()?;
        let path = dir.path();
        let (base, head) = docs_branch(path)?;
        let labeled = pull_request("labeled", &base, &head, "docs/x");
        assert_eq!(scope_for_run(path, Some(&labeled)), Scope::DocsOnly);
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn a_changed_tracked_code_file_on_a_docs_branch_runs_every_check() -> TestResult {
        let dir = docs_repo()?;
        let path = dir.path();
        write(path, "crates/a/src/lib.rs", "// a\n")?;
        let main = commit(path, "feat: a")?;
        git(path, &["update-ref", "refs/remotes/origin/main", &main])?;
        docs_branch(path)?;
        assert_eq!(scope_for_run(path, None), Scope::DocsOnly);
        write(path, "crates/a/src/lib.rs", "// changed\n")?;
        assert_eq!(scope_for_run(path, None), every(), "unstaged");
        git(path, &["add", "crates/a/src/lib.rs"])?;
        assert_eq!(scope_for_run(path, None), every(), "staged");
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn a_retargeted_pull_request_is_judged_against_main() -> TestResult {
        let dir = docs_repo()?;
        let path = dir.path();
        git(path, &["switch", "-q", "-c", "feature/b"])?;
        write(path, "crates/a/src/lib.rs", "// a\n")?;
        let b_tip = commit(path, "feat: a")?;
        git(path, &["switch", "-q", "-c", "docs/x"])?;
        write(path, "docs/x.md", "x\n")?;
        let head = commit(path, "docs: x")?;
        // The event's base is B's tip: the paths since it are docs only, since main they are not.
        let event = pull_request("opened", &b_tip, &head, "docs/x");
        assert_eq!(scope_for_run(path, Some(&event)), every());
        // The same head with main's commit as base gives the same verdict: a base change cannot
        // alter it.
        let main = git(path, &["rev-parse", "origin/main"])?;
        let event = pull_request("opened", &main, &head, "docs/x");
        assert_eq!(scope_for_run(path, Some(&event)), every());
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn a_pull_request_without_origin_main_runs_every_check_with_a_note() -> TestResult {
        let dir = docs_repo()?;
        let path = dir.path();
        let (base, head) = docs_branch(path)?;
        git(path, &["update-ref", "-d", "refs/remotes/origin/main"])?;
        let event = pull_request("opened", &base, &head, "docs/x");
        let scope = scope_for_run(path, Some(&event));
        assert!(note_of(&scope).contains("could not be read"), "{scope:?}");
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn a_pull_request_whose_head_is_missing_runs_every_check_with_a_note() -> TestResult {
        let dir = docs_repo()?;
        let path = dir.path();
        let (base, _) = docs_branch(path)?;
        let missing = "0123456789abcdef0123456789abcdef01234567";
        let event = pull_request("opened", &base, missing, "docs/x");
        assert!(
            matches!(
                scope_for_run(path, Some(&event)),
                Scope::Every { note: Some(_) }
            ),
            "a head that is not in the repository"
        );
        Ok(())
    }

    /// The checks of the gate that a change to `paths` on `branch` does not need.
    fn not_needed(branch: &str, paths: &[&str]) -> Vec<Check> {
        let run = decide(Ok(changes(branch, paths)), &lists());
        GATE_ORDER
            .into_iter()
            .filter(|&check| !run.runs(check))
            .collect()
    }

    // AC: MP-00.7
    #[test]
    fn python_is_the_only_check_a_phase_branch_without_python_does_not_need() {
        assert_eq!(not_needed("phase/P02-x", &["a.rs"]), [Check::Python]);
        assert_eq!(not_needed("feat/x", &["a.rs"]), [Check::Python]);
        assert_eq!(
            not_needed("phase/P02-x", &["reference/x.py"]),
            [Check::Python]
        );
    }

    // AC: MP-00.7
    #[test]
    fn a_changed_python_file_or_project_file_needs_python() {
        // A deleted file and both names of a renamed one are changed paths like any other.
        for paths in [
            vec!["a.py"],
            vec!["a.py", "a.txt"],
            vec!["pkg/a.pyi", "a.rs"],
            vec!["uv.lock"],
            vec![".python-version"],
            vec!["pyproject.toml"],
            vec!["ruff.toml"],
            vec!["docs/ruff.toml"],
            vec!["docs/.ruff.toml"],
        ] {
            for branch in ["phase/P02-x", "docs/x"] {
                assert_eq!(not_needed(branch, &paths), [], "{branch} {paths:?}");
            }
        }
    }

    // AC: MP-00.7
    #[test]
    fn python_runs_when_the_changed_paths_are_not_known() -> TestResult {
        let unreadable = Err(crate::Error::Missing {
            what: "origin/main".to_owned(),
        });
        assert!(decide(unreadable, &lists()).runs(Check::Python));
        assert_eq!(not_needed("phase/P02-x", &[]), []);

        let dir = docs_repo()?;
        let push = CiEvent::Push(PushEvent {
            before: "a".to_owned(),
            after: "b".to_owned(),
        });
        for event in [push, CiEvent::Other] {
            let run = for_run(dir.path(), Some(&event));
            assert!(run.runs(Check::Python), "{event:?}");
        }
        git(dir.path(), &["switch", "-q", "--detach"])?;
        assert!(for_run(dir.path(), None).runs(Check::Python), "detached");
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn a_deleted_and_a_renamed_python_file_need_python() -> TestResult {
        let dir = docs_repo()?;
        let path = dir.path();
        write(path, "a.py", "x = 1\n")?;
        write(path, "b.py", "y = 2\n")?;
        let main = commit(path, "feat: python")?;
        git(path, &["update-ref", "refs/remotes/origin/main", &main])?;
        git(path, &["switch", "-q", "-c", "phase/P02-x"])?;
        write(path, "a.rs", "// a\n")?;
        assert!(!for_run(path, None).runs(Check::Python), "only a.rs");
        fs::remove_file(path.join("a.py"))?;
        assert!(for_run(path, None).runs(Check::Python), "deleted");
        git(path, &["checkout", "-q", "--", "a.py"])?;
        git(path, &["mv", "b.py", "b.txt"])?;
        let head = commit(path, "refactor: rename")?;
        assert!(for_run(path, None).runs(Check::Python), "renamed");
        let event = pull_request("opened", &main, &head, "phase/P02-x");
        assert!(for_run(path, Some(&event)).runs(Check::Python), "in CI");
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn the_reason_says_which_rule_left_the_check_out() {
        let phase = decide(Ok(changes("phase/P02-x", &["a.rs"])), &lists());
        assert_eq!(phase.not_needed_reason(Check::Python), NO_PYTHON_REASON);
        let docs = decide(Ok(changes("docs/x", &["docs/a.md"])), &lists());
        assert_eq!(docs.not_needed_reason(Check::Python), NOT_NEEDED_REASON);
        assert_eq!(docs.not_needed_reason(Check::Clippy), NOT_NEEDED_REASON);
    }
}
