//! The interface and the tee, with stand-ins.

use crate::support::{Counter, example};
use motion_formats::episode::{EndReason, Step};
use motion_record::{RecordError, Recorder, Tee};

/// A loop that knows only the interface.
fn run(mut recorder: Box<dyn Recorder>, steps: &[Step]) -> Result<(), RecordError> {
    for step in steps {
        recorder.step(step)?;
    }
    recorder.finish(EndReason::Finished)
}

/// The message of the stand-in's own error inside a `Viewer`.
fn message(error: &RecordError) -> String {
    match error {
        RecordError::Viewer(inner) => inner.to_string(),
        other => panic!("expected the stand-in's error, got {other:?}"),
    }
}

// AC: MP-04.1
#[test]
fn a_loop_needs_only_the_interface() {
    let (_, steps) = example();
    let (counter, seen) = Counter::new();
    run(Box::new(counter), &steps).expect("the stand-in takes everything");
    let seen = seen.lock().expect("no panic while locked");
    assert_eq!(seen.steps as usize, steps.len());
    assert_eq!(seen.reason, Some(EndReason::Finished));
}

// AC: MP-04.1
#[test]
fn a_tee_gives_every_step_to_every_recorder() {
    let (_, steps) = example();
    let (a, seen_a) = Counter::new();
    let (b, seen_b) = Counter::new();
    let tee = Tee::new(vec![Box::new(a), Box::new(b)]);
    run(Box::new(tee), &steps).expect("both take everything");
    for seen in [seen_a, seen_b] {
        let seen = seen.lock().expect("no panic while locked");
        assert_eq!(seen.steps as usize, steps.len());
        assert_eq!(seen.reason, Some(EndReason::Finished));
    }
}

// AC: MP-04.1
#[test]
fn a_failing_recorder_makes_the_tee_dead_and_finishes_nothing() {
    let (_, steps) = example();
    let (a, seen_a) = Counter::new();
    let (mut b, seen_b) = Counter::new();
    b.fail_step_at = Some(1);
    let mut tee = Tee::new(vec![Box::new(a), Box::new(b)]);
    tee.step(&steps[0]).expect("the first step is fine");
    let error = tee.step(&steps[1]).expect_err("the second recorder fails");
    assert_eq!(
        message(&error),
        "step failed",
        "the error is the second's own"
    );
    assert!(matches!(error, RecordError::Viewer(_)));
    assert_eq!(
        seen_a.lock().expect("lock").steps,
        2,
        "the first still got the step"
    );
    assert!(matches!(tee.step(&steps[2]), Err(RecordError::Dead)));
    assert!(matches!(
        Box::new(tee).finish(EndReason::Fell),
        Err(RecordError::Dead)
    ));
    assert_eq!(seen_a.lock().expect("lock").reason, None);
    assert_eq!(seen_b.lock().expect("lock").reason, None);
    assert_eq!(
        seen_a.lock().expect("lock").steps,
        2,
        "nothing after the failure"
    );
}

// AC: MP-04.1
#[test]
fn a_failing_finish_does_not_keep_the_others_from_finishing() {
    let (_, steps) = example();
    let (mut a, seen_a) = Counter::new();
    a.fail_finish = true;
    let (b, seen_b) = Counter::new();
    let mut tee = Tee::new(vec![Box::new(a), Box::new(b)]);
    tee.step(&steps[0]).expect("fine");
    let error = Box::new(tee)
        .finish(EndReason::Stopped)
        .expect_err("the first fails");
    assert_eq!(message(&error), "finish failed");
    assert_eq!(
        seen_a.lock().expect("lock").reason,
        Some(EndReason::Stopped)
    );
    assert_eq!(
        seen_b.lock().expect("lock").reason,
        Some(EndReason::Stopped)
    );
}

// AC: MP-04.1
#[test]
fn an_empty_tee_accepts_everything() {
    let (_, steps) = example();
    run(Box::new(Tee::new(Vec::new())), &steps).expect("nothing to fail");
}
