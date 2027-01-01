use std::io::{Cursor, Write};

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Waits until the thread has read everything there is to read so far.
fn settle() {
    thread::sleep(Duration::from_millis(100));
}

// AC: MP-11.1
#[test]
fn the_lines_of_a_pipe_come_in_order_and_end() -> TestResult {
    let lines = Lines::of(Cursor::new(b"8\r\n\n\xff\n10"), false)?;
    settle();
    for expected in ["8", "", "\u{fffd}", "10"] {
        assert_eq!(lines.next()?.as_deref().map(str::trim), Some(expected));
    }
    assert_eq!(lines.next()?, None);
    assert_eq!(lines.next()?, None, "the end stays");
    Ok(())
}

// AC: MP-11.1
#[test]
fn a_waiting_question_ends_with_ctrl_c() -> TestResult {
    // Nothing is ever written to it, and it stays open.
    let (input, _keyboard) = io::pipe()?;
    let lines = Lines::of(input, true)?;
    let stop = lines.stop();
    let pressed = thread::spawn(move || {
        settle();
        stop.stop();
    });
    assert_eq!(lines.next()?, None);
    assert_eq!(lines.next()?, None, "the end stays");
    assert!(lines.is_stopped());
    pressed.join().map_err(|_| "the thread panicked")?;
    Ok(())
}

// AC: MP-11.1
#[test]
fn no_line_counts_after_ctrl_c_wherever_it_was_typed() -> TestResult {
    for drops_early in [false, true] {
        let (input, mut keyboard) = io::pipe()?;
        let lines = Lines::of(input, drops_early)?;
        assert!(!lines.is_stopped());
        keyboard.write_all(b"8\n8\n")?;
        settle();
        lines.stop().stop();
        keyboard.write_all(b"10\n")?;
        settle();
        assert!(lines.is_stopped());
        for _ in 0..4 {
            assert_eq!(lines.next()?, None, "drops early: {drops_early}");
        }
    }
    Ok(())
}

// AC: MP-11.1
#[test]
fn what_was_typed_before_the_question_is_dropped() -> TestResult {
    let (input, mut keyboard) = io::pipe()?;
    let lines = Lines::of(input, true)?;
    keyboard.write_all(b"8\n8\n")?;
    settle();
    let answered = thread::spawn(move || {
        settle();
        keyboard.write_all(b"10\n")
    });
    assert_eq!(lines.next()?.as_deref(), Some("10\n"));
    answered.join().map_err(|_| "the thread panicked")??;
    Ok(())
}

// AC: MP-11.1
#[test]
fn an_end_that_came_before_the_question_is_not_dropped() -> TestResult {
    let lines = Lines::of(Cursor::new(b"8\n"), true)?;
    settle();
    assert_eq!(lines.next()?, None);
    Ok(())
}

// AC: MP-11.1
#[test]
fn ctrl_c_that_arrives_a_little_after_the_viewer_ended_is_seen() -> TestResult {
    let (input, _keyboard) = io::pipe()?;
    let lines = Lines::of(input, true)?;
    let stop = lines.stop();
    let pressed = thread::spawn(move || {
        thread::sleep(GRACE / 4);
        stop.stop();
    });
    assert!(lines.is_stopped_after_viewer());
    pressed.join().map_err(|_| "the thread panicked")?;
    Ok(())
}

struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("broken"))
    }
}

// AC: MP-11.1
#[test]
fn input_that_cannot_be_read_is_an_error_and_then_the_end() -> TestResult {
    for drops_early in [false, true] {
        let lines = Lines::of(Broken, drops_early)?;
        settle();
        assert_eq!(lines.next().expect_err("broken").to_string(), "broken");
        assert_eq!(lines.next()?, None);
    }
    Ok(())
}
