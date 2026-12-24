//! The logs of failed jobs and the digest lines made of them.
//!
//! GitHub stores the log of a job a little after it reports the job as failed, so a log that is not
//! there is asked for again. The lines are written as they come: the `FAIL` line of a check is out
//! before the wait for its log.

use std::collections::HashMap;
use std::io::Write;
use std::time::Duration;

use super::digest::digest;
use super::lines::Line;
use super::{Sleeper, write_line};
use crate::Result;
use crate::github::{CheckState, PullRequests};

/// How often the logs of one poll are asked for again, all of them together: a poll must not wait
/// longer because more jobs failed.
pub const LOG_RETRIES: u32 = 5;
/// The wait before each of them; together less than a minute.
pub const LOG_RETRY_WAIT: Duration = Duration::from_secs(10);

/// The digest lines of failed checks, read once per job link. Only a log that was read is kept; a
/// log that could not be read is tried again the next time the check is shown. A check that is
/// not a job, such as `GitGuardian`, has no log and no lines.
pub(super) struct JobLogs<'a> {
    github: &'a dyn PullRequests,
    digests: HashMap<String, Vec<String>>,
}

impl<'a> JobLogs<'a> {
    pub(super) fn new(github: &'a dyn PullRequests) -> Self {
        Self {
            github,
            digests: HashMap::new(),
        }
    }

    /// Writes the `lines` of one poll, with the digest in the place of each [`Line::Digest`].
    ///
    /// # Errors
    ///
    /// Fails only when `out` cannot be written to.
    pub(super) fn write(
        &mut self,
        lines: Vec<Line>,
        sleeper: &mut dyn Sleeper,
        out: &mut dyn Write,
    ) -> Result<()> {
        let mut retries = LOG_RETRIES;
        for line in lines {
            match line {
                Line::Text(text) => write_line(out, &text)?,
                Line::Digest(check) => {
                    for text in self.digest_of(&check, &mut retries, sleeper) {
                        write_line(out, &format!("    {text}"))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The digest lines of `check`, or one line that says why there is no log.
    fn digest_of(
        &mut self,
        check: &CheckState,
        retries: &mut u32,
        sleeper: &mut dyn Sleeper,
    ) -> Vec<String> {
        if !check.is_actions_job() {
            return Vec::new();
        }
        if let Some(lines) = self.digests.get(&check.link) {
            return lines.clone();
        }
        match self.read(&check.link, retries, sleeper) {
            Ok(log) => {
                let lines = digest(&log);
                self.digests.insert(check.link.clone(), lines.clone());
                lines
            }
            Err(error) => vec![format!("(log not available: {error})")],
        }
    }

    /// The log of the job `link`, asked for again while there are `retries` left.
    fn read(&self, link: &str, retries: &mut u32, sleeper: &mut dyn Sleeper) -> Result<String> {
        loop {
            match self.github.failed_log(link) {
                Err(error) if *retries > 0 => {
                    tracing::debug!(%error, "job log not available yet");
                    *retries -= 1;
                    sleeper.sleep(LOG_RETRY_WAIT);
                }
                result => return result,
            }
        }
    }
}
