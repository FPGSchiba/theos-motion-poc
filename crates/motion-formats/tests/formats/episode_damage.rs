//! A damaged episode never panics and never counts as complete: it is cut at every byte, a byte of
//! it is overwritten, and a length prefix of 4 GiB stands in for an array and for a string.

use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;

use motion_formats::FormatError;
use motion_formats::episode::{EndReason, EpisodeReader, EpisodeWriter};

use crate::support::{small_episode_bytes, small_header, small_steps};

/// A writer whose bytes can be counted while the episode writer owns it.
#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The length of the stream after the header and after each step.
fn record_ends() -> Vec<usize> {
    let header = small_header();
    let shared = Shared::default();
    let mut writer = EpisodeWriter::new(shared.clone(), &header).expect("valid header");
    let mut ends = vec![shared.0.borrow().len()];
    for step in &small_steps(&header) {
        writer.step(step).expect("valid step");
        ends.push(shared.0.borrow().len());
    }
    ends
}

/// Everything the reader gives for `bytes`: the steps, the error that ended it, and its `end()`.
fn read_to_the_end(bytes: &[u8]) -> (usize, Option<FormatError>, bool) {
    let mut reader = match EpisodeReader::new(bytes) {
        Ok(reader) => reader,
        Err(error) => return (0, Some(error), false),
    };
    let mut steps = 0;
    let mut failure = None;
    for item in reader.by_ref() {
        match item {
            Ok(_) => steps += 1,
            Err(error) => failure = Some(error),
        }
    }
    (steps, failure, reader.end().is_some())
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_stream_cut_at_any_byte_gives_its_whole_steps_and_then_incomplete() {
    let bytes = small_episode_bytes();
    let ends = record_ends();
    for cut in 0..bytes.len() {
        let whole = ends.iter().skip(1).filter(|&&end| end <= cut).count();
        let (steps, failure, ended) = read_to_the_end(&bytes[..cut]);
        assert!(!ended, "cut at {cut}: end() must be None");
        match failure {
            Some(FormatError::Incomplete { steps: counted }) => {
                assert_eq!(counted as usize, whole, "cut at {cut}");
                assert_eq!(steps, whole, "cut at {cut}");
            }
            other => panic!("cut at {cut}: expected Incomplete, got {other:?}"),
        }
    }
    let (steps, failure, ended) = read_to_the_end(&bytes);
    assert!(failure.is_none() && ended && steps == 2);
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_stream_that_ends_in_the_end_record_is_incomplete_with_all_steps() {
    let bytes = small_episode_bytes();
    let last_step_end = *record_ends().last().expect("records");
    assert!(bytes.len() > last_step_end + 1);
    let (steps, failure, ended) = read_to_the_end(&bytes[..=last_step_end]);
    assert_eq!(steps, 2);
    assert!(matches!(
        failure,
        Some(FormatError::Incomplete { steps: 2 })
    ));
    assert!(!ended);
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_byte_overwritten_never_panics_and_a_complete_stream_is_one() {
    let bytes = small_episode_bytes();
    for at in 0..bytes.len() {
        for value in [0xff, 0x00, 0xdd] {
            if bytes[at] == value {
                continue;
            }
            let mut damaged = bytes.clone();
            damaged[at] = value;
            let (steps, failure, ended) = read_to_the_end(&damaged);
            if failure.is_none() {
                assert!(ended, "byte {at} = {value:#x}: no error and no end");
                assert_eq!(steps, 2, "byte {at} = {value:#x}");
            } else {
                assert!(!ended, "byte {at} = {value:#x}: an error and an end");
            }
        }
    }
}

/// The offset of the first place `needle` occurs in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
        .expect("the needle is in the stream")
}

/// The stream with the one byte after `key` replaced by `marker`, which is followed by 16 bytes.
fn with_prefix_of_4_gib(key: &[u8], marker: u8) -> Vec<u8> {
    let bytes = small_episode_bytes();
    let at = find(&bytes, key) + key.len();
    let mut damaged = bytes[..at].to_vec();
    damaged.push(marker);
    damaged.extend([0xff; 4]);
    damaged.extend([0x61; 16]);
    damaged
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_length_prefix_of_4_gib_is_an_error_for_an_array_and_for_a_string() {
    // `parts` of the first step: array32; `controller` of the header: str32.
    for (key, marker) in [(&b"\xa5parts"[..], 0xdd), (&b"\xaacontroller"[..], 0xdb)] {
        let damaged = with_prefix_of_4_gib(key, marker);
        let (steps, failure, ended) = read_to_the_end(&damaged);
        assert!(
            matches!(failure, Some(FormatError::Incomplete { steps: 0 })),
            "{key:?}: {failure:?}"
        );
        assert!(steps == 0 && !ended);
    }
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_binary_or_an_ignored_value_with_a_huge_prefix_is_an_error_too() {
    // Inside a version 2 header the reader skips what it does not know: still no big allocation.
    for marker in [0xc6_u8, 0xdb, 0xdd, 0xdf] {
        let mut bytes = vec![0x81, 0xa6];
        bytes.extend(b"header");
        bytes.extend([0x82, 0xa6]);
        bytes.extend(b"format");
        bytes.push(0xa7);
        bytes.extend(b"episode");
        bytes.extend([0xa5]);
        bytes.extend(b"extra");
        bytes.push(marker);
        bytes.extend([0xff; 4]);
        bytes.extend([0x61; 16]);
        let (steps, failure, ended) = read_to_the_end(&bytes);
        assert!(
            matches!(failure, Some(FormatError::Incomplete { steps: 0 })),
            "{marker:#x}"
        );
        assert!(steps == 0 && !ended);
    }
}

#[test]
fn the_record_ends_are_in_the_order_of_the_stream() {
    let ends = record_ends();
    assert_eq!(ends.len(), 3);
    assert!(ends.windows(2).all(|w| w[0] < w[1]));
    assert!(*ends.last().expect("ends") < small_episode_bytes().len());
}

/// `depth` arrays inside each other around a 0.
fn nested(depth: usize) -> Vec<u8> {
    let mut bytes = vec![0x91; depth];
    bytes.push(0x00);
    bytes
}

// AC: MP-01.4, MP-01.8
#[test]
fn deep_nesting_is_an_error_and_not_a_stack_overflow() {
    // Under an unknown key of the header, which the envelope skips, and in a second header.
    let mut first = vec![0x81, 0xa6];
    first.extend(b"header");
    first.extend([0x81, 0xa5]);
    first.extend(b"extra");
    first.extend(nested(1000));
    assert!(matches!(
        read_to_the_end(&first).1,
        Some(FormatError::Parse { .. })
    ));

    let mut second = small_episode_bytes();
    let first_record_end = record_ends()[0];
    second.truncate(first_record_end);
    second.extend([0x81, 0xa6]);
    second.extend(b"header");
    second.extend(nested(1000));
    assert!(matches!(
        read_to_the_end(&second).1,
        Some(FormatError::Parse { .. })
    ));
}

/// Takes `limit` bytes in all, then fails once with an error, and works again after it.
struct FailsOnce {
    bytes: Vec<u8>,
    limit: usize,
    failed: bool,
}

impl Write for FailsOnce {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let room = self.limit.saturating_sub(self.bytes.len());
        if !self.failed && buf.len() > room {
            if room == 0 {
                self.failed = true;
                return Err(io::Error::other("the disk is full"));
            }
            self.bytes.extend_from_slice(&buf[..room]);
            return Ok(room);
        }
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_writer_that_failed_part_way_through_a_step_never_reports_success() {
    let header = small_header();
    let steps = small_steps(&header);
    let ends = record_ends();
    for partial in 0..(ends[1] - ends[0]) {
        for finish_at_once in [false, true] {
            let target = FailsOnce {
                bytes: Vec::new(),
                limit: ends[0] + partial,
                failed: false,
            };
            let mut writer = EpisodeWriter::new(target, &header).expect("the header fits");
            assert!(
                matches!(writer.step(&steps[0]), Err(FormatError::Io(_))),
                "{partial}"
            );
            if finish_at_once {
                let finished = writer.finish(EndReason::Finished);
                assert!(finished.is_err(), "{partial}: finish after a failed step");
            } else {
                assert!(
                    matches!(writer.step(&steps[0]), Err(FormatError::Io(_))),
                    "{partial}"
                );
                assert!(writer.step(&steps[1]).is_err(), "{partial}");
                assert!(writer.finish(EndReason::Finished).is_err(), "{partial}");
            }
        }
    }
}
