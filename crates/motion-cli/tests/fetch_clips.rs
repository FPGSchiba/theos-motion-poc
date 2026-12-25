//! `motion fetch-clips` as a program: help, a missing list, and a refused licence. The clip list
//! is made up and nothing is downloaded.

#![cfg(test)]

use std::fs;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};

const BODY: &str = include_str!("../../../bodies/human.body.ron");
const TABLE: &str = "\
| File | Source | URL | Licence | Fetched | SHA-256 |
|---|---|---|---|---|---|
";

fn fetch_clips(folder: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_motion"))
        .current_dir(folder)
        .arg("fetch-clips")
        .args(args)
        .output()
        .expect("motion runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

// AC: MP-03.4
#[test]
fn help_names_the_arguments_their_defaults_and_the_root() {
    let output = fetch_clips(Path::new("."), &["--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = stdout(&output);
    for word in [
        "--list",
        "[default: clips/clips.ron]",
        "--data",
        "[default: data]",
        "root of the repository",
    ] {
        assert!(help.contains(word), "no `{word}` in {help}");
    }
}

// AC: MP-03.4
#[test]
fn a_list_that_is_not_there_says_where_to_run_the_command() {
    let folder = tempfile::tempdir().expect("a folder");
    let output = fetch_clips(folder.path(), &[]);
    assert_eq!(output.status.code(), Some(1));
    let error = stderr(&output);
    assert!(error.contains("clips.ron"), "{error}");
    assert!(error.contains("root of the repository"), "{error}");
}

// AC: MP-03.4
#[test]
fn a_refused_licence_fails_with_clip_and_reason_and_without_a_request() {
    let folder = tempfile::tempdir().expect("a folder");
    let root = folder.path();
    for name in ["bodies", "lists", "motion"] {
        fs::create_dir(root.join(name)).expect("a folder");
    }
    let server = TcpListener::bind("127.0.0.1:0").expect("a port");
    server.set_nonblocking(true).expect("does not block");
    let address = server.local_addr().expect("an address");
    let list = format!(
        "(version: 1, body: \"bodies/human.body.ron\", clips: [(name: \"kick\", title: \"Kick\", \
         author: \"Nobody\", url: \"https://{address}/kick.bvh\", licence: \"CC-BY-NC-4.0\", \
         sha256: \"{}\", unit: 1.0, map: \"clips/none.map.ron\", play: Cycle)])",
        "0".repeat(64)
    );
    fs::write(root.join("bodies/human.body.ron"), BODY).expect("writes");
    fs::write(root.join("lists/refused.ron"), list).expect("writes");
    fs::write(root.join("motion/LICENSES.md"), TABLE).expect("writes");

    let output = fetch_clips(root, &["--list", "lists/refused.ron", "--data", "motion"]);

    assert_eq!(output.status.code(), Some(1));
    let report = stdout(&output);
    assert!(
        report.contains("kick: FAILED") && report.contains("non-commercial"),
        "{report}"
    );
    let error = stderr(&output);
    assert!(error.contains("1 of 1 clips failed"), "{error}");
    let request = server.accept().map(|_| ()).expect_err("no request");
    assert_eq!(request.kind(), ErrorKind::WouldBlock);
    let table = fs::read_to_string(root.join("motion/LICENSES.md")).expect("reads");
    assert_eq!(table, TABLE);
}
