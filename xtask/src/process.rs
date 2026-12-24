//! Running cargo as a child of the gate.
//!
//! The checks that are cargo commands (`fmt`, `clippy`, `test`, `docs`, `deny`) describe what to
//! run as [`CargoCommand`] values, which keeps their arguments testable without running them.
//! The child gets an argument list, never a shell. [`run_cargo`] shows the child's output;
//! [`capture_cargo`] reads it, and `cargo_output_showing_stderr` reads it while cargo's stderr
//! stays visible. `output_within` waits for a child that may hang.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use cargo_metadata::{Metadata, MetadataCommand};
use wait_timeout::ChildExt;

use crate::{Error, Result};

/// One cargo invocation: its arguments after `cargo`, and the environment variables to set on
/// the child on top of the inherited ones.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CargoCommand {
    /// The arguments, such as `["clippy", "--workspace", "--locked"]`.
    pub args: Vec<String>,
    /// Variables to set for the child, such as `("RUSTDOCFLAGS", "-D warnings")`.
    pub env: Vec<(String, String)>,
    /// Variables to remove from the child's environment, so that a value xtask itself inherited
    /// (such as `CARGO_TARGET_DIR`) does not reach it. `command()` removes these first, then
    /// sets `env`.
    pub env_remove: Vec<String>,
}

/// One run of a program that is not cargo, such as `cargo-nextest`: the program and its arguments.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Program {
    /// The program, found on the path.
    pub program: String,
    /// Its arguments.
    pub args: Vec<String>,
}

/// Runs the program in `root` with inherited stdin, stdout and stderr, and says whether it exited
/// with 0.
///
/// # Errors
///
/// Fails when the program cannot be started. One that runs and fails is `Ok(false)`.
pub fn run_program_in(root: &Path, program: &Program) -> Result<bool> {
    let cmd = CargoCommand {
        args: program.args.clone(),
        env: Vec::new(),
        env_remove: Vec::new(),
    };
    run_program(OsStr::new(&program.program), root, &cmd)
}

/// Runs `program` in `root` with `args` and reads what it wrote to stdout, like [`capture_cargo`]
/// does for cargo. This is for asking a tool for its version.
///
/// Returns the output when the program exited with 0, and `None` when it exited with anything
/// else or is not on the path (`ErrorKind::NotFound`), which is how a tool that is not installed
/// looks.
///
/// # Errors
///
/// Fails when the program exists but cannot be started, for example for lack of permission.
pub fn capture_found_program(root: &Path, program: &str, args: &[&str]) -> Result<Option<String>> {
    let cmd = CargoCommand {
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        env: Vec::new(),
        env_remove: Vec::new(),
    };
    match output_of(OsStr::new(program), root, &cmd) {
        Ok(output) => Ok(output_text(&output)),
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(start_error(OsStr::new(program), &cmd, &source)),
    }
}

/// Runs cargo in `root` with the command's arguments and environment, with stdin, stdout and
/// stderr inherited, and says whether it exited with 0.
///
/// The cargo that started `cargo xtask` (`$CARGO`) is used when there is one, so the checks run
/// with the same toolchain.
///
/// # Errors
///
/// Fails when cargo cannot be started. A cargo that runs and fails is `Ok(false)`.
pub fn run_cargo(root: &Path, cmd: &CargoCommand) -> Result<bool> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    run_program(&cargo, root, cmd)
}

/// Runs cargo in `root` like [`run_cargo`], but captures stdout instead of showing it, drops
/// stderr, and gives cargo no stdin. This is for asking a question, such as a tool's version.
///
/// Returns what cargo wrote to stdout when it exited with 0, and `None` when it exited with
/// anything else, which is what cargo does for a subcommand that is not installed.
///
/// # Errors
///
/// Fails when cargo cannot be started.
pub fn capture_cargo(root: &Path, cmd: &CargoCommand) -> Result<Option<String>> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    capture_program(&cargo, root, cmd)
}

/// Runs cargo in `root` like [`capture_cargo`], but lets cargo's stderr through to ours, so a
/// long command shows its progress to the person who runs it. (With `--message-format=json`
/// cargo writes the compiler's diagnostics to stdout as JSON, so they are captured, not shown.)
///
/// Returns the whole output, so the caller can say how cargo ended.
///
/// # Errors
///
/// Fails when cargo cannot be started.
pub(crate) fn cargo_output_showing_stderr(root: &Path, cmd: &CargoCommand) -> Result<Output> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    tracing::debug!(args = ?cmd.args, root = %root.display(), "capture, showing stderr");
    command(&cargo, root, cmd)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|source| Error::Command {
            program: cargo.to_string_lossy().into_owned(),
            args: cmd.args.clone(),
            status: None,
            stderr: source.to_string(),
        })
}

/// The workspace root as cargo names it, which is the one spelling to compare cargo's
/// paths against.
///
/// Cargo runs in `root` and builds every path from the kernel's spelling of its working
/// directory: macOS turns `/var/...` into `/private/var/...`, and a clone reached through a
/// symlink gets its target. The root as given can differ from that, and `fs::canonicalize` would
/// resolve more than cargo does on Windows (subst drives, junctions), so neither is used.
pub(crate) fn workspace_root(metadata: &Metadata) -> PathBuf {
    metadata.workspace_root.as_std_path().to_path_buf()
}

/// The metadata of the workspace at `root`, without the dependencies when `no_deps`.
///
/// # Errors
///
/// Fails when cargo cannot be started, fails, or writes something else than the metadata.
pub(crate) fn cargo_metadata(
    root: &Path,
    no_deps: bool,
    locked: bool,
    offline: bool,
) -> Result<Metadata> {
    let mut args = vec!["metadata", "--format-version", "1"];
    for (wanted, flag) in [
        (no_deps, "--no-deps"),
        (locked, "--locked"),
        (offline, "--offline"),
    ] {
        if wanted {
            args.push(flag);
        }
    }
    let command = CargoCommand {
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        env: Vec::new(),
        env_remove: Vec::new(),
    };
    let stdout = capture_cargo(root, &command)?.ok_or_else(|| Error::Missing {
        what: format!(
            "the metadata of the workspace: `cargo {}` failed, and what it said can quote the \
             manifests of the pull request, so it is not shown; run it in the repository to \
             read it",
            args.join(" ")
        ),
    })?;
    // Cargo writes the metadata as one line of JSON.
    let json = stdout
        .lines()
        .find(|line| line.starts_with('{'))
        .ok_or_else(|| metadata_parse_error("it has no JSON"))?;
    MetadataCommand::parse(json).map_err(|_| metadata_parse_error("it is not what was expected"))
}

fn metadata_parse_error(message: &str) -> Error {
    Error::Parse {
        what: "the output of `cargo metadata`".to_owned(),
        message: message.to_owned(),
    }
}

/// The program to run for rustc: `rustc_env` when it is not empty, else `rustc` in the folder of
/// `cargo` when there is one, else plain `rustc`.
pub fn rustc_program(cargo: Option<&OsStr>, rustc_env: Option<&OsStr>) -> OsString {
    if let Some(rustc) = rustc_env.filter(|rustc| !rustc.is_empty()) {
        return rustc.to_owned();
    }
    let beside = cargo
        .map(Path::new)
        .and_then(Path::parent)
        .filter(|folder| !folder.as_os_str().is_empty())
        .map(|folder| folder.join(format!("rustc{}", std::env::consts::EXE_SUFFIX)))
        .filter(|path| path.is_file());
    beside.map_or_else(|| OsString::from("rustc"), PathBuf::into_os_string)
}

fn capture_program(program: &OsStr, root: &Path, cmd: &CargoCommand) -> Result<Option<String>> {
    let output =
        output_of(program, root, cmd).map_err(|source| start_error(program, cmd, &source))?;
    Ok(output_text(&output))
}

/// Starts the program and waits for its output; stdin is closed and stderr is dropped.
fn output_of(program: &OsStr, root: &Path, cmd: &CargoCommand) -> std::io::Result<Output> {
    tracing::debug!(
        program = %program.to_string_lossy(),
        args = ?cmd.args,
        root = %root.display(),
        "capture"
    );
    command(program, root, cmd).output()
}

/// What the program wrote to stdout when it exited with 0, else `None`.
fn output_text(output: &Output) -> Option<String> {
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The error for a program that could not be started.
fn start_error(program: &OsStr, cmd: &CargoCommand, source: &std::io::Error) -> Error {
    Error::Command {
        program: program.to_string_lossy().into_owned(),
        args: cmd.args.clone(),
        status: None,
        stderr: source.to_string(),
    }
}

fn run_program(program: &OsStr, root: &Path, cmd: &CargoCommand) -> Result<bool> {
    tracing::debug!(
        program = %program.to_string_lossy(),
        args = ?cmd.args,
        env = ?cmd.env,
        root = %root.display(),
        "run"
    );
    let status = command(program, root, cmd)
        .status()
        .map_err(|source| Error::Command {
            program: program.to_string_lossy().into_owned(),
            args: cmd.args.clone(),
            status: None,
            stderr: source.to_string(),
        })?;
    Ok(status.success())
}

fn command(program: &OsStr, root: &Path, cmd: &CargoCommand) -> Command {
    let mut command = Command::new(program);
    for key in &cmd.env_remove {
        command.env_remove(key);
    }
    command
        .current_dir(root)
        .args(&cmd.args)
        .envs(cmd.env.iter().map(|(key, value)| (key, value)));
    command
}

/// The output of `child`, which has its stdout and stderr in pipes, when it ends within `limit`.
/// Otherwise the child is stopped and the answer is `None`. `stdin` is written to its input, if
/// that is a pipe, which is then closed.
///
/// The output is read while the child runs, so a large one cannot fill the pipe and stop it. The
/// limit holds for the end of the output too: a descendant can keep the pipes open after the child
/// has ended. Descendants are not stopped; the threads that read their output end with them.
///
/// # Errors
///
/// Fails when the child cannot be waited for or its output cannot be read.
pub(crate) fn output_within(
    mut child: Child,
    stdin: Option<String>,
    limit: Duration,
) -> std::io::Result<Option<Output>> {
    let started = Instant::now();
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        // A child that stops reading says why with its exit status.
        thread::spawn(move || pipe.write_all(text.as_bytes()));
    }
    let stdout = read_aside(child.stdout.take());
    let stderr = read_aside(child.stderr.take());
    let left = || limit.saturating_sub(started.elapsed());
    let ended = (|| {
        let Some(stdout) = received(&stdout, left())? else {
            return Ok(None);
        };
        let Some(stderr) = received(&stderr, left())? else {
            return Ok(None);
        };
        let status = child.wait_timeout(left())?;
        Ok(status.map(|status| Output {
            status,
            stdout,
            stderr,
        }))
    })();
    if !matches!(ended, Ok(Some(_))) {
        // Waiting after the kill leaves no zombie. A child that cannot be killed is not waited for.
        if let Err(error) = child.kill().and_then(|()| child.wait()) {
            tracing::debug!(%error, "the child could not be stopped");
        }
    }
    ended
}

/// Reads `pipe` to its end on a thread of its own; the answer arrives at the receiver.
fn read_aside(pipe: Option<impl Read + Send + 'static>) -> Receiver<std::io::Result<Vec<u8>>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let read = pipe.map_or(Ok(0), |mut pipe| pipe.read_to_end(&mut bytes));
        // Nobody listens any more after the limit.
        let _ = sender.send(read.map(|_| bytes));
    });
    receiver
}

/// What [`read_aside`] has read, or `None` when the pipe is still open after `limit`.
fn received(
    output: &Receiver<std::io::Result<Vec<u8>>>,
    limit: Duration,
) -> std::io::Result<Option<Vec<u8>>> {
    match output.recv_timeout(limit) {
        Ok(read) => read.map(Some),
        Err(RecvTimeoutError::Timeout) => Ok(None),
        Err(RecvTimeoutError::Disconnected) => {
            Err(std::io::Error::other("the output was not read to its end"))
        }
    }
}

/// Slow, chatty and forking children for tests, on every OS: the test binary runs one of its own
/// ignored tests as the child.
#[cfg(test)]
pub(crate) mod testing {
    use std::io::{self, Write};
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    /// How long a child hangs: much longer than the limits of the tests, and short enough that a
    /// descendant that nobody stops is soon gone.
    pub(crate) const HANG: Duration = Duration::from_secs(10);

    /// How many `#` the child of [`WRITES_MUCH`] writes: more than any pipe holds.
    pub(crate) const MUCH: usize = 5_000_000;

    pub(crate) const HANGS: &str = "hangs";
    pub(crate) const WRITES_MUCH: &str = "writes_much";
    pub(crate) const LEAVES_A_DESCENDANT: &str = "leaves_a_descendant";

    /// The program and the arguments that run the test `name` of this module as a child.
    pub(crate) fn child(name: &str) -> io::Result<(PathBuf, Vec<String>)> {
        let test = format!("process::testing::{name}");
        let args = ["--ignored", "--exact", &test].map(str::to_owned);
        Ok((std::env::current_exe()?, args.to_vec()))
    }

    #[test]
    #[ignore = "a child process that other tests start"]
    fn hangs() {
        std::thread::sleep(HANG);
    }

    #[test]
    #[ignore = "a child process that other tests start"]
    fn writes_much() -> io::Result<()> {
        io::stdout().write_all(&vec![b'#'; MUCH])
    }

    /// Ends at once; the descendant inherits stdout and stderr and keeps them open.
    #[test]
    #[ignore = "a child process that other tests start"]
    fn leaves_a_descendant() -> io::Result<()> {
        let (program, args) = child(HANGS)?;
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .spawn()
            .map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Starts the child `name` of [`testing`] with its output in pipes.
    fn start(name: &str) -> std::io::Result<Child> {
        let (program, args) = testing::child(name)?;
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }

    // AC: MP-00.8
    #[test]
    fn a_child_that_hangs_is_stopped_at_the_limit() -> std::io::Result<()> {
        let started = Instant::now();
        let output = output_within(start(testing::HANGS)?, None, Duration::from_millis(300))?;
        assert!(output.is_none(), "{output:?}");
        assert!(started.elapsed() < testing::HANG / 2);
        Ok(())
    }

    // AC: MP-00.8
    #[test]
    fn a_descendant_that_keeps_the_output_open_does_not_block() -> std::io::Result<()> {
        let started = Instant::now();
        let child = start(testing::LEAVES_A_DESCENDANT)?;
        let output = output_within(child, None, Duration::from_secs(2))?;
        assert!(output.is_none(), "{output:?}");
        assert!(started.elapsed() < testing::HANG / 2);
        Ok(())
    }

    // AC: MP-00.8
    #[test]
    fn a_large_output_is_read_in_full_while_waiting() -> std::io::Result<()> {
        let child = start(testing::WRITES_MUCH)?;
        let output = output_within(child, None, Duration::from_secs(60))?;
        let Some(output) = output else {
            panic!("the output was not read in time");
        };
        assert!(output.status.success(), "{:?}", output.status);
        // The test harness of the child writes a few lines of its own around it.
        let runs = output.stdout.split(|byte| *byte != b'#');
        assert_eq!(runs.map(<[u8]>::len).max(), Some(testing::MUCH));
        Ok(())
    }

    fn cmd(args: &[&str], env: &[(&str, &str)]) -> CargoCommand {
        CargoCommand {
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            env: env
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
            env_remove: Vec::new(),
        }
    }

    #[test]
    fn the_command_has_the_arguments_environment_and_directory() {
        let root = Path::new("some").join("root");
        let command = command(
            OsStr::new("cargo"),
            &root,
            &cmd(&["doc", "--locked"], &[("RUSTDOCFLAGS", "-D warnings")]),
        );
        assert_eq!(command.get_program(), "cargo");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            [OsStr::new("doc"), OsStr::new("--locked")]
        );
        assert_eq!(
            command.get_envs().collect::<Vec<_>>(),
            [(OsStr::new("RUSTDOCFLAGS"), Some(OsStr::new("-D warnings")))]
        );
        assert_eq!(command.get_current_dir(), Some(root.as_path()));
    }

    #[test]
    fn variables_to_remove_are_removed_from_the_child() {
        let mut cargo = cmd(&["check"], &[]);
        cargo.env_remove = vec!["CARGO_TARGET_DIR".to_owned()];
        let command = command(OsStr::new("cargo"), Path::new("."), &cargo);
        assert_eq!(
            command.get_envs().collect::<Vec<_>>(),
            [(OsStr::new("CARGO_TARGET_DIR"), None)]
        );
    }

    #[test]
    fn the_exit_status_decides_the_answer() -> crate::Result<()> {
        let root = std::env::current_dir().map_err(|source| crate::Error::Io {
            path: PathBuf::from("."),
            source,
        })?;
        let git = OsStr::new("git");
        // `check-ref-format` says nothing and exits 0 or 1, so the test output stays clean.
        assert!(run_program(
            git,
            &root,
            &cmd(&["check-ref-format", "refs/heads/ok"], &[])
        )?);
        assert!(!run_program(
            git,
            &root,
            &cmd(&["check-ref-format", "refs/heads/.."], &[])
        )?);
        Ok(())
    }

    #[test]
    fn the_output_of_a_successful_program_is_captured() -> crate::Result<()> {
        let root = std::env::current_dir().map_err(|source| crate::Error::Io {
            path: PathBuf::from("."),
            source,
        })?;
        let output = capture_program(OsStr::new("git"), &root, &cmd(&["--version"], &[]))?;
        assert!(
            output.is_some_and(|text| text.starts_with("git version")),
            "git --version did not say `git version`"
        );
        Ok(())
    }

    #[test]
    fn a_program_that_exits_with_failure_has_no_output() -> crate::Result<()> {
        let root = std::env::current_dir().map_err(|source| crate::Error::Io {
            path: PathBuf::from("."),
            source,
        })?;
        let output = capture_program(
            OsStr::new("git"),
            &root,
            &cmd(&["check-ref-format", "refs/heads/.."], &[]),
        )?;
        assert_eq!(output, None);
        Ok(())
    }

    #[test]
    fn rustc_is_the_one_in_the_environment_then_the_one_beside_cargo_then_the_one_on_the_path()
    -> crate::Result<()> {
        let dir = tempfile::tempdir().map_err(|source| crate::Error::Io {
            path: PathBuf::from("temporary directory"),
            source,
        })?;
        let io = |source| crate::Error::Io {
            path: dir.path().to_path_buf(),
            source,
        };
        let suffix = std::env::consts::EXE_SUFFIX;
        let cargo = dir.path().join(format!("cargo{suffix}"));
        let beside = dir.path().join(format!("rustc{suffix}"));
        std::fs::write(&cargo, "").map_err(io)?;

        // No rustc beside cargo: the one on the path.
        assert_eq!(
            rustc_program(Some(cargo.as_os_str()), None),
            OsString::from("rustc")
        );
        std::fs::write(&beside, "").map_err(io)?;
        assert_eq!(
            rustc_program(Some(cargo.as_os_str()), None),
            beside.as_os_str()
        );
        // `$RUSTC` comes first, unless it is empty.
        assert_eq!(
            rustc_program(Some(cargo.as_os_str()), Some(OsStr::new("my-rustc"))),
            OsString::from("my-rustc")
        );
        assert_eq!(
            rustc_program(Some(cargo.as_os_str()), Some(OsStr::new(""))),
            beside.as_os_str()
        );
        // A cargo without a folder (found on the path) or no cargo at all: the one on the path.
        assert_eq!(
            rustc_program(Some(OsStr::new("cargo")), None),
            OsString::from("rustc")
        );
        assert_eq!(rustc_program(None, None), OsString::from("rustc"));
        Ok(())
    }

    #[test]
    fn a_workspace_without_metadata_is_an_error_that_quotes_nothing() -> crate::Result<()> {
        let dir = tempfile::tempdir().map_err(|source| crate::Error::Io {
            path: PathBuf::from("temporary directory"),
            source,
        })?;
        let error = cargo_metadata(dir.path(), true, false, true)
            .err()
            .map(|error| error.to_string());
        let text = error.unwrap_or_default();
        assert!(
            text.contains("failed, and what it said can quote the manifests of the pull request"),
            "{text}"
        );
        assert!(!text.contains("  "), "{text}");
        Ok(())
    }

    #[test]
    fn a_program_that_cannot_start_is_a_command_error() {
        let root = std::env::temp_dir();
        let result = run_program(
            OsStr::new("xtask-no-such-program"),
            &root,
            &cmd(&["--flag"], &[]),
        );
        assert!(
            matches!(
                &result,
                Err(crate::Error::Command { program, args, status: None, .. })
                    if program == "xtask-no-such-program" && args == &["--flag"]
            ),
            "{result:?}"
        );
    }

    #[test]
    fn a_program_that_is_not_on_the_path_is_not_found_and_no_error() -> crate::Result<()> {
        let output = capture_found_program(
            &std::env::temp_dir(),
            "xtask-no-such-program",
            &["--version"],
        )?;
        assert_eq!(output, None);
        Ok(())
    }

    #[test]
    fn a_found_program_gives_its_output() -> crate::Result<()> {
        let output = capture_found_program(&std::env::temp_dir(), "git", &["--version"])?;
        assert!(output.is_some_and(|text| text.starts_with("git version")));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_cannot_be_started_for_another_reason_is_an_error() -> crate::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let io = |path: &Path| {
            let path = path.to_path_buf();
            move |source| crate::Error::Io { path, source }
        };
        let dir = tempfile::tempdir().map_err(io(Path::new("<temp>")))?;
        let script = dir.path().join("not-executable");
        std::fs::write(&script, "#!/bin/sh\n").map_err(io(&script))?;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o644))
            .map_err(io(&script))?;
        let program = script.to_string_lossy().into_owned();
        let result = capture_found_program(dir.path(), &program, &[]);
        assert!(
            matches!(&result, Err(crate::Error::Command { status: None, .. })),
            "{result:?}"
        );
        Ok(())
    }
}
