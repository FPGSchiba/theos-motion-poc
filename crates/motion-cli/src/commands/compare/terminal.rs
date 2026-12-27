//! The lines that are typed into the terminal, and Ctrl+C as their end.

use std::io::{self, BufRead, BufReader, IsTerminal, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use anyhow::Context;

#[cfg(test)]
mod tests;

/// How long Ctrl+C may take to reach this program after it ended the viewer. Both get it at the
/// same moment, and the viewer may be faster.
const GRACE: Duration = Duration::from_millis(200);

/// What the threads send.
enum Event {
    Line(String),
    Failed(io::Error),
    /// The end of the input, or Ctrl+C.
    End,
}

impl Event {
    fn into_line(self) -> io::Result<Option<String>> {
        match self {
            Self::Line(line) => Ok(Some(line)),
            Self::Failed(error) => Err(error),
            Self::End => Ok(None),
        }
    }
}

/// The lines of an input. They are read on a thread of their own, so that Ctrl+C also ends a
/// question that waits.
pub struct Lines {
    events: Receiver<Event>,
    sender: Sender<Event>,
    ended: Arc<AtomicBool>,
    /// Whether a line that came before anybody asked for it is dropped.
    drops_early: bool,
}

/// Ends [`Lines`] from another thread.
pub struct Stop {
    sender: Sender<Event>,
    ended: Arc<AtomicBool>,
}

impl Stop {
    /// Ends the lines, also those that were typed but not yet asked for.
    pub fn stop(&self) {
        // The flag first: whoever is woken by the event must find it.
        self.ended.store(true, Ordering::SeqCst);
        // Without a receiver nobody waits.
        let _ = self.sender.send(Event::End);
    }
}

impl Lines {
    /// The lines of stdin, with Ctrl+C as their end.
    ///
    /// # Errors
    /// A Ctrl+C handler that cannot be set, or a thread that cannot be started.
    pub fn start() -> anyhow::Result<Self> {
        let stdin = io::stdin();
        // Who types while the viewer is open has not seen the next question. A program that writes
        // into a pipe may give all its answers at once.
        let drops_early = stdin.is_terminal();
        let lines = Self::of(stdin, drops_early)?;
        let stop = lines.stop();
        ctrlc::set_handler(move || {
            stop.stop();
            tracing::info!("stopping: close the viewer if it is still open");
        })
        .context("cannot set the Ctrl+C handler")?;
        Ok(lines)
    }

    /// The lines of `input`. With `drops_early` only a line that comes while [`Lines::next`] waits
    /// for it counts.
    ///
    /// # Errors
    /// A thread that cannot be started.
    pub fn of(input: impl Read + Send + 'static, drops_early: bool) -> anyhow::Result<Self> {
        let (sender, events) = mpsc::channel();
        let to = sender.clone();
        thread::Builder::new()
            .name("lines".to_owned())
            .spawn(move || send_lines(input, &to))
            .context("cannot start the thread that reads the answers")?;
        Ok(Self {
            events,
            sender,
            ended: Arc::default(),
            drops_early,
        })
    }

    /// Something to end these lines with.
    pub fn stop(&self) -> Stop {
        Stop {
            sender: self.sender.clone(),
            ended: Arc::clone(&self.ended),
        }
    }

    /// Waits for the next line. `None` is the end of the input or Ctrl+C, and stays so.
    ///
    /// # Errors
    /// Input that cannot be read.
    pub fn next(&self) -> io::Result<Option<String>> {
        // What was typed before Ctrl+C stands before it in the channel, and does not count either.
        if self.is_stopped() {
            return Ok(None);
        }
        let line = self.wait()?;
        // Ctrl+C may have come together with the line.
        if line.is_none() || self.is_stopped() {
            self.ended.store(true, Ordering::SeqCst);
            return Ok(None);
        }
        Ok(line)
    }

    fn wait(&self) -> io::Result<Option<String>> {
        if self.drops_early
            && let Some(event) = self.drop_early()
        {
            return event.into_line();
        }
        self.events.recv().unwrap_or(Event::End).into_line()
    }

    /// Drops the lines that are there already. Gives what else is there.
    fn drop_early(&self) -> Option<Event> {
        for event in self.events.try_iter() {
            let Event::Line(line) = event else {
                return Some(event);
            };
            let line = line.trim();
            tracing::warn!("`{line}` was typed before the question: it does not count");
        }
        None
    }

    /// Whether the lines ended.
    pub fn is_stopped(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    /// [`Lines::is_stopped`] for the moment after the viewer was closed. It waits a little, since
    /// Ctrl+C may be why the viewer ended.
    pub fn is_stopped_after_viewer(&self) -> bool {
        thread::sleep(GRACE);
        self.is_stopped()
    }
}

/// Sends every line of `input`, then its end.
fn send_lines(input: impl Read, to: &Sender<Event>) {
    let mut input = BufReader::new(input);
    loop {
        let mut bytes = Vec::new();
        let event = match input.read_until(b'\n', &mut bytes) {
            Ok(0) => Event::End,
            // Any bytes are a line: one that is no answer is asked again.
            Ok(_) => Event::Line(String::from_utf8_lossy(&bytes).into_owned()),
            Err(error) => {
                // Without a receiver nobody waits.
                let _ = to.send(Event::Failed(error));
                Event::End
            }
        };
        let is_last = matches!(event, Event::End);
        if to.send(event).is_err() || is_last {
            return;
        }
    }
}
