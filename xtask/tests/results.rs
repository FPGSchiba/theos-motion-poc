//! The `results` check on real git repositories, through the library, the binary and the gate.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use xtask::checks::results;
use xtask::gate::{self, Selection};
use xtask::verdict::{Check, Finding, Verdict};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// A valid results file: the example of the contract.
const VALID: &str = include_str!("../../docs/contracts/examples/sweep.results.json");

fn git(dir: &Path, args: &[&str]) -> TestResult {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("git {args:?}: {}", String::from_utf8_lossy(&output.stderr)).into())
    }
}

fn repo() -> TestResult<tempfile::TempDir> {
    let dir = tempfile::tempdir()?;
    git(dir.path(), &["init", "--quiet"])?;
    Ok(dir)
}

fn write(root: &Path, path: &str, content: impl AsRef<[u8]>) -> TestResult {
    let full = root.join(path);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(full, content)?;
    Ok(())
}

/// [`VALID`] with `from` replaced by `to`; fails when `from` is not in it.
fn changed(from: &str, to: &str) -> TestResult<String> {
    if VALID.contains(from) {
        Ok(VALID.replacen(from, to, 1))
    } else {
        Err(format!("the example has no {from}").into())
    }
}

/// The files the findings name.
fn files(verdict: &Verdict) -> Vec<&str> {
    verdict
        .findings
        .iter()
        .map(|finding| finding.file.as_deref().unwrap_or("-"))
        .collect()
}

/// The one finding for `content` as a results file.
fn finding_for(content: impl AsRef<[u8]>) -> TestResult<Finding> {
    let dir = repo()?;
    write(dir.path(), "docs/results/r.json", content)?;
    let verdict = results::run(dir.path())?;
    match &verdict.findings[..] {
        [finding] if finding.file.as_deref() == Some("docs/results/r.json") => Ok(finding.clone()),
        other => Err(format!("expected one finding for the file, got {other:?}").into()),
    }
}

// AC: MP-01.7
#[test]
fn valid_files_the_answer_and_the_placeholder_pass() -> TestResult {
    let dir = repo()?;
    write(dir.path(), "docs/results/r1.json", VALID)?;
    write(dir.path(), "docs/results/sub/r2.json", VALID)?;
    write(dir.path(), "docs/results/answer.md", "# Answer\n")?;
    write(dir.path(), "docs/results/.gitkeep", "")?;
    // Only the folder of the results is judged.
    write(dir.path(), "docs/results.json", "{}")?;
    write(dir.path(), "docs/results-old/a.json", "{}")?;
    git(dir.path(), &["add", "-A"])?;
    write(dir.path(), "docs/results/new.json", VALID)?;
    let verdict = results::run(dir.path())?;
    assert_eq!(verdict, Verdict::pass(Check::Results));
    Ok(())
}

// AC: MP-01.7
#[test]
fn an_empty_and_a_missing_folder_pass() -> TestResult {
    let dir = repo()?;
    assert!(results::run(dir.path())?.passed(), "missing");
    fs::create_dir_all(dir.path().join("docs/results"))?;
    assert!(results::run(dir.path())?.passed(), "empty");
    Ok(())
}

// AC: MP-01.7
#[test]
fn a_broken_file_fails_tracked_or_not_and_at_any_depth() -> TestResult {
    let dir = repo()?;
    let broken = changed("\"cores\": 8", "\"cores\": 0")?;
    write(dir.path(), "docs/results/a.json", &broken)?;
    write(dir.path(), "docs/results/sub/deep/b.json", &broken)?;
    git(dir.path(), &["add", "-A"])?;
    write(dir.path(), "docs/results/new.json", &broken)?;
    write(dir.path(), "docs/results/good.json", VALID)?;
    let verdict = results::run(dir.path())?;
    assert_eq!(
        files(&verdict),
        [
            "docs/results/a.json",
            "docs/results/new.json",
            "docs/results/sub/deep/b.json"
        ]
    );
    for finding in &verdict.findings {
        assert!(finding.message.contains("machine.cores"), "{finding:?}");
    }
    Ok(())
}

// AC: MP-01.7
#[test]
fn a_finding_has_one_line_per_broken_rule() -> TestResult {
    let broken = changed("\"cores\": 8", "\"cores\": 0")?.replace("Synthetic CPU", "");
    let finding = finding_for(broken)?;
    let lines: Vec<&str> = finding.message.lines().collect();
    assert_eq!(
        lines,
        [
            "machine.cpu: must not be empty",
            "machine.cores: must be above 0"
        ]
    );
    Ok(())
}

// AC: MP-01.7
#[test]
fn a_key_that_cannot_be_read_is_named_with_its_line() -> TestResult {
    let finding = finding_for(changed("\"cores\": 8", "\"cores\": \"SECRET\"")?)?;
    assert_eq!(finding.line, Some(12));
    assert!(finding.message.contains("machine.cores"), "{finding:?}");
    assert!(!finding.message.contains("SECRET"), "{finding:?}");

    let finding = finding_for(changed("\"cores\": 8", "\"cores\": 8, \"extra\": 1")?)?;
    assert!(finding.message.contains("machine.extra"), "{finding:?}");
    Ok(())
}

// AC: MP-01.7
#[test]
fn a_missing_key_is_named_with_the_path_of_its_parent() -> TestResult {
    let finding = finding_for(changed(",\n    \"cores\": 8", "")?)?;
    assert!(finding.message.starts_with("machine: "), "{finding:?}");
    assert!(
        finding.message.contains("missing field `cores`"),
        "{finding:?}"
    );
    let finding = finding_for(changed("  \"dirty\": false,\n", "")?)?;
    assert!(
        finding.message.contains("missing field `dirty`"),
        "{finding:?}"
    );
    Ok(())
}

// AC: MP-01.7
#[test]
fn another_format_or_version_is_named_by_its_key() -> TestResult {
    let finding = finding_for(changed(
        "\"format\": \"results\"",
        "\"format\": \"SECRET\"",
    )?)?;
    assert!(finding.message.starts_with("format: "), "{finding:?}");
    assert!(!finding.message.contains("SECRET"), "{finding:?}");
    let finding = finding_for(changed("\"version\": 1", "\"version\": 4711")?)?;
    assert!(finding.message.starts_with("version: "), "{finding:?}");
    assert!(!finding.message.contains("4711"), "{finding:?}");
    Ok(())
}

// AC: MP-01.7
#[test]
fn every_other_kind_of_file_fails() -> TestResult {
    let dir = repo()?;
    let names = [
        "docs/results/json",
        "docs/results/notes.txt",
        "docs/results/sub/answer.md",
        "docs/results/x.JSON",
    ];
    for name in names {
        write(dir.path(), name, VALID)?;
    }
    assert_eq!(files(&results::run(dir.path())?), names);
    git(dir.path(), &["add", "-A"])?;
    assert_eq!(files(&results::run(dir.path())?), names);
    Ok(())
}

// AC: MP-01.7
#[test]
fn a_file_git_ignores_passes_unless_git_tracks_it() -> TestResult {
    let dir = repo()?;
    write(dir.path(), ".gitignore", "*.tmp\nlocal.json\n")?;
    write(dir.path(), "docs/results/a.tmp", "x")?;
    write(dir.path(), "docs/results/local.json", "{}")?;
    assert!(results::run(dir.path())?.passed());
    git(dir.path(), &["add", "-f", "docs/results/local.json"])?;
    assert_eq!(
        files(&results::run(dir.path())?),
        ["docs/results/local.json"]
    );
    Ok(())
}

// AC: MP-01.7
#[test]
fn a_tracked_file_that_is_deleted_on_disk_passes() -> TestResult {
    let dir = repo()?;
    write(dir.path(), "docs/results/a.json", "{}")?;
    write(dir.path(), "docs/results/sub/b.json", "{}")?;
    git(dir.path(), &["add", "-A"])?;
    fs::remove_file(dir.path().join("docs/results/a.json"))?;
    fs::remove_dir_all(dir.path().join("docs/results/sub"))?;
    assert!(results::run(dir.path())?.passed());
    Ok(())
}

// AC: MP-01.7
#[test]
fn a_file_that_is_not_utf8_fails() -> TestResult {
    let finding = finding_for(b"{\"format\": \"\xff\"}")?;
    assert!(finding.message.contains("UTF-8"), "{finding:?}");
    Ok(())
}

// AC: MP-01.7
#[test]
fn names_that_are_not_plain_are_judged_like_any_other() -> TestResult {
    let dir = repo()?;
    let names = ["docs/results/a b.json", "docs/results/l\u{e4}uf.json"];
    for name in names {
        write(dir.path(), name, "{}")?;
    }
    git(dir.path(), &["add", "-A"])?;
    assert_eq!(files(&results::run(dir.path())?), names);
    Ok(())
}

// AC: MP-01.7
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf8_fails_and_does_not_count_as_deleted() -> TestResult {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let dir = repo()?;
    let folder = dir.path().join("docs/results");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join(OsStr::from_bytes(b"bad\xff.json")), VALID)?;
    let verdict = results::run(dir.path())?;
    assert_eq!(verdict.findings.len(), 1, "{:?}", verdict.findings);
    Ok(())
}

// AC: MP-01.7
#[cfg(unix)]
#[test]
fn a_link_fails_whatever_it_is_called_and_wherever_it_leads() -> TestResult {
    use std::os::unix::fs::symlink;
    let dir = repo()?;
    write(dir.path(), "docs/other/good.json", VALID)?;
    fs::create_dir_all(dir.path().join("docs/results"))?;
    let names = [
        "docs/results/answer.md",
        "docs/results/folder",
        "docs/results/link.json",
        "docs/results/nowhere.json",
    ];
    symlink("../other/good.json", dir.path().join(names[0]))?;
    symlink("../other", dir.path().join(names[1]))?;
    symlink("../other/good.json", dir.path().join(names[2]))?;
    symlink("missing", dir.path().join(names[3]))?;
    assert_eq!(files(&results::run(dir.path())?), names);
    git(dir.path(), &["add", "-A"])?;
    assert_eq!(files(&results::run(dir.path())?), names);
    Ok(())
}

// AC: MP-01.7
#[cfg(unix)]
#[test]
fn the_folder_itself_must_not_be_a_link() -> TestResult {
    use std::os::unix::fs::symlink;
    let dir = repo()?;
    write(dir.path(), "docs/other/broken.json", "{}")?;
    symlink("other", dir.path().join("docs/results"))?;
    assert_eq!(files(&results::run(dir.path())?), ["docs/results"]);
    git(dir.path(), &["add", "-A"])?;
    assert_eq!(files(&results::run(dir.path())?), ["docs/results"]);
    Ok(())
}

// AC: MP-01.7
#[test]
fn a_repository_inside_the_folder_fails() -> TestResult {
    let dir = repo()?;
    let inner = dir.path().join("docs/results/inner");
    fs::create_dir_all(&inner)?;
    git(&inner, &["init", "--quiet"])?;
    write(&inner, "a.json", "{}")?;
    assert_eq!(files(&results::run(dir.path())?), ["docs/results/inner/"]);
    Ok(())
}

/// Files that hold a workflow command in a value, in a key and in the name of a condition.
fn hostile_files() -> TestResult<Vec<String>> {
    Ok(vec![
        changed("\"cores\": 8", "\"cores\": \"::error::boom\"")?,
        changed("\"cores\": 8", "\"cores\": 8, \"::error::boom\": 1")?,
        changed("\"question\": \"R1\"", "\"question\": \"\\n::error::boom\"")?,
        changed("\"max_up_force\": 300", "\"::error::boom\": true")?,
        changed("\"max_up_force\": 300", "\"\\n::error::boom\": true")?,
        changed("\"rapier\": {", "\"::error::boom\": {")?,
        changed("\"commit\": \"", "\"commit\": \"::error::boom")?,
        changed("\"format\": \"results\"", "\"format\": \"::error::boom\"")?,
        format!("{VALID}\n::error::boom"),
        "::error::boom".to_owned(),
    ])
}

// AC: MP-01.7
#[test]
fn a_finding_repeats_neither_a_command_in_a_value_nor_one_in_a_key() -> TestResult {
    for content in hostile_files()? {
        let finding = finding_for(&content)?;
        assert!(!finding.message.contains("boom"), "{finding:?}");
        assert!(!finding.message.contains("::"), "{finding:?}");
    }
    Ok(())
}

// AC: MP-01.7
#[test]
fn a_directory_that_is_not_a_work_tree_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    let error = results::run(dir.path()).err().ok_or("no error")?;
    assert!(error.to_string().contains("git"), "{error}");
    Ok(())
}

fn binary(root: &Path, args: &[&str], in_ci: bool) -> TestResult<Output> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    command
        .arg("--root")
        .arg(root)
        .args(args)
        .env_remove("GITHUB_ACTIONS")
        .env_remove("GITHUB_EVENT_NAME")
        .env_remove("GITHUB_EVENT_PATH")
        .env_remove("GITHUB_STEP_SUMMARY");
    if in_ci {
        command
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_EVENT_NAME", "workflow_dispatch")
            // The payload of such an event is not looked at.
            .env("GITHUB_EVENT_PATH", root.join("event.json"));
    }
    Ok(command.output()?)
}

// AC: MP-01.7
#[test]
fn both_names_of_the_command_judge_the_files() -> TestResult {
    let dir = repo()?;
    write(dir.path(), "docs/results/a.json", VALID)?;
    for name in ["results", "results-check"] {
        assert_eq!(
            binary(dir.path(), &[name], false)?.status.code(),
            Some(0),
            "{name}"
        );
    }
    write(dir.path(), "docs/results/a.json", "{}")?;
    let [plain, alias] =
        ["results", "results-check"].map(|name| binary(dir.path(), &[name], false));
    let (plain, alias) = (plain?, alias?);
    assert_eq!(plain.status.code(), Some(1));
    assert_eq!(plain, alias);
    let stdout = String::from_utf8_lossy(&plain.stdout);
    assert!(stdout.contains("docs/results/a.json"), "{stdout}");
    assert_eq!(
        binary(tempfile::tempdir()?.path(), &["results-check"], false)?
            .status
            .code(),
        Some(2)
    );
    Ok(())
}

// AC: MP-01.7
#[test]
fn under_github_actions_the_output_holds_only_our_own_commands() -> TestResult {
    let dir = repo()?;
    for (index, content) in hostile_files()?.iter().enumerate() {
        write(dir.path(), &format!("docs/results/r{index}.json"), content)?;
    }
    write(dir.path(), "event.json", "{}")?;
    let output = binary(dir.path(), &["results"], true)?;
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout)?;
    assert!(!stdout.contains("boom"), "{stdout}");
    let commands: Vec<&str> = stdout
        .lines()
        .filter(|line| line.trim_start().starts_with("::"))
        .collect();
    assert_eq!(commands.len(), hostile_files()?.len(), "{stdout}");
    for command in commands {
        assert!(
            command.starts_with("::error file=docs/results/r"),
            "{command}"
        );
    }
    Ok(())
}

/// A repository on the branch `docs/x`, which adds `docs/results/a.json` with `content` to `main`.
fn docs_branch(content: &str) -> TestResult<tempfile::TempDir> {
    let dir = repo()?;
    let root = dir.path();
    write(
        root,
        "gate/code-paths.toml",
        include_str!("../../gate/code-paths.toml"),
    )?;
    git(root, &["add", "-A"])?;
    git(root, &["commit", "--quiet", "-m", "chore: initial"])?;
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(root, &["switch", "--quiet", "-c", "docs/x"])?;
    write(root, "docs/results/a.json", content)?;
    git(root, &["add", "-A"])?;
    git(root, &["commit", "--quiet", "-m", "docs(results): add a"])?;
    Ok(dir)
}

// AC: MP-01.7
#[test]
fn the_gate_judges_the_files_of_a_docs_only_branch() -> TestResult {
    for (content, passes) in [("{}", false), (VALID, true)] {
        let dir = docs_branch(content)?;
        let outcome = gate::run(dir.path(), None, &Selection::default(), &mut Vec::new())?;
        let verdict = |check: Check| {
            outcome
                .verdicts
                .iter()
                .find(|verdict| verdict.check == check)
                .ok_or_else(|| format!("no verdict of {}", check.name()))
        };
        assert!(verdict(Check::Clippy)?.is_not_needed(), "docs only");
        let results = verdict(Check::Results)?;
        assert!(!results.is_not_needed());
        assert_eq!(results.passed(), passes, "{results:?}");

        let output = binary(dir.path(), &["gate", "--only", "results"], false)?;
        assert_eq!(output.status.code(), Some(i32::from(!passes)));
    }
    Ok(())
}
