//! Helpers of the tests: the header and steps of the example episode, and a counting stand-in.
//! The steps are the ones of `docs/contracts/examples/fall.episode.msgpack`; the stand-in is
//! synthetic.

use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use motion_formats::episode::{EndReason, EpisodeReader, Header, Step};
use motion_record::{RecordError, Recorder};

/// The path of the example episode.
pub fn example_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/contracts/examples/fall.episode.msgpack")
}

/// The header and the steps of the example episode.
pub fn example() -> (Header, Vec<Step>) {
    let file = File::open(example_path()).expect("the example opens");
    let reader = EpisodeReader::new(BufReader::new(file)).expect("the example has a header");
    let header = reader.header().clone();
    let steps = reader
        .collect::<Result<Vec<_>, _>>()
        .expect("the example reads");
    (header, steps)
}

/// What a [`Counter`] saw.
#[derive(Debug, Default)]
pub struct Seen {
    pub steps: u32,
    pub reason: Option<EndReason>,
}

/// A stand-in recorder: counts steps, keeps the reason, and fails on request.
pub struct Counter {
    pub seen: Arc<Mutex<Seen>>,
    pub fail_step_at: Option<u32>,
    pub fail_finish: bool,
}

impl Counter {
    /// A stand-in that never fails, and what it will have seen.
    pub fn new() -> (Self, Arc<Mutex<Seen>>) {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let counter = Self {
            seen: Arc::clone(&seen),
            fail_step_at: None,
            fail_finish: false,
        };
        (counter, seen)
    }
}

fn failure(what: &str) -> RecordError {
    RecordError::Viewer(what.into())
}

impl Recorder for Counter {
    fn step(&mut self, step: &Step) -> Result<(), RecordError> {
        let mut seen = self.seen.lock().expect("no panic while locked");
        seen.steps += 1;
        if self.fail_step_at == Some(step.step) {
            return Err(failure("step failed"));
        }
        Ok(())
    }

    fn finish(self: Box<Self>, reason: EndReason) -> Result<(), RecordError> {
        self.seen.lock().expect("no panic while locked").reason = Some(reason);
        if self.fail_finish {
            return Err(failure("finish failed"));
        }
        Ok(())
    }
}
