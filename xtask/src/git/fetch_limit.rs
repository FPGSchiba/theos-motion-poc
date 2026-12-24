//! Tests of the time limit of a fetch, and the remote that never answers for the tests of others.

use std::net::TcpListener;
use std::path::Path;
use std::thread;
use std::time::Instant;

use super::testing::{TestResult, commit, git, init_repo};
use super::*;

/// How long the remote stays silent: much longer than the limits of the tests.
const SILENCE: Duration = Duration::from_secs(10);

/// The limit the tests give a fetch.
pub(crate) const SHORT: Duration = Duration::from_millis(500);

/// Points `origin` of the repository at `dir` to a port of this machine that takes the connection
/// and never says a word. git then waits, as it does for a network that hangs or for a password.
pub(crate) fn add_silent_origin(dir: &Path) -> TestResult {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let url = format!("git://{}/x.git", listener.local_addr()?);
    // The system accepts connections for as long as the listener lives.
    thread::spawn(move || {
        thread::sleep(SILENCE);
        drop(listener);
    });
    git(dir, &["remote", "add", "origin", &url])?;
    Ok(())
}

// AC: MP-00.8
#[test]
fn a_fetch_without_an_answer_is_stopped() -> TestResult {
    let dir = init_repo()?;
    commit(dir.path(), "chore: initial")?;
    add_silent_origin(dir.path())?;
    let repo = Git::new(dir.path()).with_fetch_limit(SHORT);
    let fetches: [fn(&Git) -> Result<()>; 2] = [
        |repo| repo.fetch_branch("main"),
        |repo| repo.fetch_pull_head(7),
    ];
    for fetch in fetches {
        let started = Instant::now();
        let result = fetch(&repo);
        assert!(
            matches!(
                &result,
                Err(Error::Command { status: None, stderr, .. })
                    if stderr == "it gave no answer within 500ms and was stopped"
            ),
            "{result:?}"
        );
        assert!(started.elapsed() < SILENCE / 2);
    }
    Ok(())
}
