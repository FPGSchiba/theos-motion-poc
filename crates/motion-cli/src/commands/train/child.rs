//! A child process whose whole tree is stopped together: a job object on Windows, a process group
//! elsewhere, killed when dropped (`process-wrap`).

use std::ffi::{OsStr, OsString};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use anyhow::Context;
use process_wrap::std::{ChildWrapper, CommandWrap, KillOnDrop};

/// How often the wait loop looks at the child and at the stop flag.
const POLL: Duration = Duration::from_millis(100);

/// How a child ended.
#[derive(Debug)]
pub enum Ended {
    /// It ended by itself, with this status.
    Exited(ExitStatus),
    /// The stop flag was set, and the whole tree was killed.
    Stopped,
}

/// Starts `program args` in a job object (Windows) / process group (else), kill on drop; waits,
/// polling `stop` every 100 ms; on `stop` kills the whole tree and returns [`Ended::Stopped`].
///
/// Output is inherited; input is closed.
///
/// On Windows the child counts as ended only when every process of its job has ended: a trainer
/// that leaves a process behind keeps this waiting until `stop` is set (Ctrl+C).
///
/// # Errors
/// A child that cannot be started, waited for or killed.
pub fn run(program: &OsStr, args: &[OsString], stop: &AtomicBool) -> anyhow::Result<Ended> {
    run_configured(program, args, stop, |_| {})
}

/// [`run`], with `configure` applied to the command before it starts (tests set its environment).
fn run_configured(
    program: &OsStr,
    args: &[OsString],
    stop: &AtomicBool,
    configure: impl FnOnce(&mut Command),
) -> anyhow::Result<Ended> {
    let mut child = spawn(program, args, configure)?;
    wait(&mut *child, stop, &program.to_string_lossy())
}

/// Starts the child in its job object or process group, killed when dropped.
fn spawn(
    program: &OsStr,
    args: &[OsString],
    configure: impl FnOnce(&mut Command),
) -> anyhow::Result<Box<dyn ChildWrapper>> {
    let mut command = CommandWrap::with_new(program, |command| {
        // The trainer reads no input, and a process group in the background that read the
        // terminal would be stopped by SIGTTIN.
        command.args(args).stdin(Stdio::null());
        configure(command);
    });
    #[cfg(windows)]
    command.wrap(process_wrap::std::JobObject);
    #[cfg(unix)]
    command.wrap(process_wrap::std::ProcessGroup::leader());
    command.wrap(KillOnDrop);
    command.spawn().with_context(|| {
        format!(
            "cannot start {}; is it installed and on the PATH?",
            program.to_string_lossy()
        )
    })
}

/// Waits for `child`, polling `stop` every [`POLL`]; on `stop` kills the tree if it still runs.
fn wait(child: &mut dyn ChildWrapper, stop: &AtomicBool, shown: &str) -> anyhow::Result<Ended> {
    loop {
        // The flag first: after Ctrl+C the trainer often ends by itself (on Windows the console
        // sends Ctrl+C to it too), and that is still a stop, not an ordinary end.
        if stop.load(Ordering::SeqCst) {
            if try_wait(child, shown)?.is_none() {
                child
                    .start_kill()
                    .with_context(|| format!("cannot stop {shown} and its processes"))?;
                child
                    .wait()
                    .with_context(|| format!("cannot wait for {shown} after stopping it"))?;
            }
            return Ok(Ended::Stopped);
        }
        if let Some(status) = try_wait(child, shown)? {
            return Ok(Ended::Exited(status));
        }
        thread::sleep(POLL);
    }
}

/// The child's status if the child (on Windows: every process of its job) has ended.
fn try_wait(child: &mut dyn ChildWrapper, shown: &str) -> anyhow::Result<Option<ExitStatus>> {
    child
        .try_wait()
        .with_context(|| format!("cannot wait for {shown}"))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Instant;

    use sysinfo::{Pid, ProcessStatus, ProcessesToUpdate, System};

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// The role of the test binary when it runs as a stand-in: `parent`, `grandchild` or `exit3`.
    const ROLE: &str = "MOTION_STANDIN";
    /// The folder the stand-ins write their pids into.
    const DIR: &str = "MOTION_STANDIN_DIR";
    /// The full name of [`standin`], so that a stand-in runs only that test.
    const STANDIN: &str = "commands::train::child::tests::standin";
    /// The longest the stand-ins may take to start.
    const START_LIMIT: Duration = Duration::from_secs(60);
    /// The longest the stopped tree may take to vanish.
    const GONE_LIMIT: Duration = Duration::from_secs(5);

    /// The arguments that make the test binary run only [`standin`].
    fn standin_args() -> Vec<OsString> {
        ["--exact", STANDIN, "--nocapture"]
            .map(OsString::from)
            .to_vec()
    }

    /// Writes this process's pid into `<dir>/<role>.pid`, whole or not at all.
    fn write_pid(dir: &Path, role: &str) -> std::io::Result<()> {
        let part = dir.join(format!("{role}.part"));
        std::fs::write(&part, std::process::id().to_string())?;
        std::fs::rename(part, dir.join(format!("{role}.pid")))
    }

    /// Not a test of its own: the body of the stand-in program. Without [`ROLE`] it returns at once.
    #[test]
    #[expect(
        clippy::exit,
        reason = "the stand-in must end with a chosen exit code, as a trainer would"
    )]
    fn standin() -> TestResult {
        let Ok(role) = std::env::var(ROLE) else {
            return Ok(());
        };
        if role == "exit3" {
            std::process::exit(3);
        }
        let dir = PathBuf::from(std::env::var(DIR)?);
        if role == "parent" {
            // Left running on purpose: stopping it is the job of the code under test.
            let _grandchild = std::process::Command::new(std::env::current_exe()?)
                .args(standin_args())
                .env(ROLE, "grandchild")
                .spawn()?;
        }
        write_pid(&dir, &role)?;
        thread::sleep(Duration::from_secs(60));
        Ok(())
    }

    /// Waits until `<dir>/<role>.pid` exists and reads it; gives up when `ended()` says the
    /// tree's root has already returned.
    fn read_pid(
        dir: &Path,
        role: &str,
        ended: &dyn Fn() -> bool,
    ) -> Result<Pid, Box<dyn std::error::Error>> {
        let path = dir.join(format!("{role}.pid"));
        let started = Instant::now();
        while !path.exists() {
            if ended() {
                return Err(format!("run returned before the {role} stand-in started").into());
            }
            if started.elapsed() > START_LIMIT {
                return Err(format!("the {role} stand-in did not start").into());
            }
            thread::sleep(POLL);
        }
        Ok(Pid::from_u32(
            std::fs::read_to_string(path)?.trim().parse()?,
        ))
    }

    /// Whether any of `pids` still runs (a zombie counts as ended).
    fn any_alive(system: &mut System, pids: &[Pid]) -> bool {
        system.refresh_processes(ProcessesToUpdate::Some(pids), true);
        pids.iter().any(|pid| {
            system
                .process(*pid)
                .is_some_and(|process| process.status() != ProcessStatus::Zombie)
        })
    }

    /// Sets the flag when dropped, also on an early return.
    struct StopOnDrop<'a>(&'a AtomicBool);

    impl Drop for StopOnDrop<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    // AC: MP-09.3
    #[test]
    fn stop_kills_the_whole_tree() -> TestResult {
        let dir = tempfile::tempdir()?;
        let program = std::env::current_exe()?;
        let stop = AtomicBool::new(false);
        let ended = thread::scope(|scope| -> Result<_, Box<dyn std::error::Error>> {
            let waiting = scope.spawn(|| {
                run_with_env(
                    program.as_os_str(),
                    &standin_args(),
                    &stop,
                    &[(ROLE, "parent"), (DIR, &dir.path().to_string_lossy())],
                )
            });
            // A failed pid read stops the tree too, instead of waiting out the stand-ins' sleep.
            let _stop_on_return = StopOnDrop(&stop);
            let ended = || waiting.is_finished();
            let pids = [
                read_pid(dir.path(), "parent", &ended)?,
                read_pid(dir.path(), "grandchild", &ended)?,
            ];
            stop.store(true, Ordering::SeqCst);
            let ended = waiting
                .join()
                .map_err(|_| "the waiting thread panicked")??;
            Ok((ended, pids))
        })?;
        let (ended, pids) = ended;
        assert!(matches!(ended, Ended::Stopped), "{ended:?}");
        let mut system = System::new()?;
        let started = Instant::now();
        while any_alive(&mut system, &pids) {
            assert!(
                started.elapsed() < GONE_LIMIT,
                "a stand-in still runs: {pids:?}"
            );
            thread::sleep(POLL);
        }
        Ok(())
    }

    // AC: MP-09.3
    #[test]
    fn the_childs_exit_code_comes_back() -> TestResult {
        let program = std::env::current_exe()?;
        let stop = AtomicBool::new(false);
        let ended = run_with_env(
            program.as_os_str(),
            &standin_args(),
            &stop,
            &[(ROLE, "exit3")],
        )?;
        assert!(
            matches!(&ended, Ended::Exited(status) if status.code() == Some(3)),
            "{ended:?}"
        );
        Ok(())
    }

    // AC: MP-09.3
    #[test]
    fn a_stop_wins_over_an_exit() -> TestResult {
        let program = std::env::current_exe()?;
        let mut child = spawn(program.as_os_str(), &standin_args(), |command| {
            command.env(ROLE, "exit3");
        })?;
        // The child has ended by itself before the flag is looked at, as after a Ctrl+C that
        // reached the trainer too.
        let started = Instant::now();
        while child.try_wait()?.is_none() {
            assert!(started.elapsed() < START_LIMIT, "the stand-in did not end");
            thread::sleep(POLL);
        }
        let stop = AtomicBool::new(true);
        let ended = wait(&mut *child, &stop, "the stand-in")?;
        assert!(matches!(ended, Ended::Stopped), "{ended:?}");
        Ok(())
    }

    /// [`run`] with environment variables set for the child only.
    fn run_with_env(
        program: &OsStr,
        args: &[OsString],
        stop: &AtomicBool,
        env: &[(&str, &str)],
    ) -> anyhow::Result<Ended> {
        run_configured(program, args, stop, |command| {
            for (key, value) in env {
                command.env(key, value);
            }
        })
    }
}
