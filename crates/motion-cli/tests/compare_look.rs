//! `motion compare look` on the real binary. No viewer is ever opened: there is no `uvx` to find, or
//! a stand-in for it that fails. The results files and the recordings are synthetic.

#![cfg(test)]

use std::fs;
use std::io::Write;
use std::process::{Command, Output, Stdio};

#[path = "../../motion-compare/tests/compare/support/episodes.rs"]
mod episodes;
#[path = "compare/inputs.rs"]
mod inputs;
#[path = "compare/repo.rs"]
#[expect(
    dead_code,
    reason = "shared with the tests of `motion compare`, which use the rest of it"
)]
mod repo;
#[path = "../../motion-compare/tests/compare/support/results.rs"]
mod results;

use inputs::{P08, P10};
use repo::{Repo, stderr};

type TestResult = Result<(), Box<dyn std::error::Error>>;
type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

/// Runs `command` with `input`. It must fail with `words` in its message and change nothing.
/// Gives what it wrote to stdout.
fn refused(repo: &Repo, command: &mut Command, input: &str, words: &[&str]) -> ResultOf<String> {
    Ok(said(repo, command, input, words)?.0)
}

/// As [`refused`], with what it wrote to stdout and to stderr.
fn said(
    repo: &Repo,
    command: &mut Command,
    input: &str,
    words: &[&str],
) -> ResultOf<(String, String)> {
    let before = repo.everything()?;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    // The command may have ended before it reads anything.
    let _ = stdin.write_all(input.as_bytes());
    drop(stdin);
    let output: Output = child.wait_with_output()?;
    let message = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{message}");
    for word in words {
        assert!(message.contains(word), "`{word}` is not in: {message}");
    }
    assert!(before == repo.everything()?, "a file changed");
    Ok((String::from_utf8(output.stdout)?, message))
}

/// P10 in every scene and over all, and yes.
fn yes_to_all() -> String {
    format!("{}y\n", "10\n".repeat(11))
}

// AC: MP-11.1
#[test]
fn a_file_that_exists_is_refused_before_anything_else() -> TestResult {
    let repo = Repo::new()?;
    repo.write("docs/results/look.json", "my judgement")?;
    repo.write("other.json", "another one")?;
    // Its message would come first if the inputs were read before the check.
    fs::remove_file(repo.path("docs/results/r1.json"))?;
    for (args, name) in [
        (&["look"][..], "look.json"),
        (&["look", "--out", "other.json"], "other.json"),
    ] {
        let words = ["--out (", name, "exists already"];
        let text = refused(&repo, &mut repo.command(args), &yes_to_all(), &words)?;
        assert_eq!(text, "");
    }
    Ok(())
}

// AC: MP-11.1
#[test]
fn without_uvx_it_ends_at_once_and_writes_nothing() -> TestResult {
    let repo = Repo::new()?;
    // An empty folder as the whole `PATH`: no `uvx` can be found, whatever is installed.
    let empty = tempfile::tempdir()?;
    let mut command = repo.command(&["look", "--p08", P08, "--p10", P10]);
    command.env("PATH", empty.path());
    let mut words = vec!["`uvx` was not found", "nothing was written"];
    words.push("https://docs.astral.sh/uv/");
    let (text, message) = said(&repo, &mut command, &yes_to_all(), &words)?;
    // An option of `motion replay` only.
    assert!(!message.contains("--save"), "{message}");
    assert!(text.contains("only after its question"), "{text}");
    assert!(!text.contains("[q]"), "it asked something: {text}");
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_viewer_that_fails_leaves_only_to_show_again_or_to_stop() -> TestResult {
    let repo = Repo::new()?;
    // This test binary stands in for the viewer: it does not know `--from` and fails.
    let programs = tempfile::tempdir()?;
    let uvx = format!("uvx{}", std::env::consts::EXE_SUFFIX);
    fs::copy(std::env::current_exe()?, programs.path().join(uvx))?;
    let yes = yes_to_all();
    for (input, asked) in [("10\nr\n8\nq\n10\n", 4), (yes.as_str(), 13), ("", 1)] {
        let mut command = repo.command(&["look"]);
        command.env("PATH", programs.path());
        let text = refused(&repo, &mut command, input, &["nothing was written"])?;
        assert!(text.contains("the viewer failed"), "{text}");
        assert_eq!(text.matches("[r] show again").count(), asked, "{text}");
        assert!(!text.contains("[10]"), "{text}");
    }
    Ok(())
}

// AC: MP-11.1
#[test]
fn swapped_folders_are_refused() -> TestResult {
    let repo = Repo::new()?;
    let mut command = repo.command(&["look", "--p08", P10, "--p10", P08]);
    let words = ["walk-flat.episode.msgpack", "`conditions`"];
    let text = refused(&repo, &mut command, &yes_to_all(), &words)?;
    assert!(!text.contains("[q]"), "it asked something: {text}");
    Ok(())
}

// AC: MP-11.1
#[test]
fn an_option_before_look_is_a_usage_error() -> TestResult {
    let repo = Repo::new()?;
    let output = repo.compare(&["--p08", P08, "look"])?;
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    Ok(())
}
