//! A recorder that feeds several recorders.

use motion_formats::episode::{EndReason, Step};

use crate::{RecordError, Recorder};

/// Feeds several recorders, for example a file and a viewer.
///
/// [`step`](Recorder::step) goes to all of them, then the first error is returned and the tee is
/// dead. [`finish`](Recorder::finish) finishes all of them, also after one fails, and returns the
/// first error: a viewer that fails at the end does not cost the file its end record. A dead tee
/// finishes nothing. An empty tee accepts everything.
pub struct Tee {
    recorders: Vec<Box<dyn Recorder>>,
    dead: bool,
}

impl Tee {
    /// A tee over `recorders`.
    #[must_use]
    pub fn new(recorders: Vec<Box<dyn Recorder>>) -> Self {
        Self {
            recorders,
            dead: false,
        }
    }
}

impl Recorder for Tee {
    fn step(&mut self, step: &Step) -> Result<(), RecordError> {
        if self.dead {
            return Err(RecordError::Dead);
        }
        let mut first = None;
        for recorder in &mut self.recorders {
            if let Err(error) = recorder.step(step) {
                first.get_or_insert(error);
            }
        }
        match first {
            Some(error) => {
                self.dead = true;
                Err(error)
            }
            None => Ok(()),
        }
    }

    fn finish(self: Box<Self>, reason: EndReason) -> Result<(), RecordError> {
        if self.dead {
            return Err(RecordError::Dead);
        }
        let mut first = None;
        for recorder in self.recorders {
            if let Err(error) = recorder.finish(reason) {
                first.get_or_insert(error);
            }
        }
        first.map_or(Ok(()), Err)
    }
}
