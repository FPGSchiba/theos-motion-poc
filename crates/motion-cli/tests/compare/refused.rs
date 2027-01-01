//! What `motion compare` refuses. Every target of an earlier run is there, and stays as it was.

use std::fs;
use std::path::Path;
#[cfg(windows)]
use std::process::Command;

use motion_compare::recordings::file_name;

use crate::TestResult;
use crate::inputs::{P08, P10};
use crate::repo::{Repo, stderr};

/// Runs the command, which must fail with `words` in its message and change nothing.
fn refused(repo: &Repo, args: &[&str], words: &[&str]) -> TestResult {
    let before = repo.everything()?;
    let output = repo.compare(args)?;
    let message = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{args:?}: {message}");
    for word in words {
        assert!(
            message.contains(word),
            "{args:?}: `{word}` is not in: {message}"
        );
    }
    assert!(before == repo.everything()?, "{args:?} changed a file");
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_file_that_is_no_report_is_not_replaced() -> TestResult {
    let repo = Repo::with_old()?;
    repo.write("docs/results/notes.json", "my notes")?;
    // An input in the place of an output too, so no result can be lost.
    for (out, name) in [
        ("docs/results/notes.json", "notes.json"),
        ("docs/results/r1.json", "r1.json"),
    ] {
        let words = ["--out (", name, "no report of `motion compare`"];
        refused(
            &repo,
            &["--r1", "docs/results/r1.json", "--out", out],
            &words,
        )?;
    }
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_file_that_is_no_answer_is_not_replaced() -> TestResult {
    let repo = Repo::with_old()?;
    let page = repo.read("docs/results/answer.md")?;
    for text in ["# My notes\n", "", &format!("\n{page}")] {
        repo.write("docs/results/answer.md", text)?;
        refused(&repo, &[], &["--answer (", "answer.md", "no answer of"])?;
    }
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_target_that_cannot_be_a_file_is_refused() -> TestResult {
    let repo = Repo::with_old()?;
    fs::create_dir(repo.path("docs/results/old"))?;
    for option in ["--out", "--answer"] {
        let args = [option, "docs/results/old"];
        refused(&repo, &args, &[&format!("{option} ("), "is no file"])?;
    }
    let same = ["--answer", "docs/results/comparison.json"];
    refused(&repo, &same, &["--out (", "is also --answer ("])?;
    fs::create_dir_all(repo.path("shown/walk-flat.rrd"))?;
    let words = ["walk-flat.rrd", "is no file"];
    refused(&repo, &["--rrd", "shown"], &words)
}

// AC: MP-11.1
#[test]
fn the_pairs_are_never_written_among_the_results() -> TestResult {
    let repo = Repo::with_old()?;
    for rrd in ["docs/results", "docs/Results/", "docs/results/new/pairs"] {
        refused(&repo, &["--rrd", rrd], &["--rrd (", "--out ("])?;
    }
    fs::create_dir(repo.path("pages"))?;
    let args = ["--answer", "pages/answer.md", "--rrd", "pages/pairs"];
    refused(&repo, &args, &["--rrd (", "--answer ("])
}

// AC: MP-11.1
#[test]
fn a_recording_that_is_missing_or_not_whole_is_refused() -> TestResult {
    let repo = Repo::with_old()?;
    // The last of all, so the others were fine.
    let last = repo.path(P10).join(file_name("walk-punch"));
    let whole = fs::read(&last)?;
    let words = [P10, "walk-punch.episode.msgpack"];
    fs::write(&last, &whole[..whole.len() - 1])?;
    refused(&repo, &[], &words)?;
    fs::write(&last, "no episode")?;
    refused(&repo, &[], &words)?;
    fs::remove_file(&last)?;
    refused(&repo, &[], &words)
}

// AC: MP-11.1
#[test]
fn swapped_folders_are_refused() -> TestResult {
    let repo = Repo::with_old()?;
    let args = ["--p08", P10, "--p10", P08];
    refused(&repo, &args, &["walk-flat.episode.msgpack", "`conditions`"])
}

// AC: MP-11.1
#[test]
fn a_judgement_that_is_missing_or_of_other_recordings_is_refused() -> TestResult {
    let repo = Repo::with_old()?;
    // Named by hand, the default place is no exception.
    for look in ["my look.json", "docs/results/look.json"] {
        refused(&repo, &["--look", look], &[look])?;
    }
    repo.write_other_look("docs/results/look.json")?;
    refused(&repo, &[], &["look.json", "`p08_sha256`", "walk-flat"])
}

// AC: MP-11.1
#[test]
fn a_results_file_of_another_question_is_refused() -> TestResult {
    let repo = Repo::with_old()?;
    let args = ["--r2", "docs/results/r3.json"];
    refused(&repo, &args, &["docs/results/r3.json", "`question` is R3"])
}

// AC: MP-12.2
#[test]
fn an_r4_that_is_missing_or_of_another_question_is_refused() -> TestResult {
    let repo = Repo::with_old()?;
    let missing = "docs/results/r4.json";
    refused(&repo, &["--r4", missing], &["cannot read", missing])?;
    let args = ["--r4", "docs/results/r3.json"];
    let words = ["docs/results/r3.json", "`question` is R3, not R4"];
    refused(&repo, &args, &words)
}

/// Makes a link that leads nowhere at `look.json` in `folder`.
#[cfg(unix)]
fn dangling_look(folder: &Path) -> TestResult {
    Ok(std::os::unix::fs::symlink(
        "nowhere",
        folder.join("look.json"),
    )?)
}

/// The same as a junction, since on Windows only some users may make links.
#[cfg(windows)]
fn dangling_look(folder: &Path) -> TestResult {
    let made = Command::new("cmd")
        .args(["/C", "mklink", "/J", "look.json", "nowhere"])
        .current_dir(folder)
        .output()?;
    assert!(made.status.success(), "{}", stderr(&made));
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_judgement_that_cannot_be_read_is_not_taken_for_none() -> TestResult {
    let repo = Repo::new()?;
    dangling_look(&repo.path("docs/results"))?;
    let output = repo.compare(&[])?;
    let message = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{message}");
    let words = "cannot read docs/results/look.json";
    assert!(message.contains(words), "{message}");
    assert!(!repo.path("docs/results/answer.md").exists());
    Ok(())
}
