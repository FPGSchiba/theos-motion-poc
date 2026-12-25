//! Records episodes of the synthetic doll into memory.

use motion_formats::episode::{Contact, ContactOther, EndReason, Header, Step};
use motion_record::Recorder;
use motion_viewer::rerun_recorder::{RerunRecorder, Side};

use crate::rows::{Row, memory, rows};
use crate::support::{DOLL_MASS, rest_step};

/// A step with a helper force of half the weight and one contact.
pub fn busy_step(header: &Header, n: u32) -> Step {
    let mut step = rest_step(header, n);
    step.helper.force = [0.0, DOLL_MASS * 9.81 / 2.0, 0.0];
    step.contacts = vec![Contact {
        part: 0,
        other: ContactOther::Ground,
        point: [0.1, 0.0, 0.2],
        normal: [0.0, 1.0, 0.0],
        impulse: 2.0,
    }];
    step
}

/// Records a whole episode on side A and reads it back.
pub fn record(header: &Header, steps: &[Step]) -> Vec<Row> {
    let (stream, storage) = memory();
    let mut recorder = RerunRecorder::new(stream, Side::A, header).expect("a valid header");
    for step in steps {
        recorder.step(step).expect("fits");
    }
    Box::new(recorder)
        .finish(EndReason::Fell)
        .expect("a memory stream");
    rows(&storage)
}
