//! The episode format: the example, the round trip bit for bit, and each rejection of §6.4 with the
//! path it names. A malformed stream is made of the example's records as JSON values, changed in
//! one place and written as `MessagePack`.

use std::io::{self, Read};

use motion_formats::FormatError;
use motion_formats::episode::{
    End, EndReason, EpisodeReader, EpisodeWriter, Header, PartState, Step,
};
use serde::Serialize;
use serde_json::{Value, json};

use crate::support::{episode_bytes, episode_header, episode_steps, example_bytes, write_episode};

/// What a stream that ended well holds.
pub(crate) struct Done {
    pub(crate) header: Header,
    pub(crate) steps: Vec<Step>,
    pub(crate) end: End,
}

/// Reads a whole stream; the first error of any kind is the result.
pub(crate) fn run(bytes: &[u8]) -> Result<Done, FormatError> {
    let mut reader = EpisodeReader::new(bytes)?;
    let steps = reader.by_ref().collect::<Result<Vec<_>, _>>()?;
    let end = reader.end().expect("a stream that ended well has an end");
    Ok(Done {
        header: reader.header().clone(),
        steps,
        end,
    })
}

pub(crate) fn check(bytes: &[u8]) -> Result<(), FormatError> {
    run(bytes).map(|_| ())
}

fn message(result: Result<(), FormatError>) -> String {
    match result {
        Err(FormatError::Parse { message, .. }) => message,
        other => panic!("expected a parse error, got: {other:?}"),
    }
}

fn bits_of(parts: &[PartState]) -> Vec<u32> {
    parts
        .iter()
        .flat_map(|p| {
            [
                p.position.as_slice(),
                &p.rotation,
                &p.velocity,
                &p.angular_velocity,
            ]
            .concat()
        })
        .map(f32::to_bits)
        .collect()
}

fn step_bits(step: &Step) -> Vec<u32> {
    let mut floats = Vec::new();
    floats.extend(step.targets.iter().flat_map(|t| [t.angle, t.velocity]));
    floats.extend(step.helper.force.iter().chain(&step.helper.torque));
    for c in &step.contacts {
        floats.extend(c.point.iter().chain(&c.normal).chain([&c.impulse]));
    }
    floats.extend(&step.rewards);
    let mut bits = bits_of(&step.parts);
    bits.extend(floats.into_iter().map(f32::to_bits));
    bits
}

// --- streams made of JSON values --------------------------------------------------------------

pub(crate) fn header_value() -> Value {
    serde_json::to_value(episode_header()).expect("a header is a JSON value")
}

pub(crate) fn step_values() -> Vec<Value> {
    let header = episode_header();
    episode_steps(&header)
        .iter()
        .map(|s| serde_json::to_value(s).expect("a step is a JSON value"))
        .collect()
}

pub(crate) fn end_value(steps: u32) -> Value {
    json!({"steps": steps, "reason": "Fell"})
}

/// Records as `MessagePack` maps with names.
pub(crate) fn encode(records: &[Value]) -> Vec<u8> {
    records
        .iter()
        .flat_map(|r| rmp_serde::to_vec_named(r).expect("a value is `MessagePack`"))
        .collect()
}

/// A stream of a header, steps and an end, every record under its tag.
pub(crate) fn stream(header: &Value, steps: Vec<Value>, end: Option<Value>) -> Vec<u8> {
    let mut records = vec![json!({ "header": header })];
    records.extend(steps.into_iter().map(|s| json!({ "step": s })));
    records.extend(end.map(|e| json!({ "end": e })));
    encode(&records)
}

fn good_stream() -> Vec<u8> {
    stream(&header_value(), step_values(), Some(end_value(3)))
}

/// Sets the value at the JSON pointer; fails when there is none, so an edit cannot miss.
pub(crate) fn set(value: &mut Value, pointer: &str, new: Value) {
    *value
        .pointer_mut(pointer)
        .unwrap_or_else(|| panic!("nothing at {pointer}")) = new;
}

/// Adds the key `extra` to the object at the pointer.
pub(crate) fn add_extra_key(value: &mut Value, pointer: &str) {
    let object = value.pointer_mut(pointer).and_then(Value::as_object_mut);
    object
        .expect("an object")
        .insert("extra".to_owned(), json!(1));
}

pub(crate) fn pop(value: &mut Value, pointer: &str) {
    let list = value.pointer_mut(pointer).and_then(Value::as_array_mut);
    assert!(list.expect("a list").pop().is_some(), "{pointer} is empty");
}

pub(crate) fn push_copy(value: &mut Value, pointer: &str) {
    let items = value
        .pointer_mut(pointer)
        .and_then(Value::as_array_mut)
        .expect("a list");
    let copy = items.last().expect("not empty").clone();
    items.push(copy);
}

/// Typed records for tests that need a header or step the writer would refuse (NaN in the header):
/// each is a map with one key, which is what the writer writes for a record.
#[derive(Serialize)]
struct Opening<'a> {
    header: &'a Header,
}

#[derive(Serialize)]
struct Stepping<'a> {
    step: &'a Step,
}

#[derive(Serialize)]
struct Ending {
    end: End,
}

pub(crate) fn typed(header: &Header, steps: &[Step], end: Option<End>) -> Vec<u8> {
    let mut bytes = rmp_serde::to_vec_named(&Opening { header }).expect("encodes");
    for step in steps {
        bytes.extend(rmp_serde::to_vec_named(&Stepping { step }).expect("encodes"));
    }
    if let Some(end) = end {
        bytes.extend(rmp_serde::to_vec_named(&Ending { end }).expect("encodes"));
    }
    bytes
}

// --- the example and the round trip -----------------------------------------------------------

const EXAMPLE: &str = "fall.episode.msgpack";

// AC: MP-01.4, MP-01.8
#[test]
fn the_example_loads_and_has_the_documented_shape() {
    let done = run(&example_bytes(EXAMPLE)).expect("the example loads");
    assert_eq!(done.steps.len(), 3);
    assert_eq!(
        done.end,
        End {
            steps: 3,
            reason: EndReason::Fell
        }
    );
    assert_eq!(done.header.rewards, ["upright", "effort"]);
    assert_eq!(done.header.start.len(), done.header.body.parts.len());
    assert!(done.header.conditions.is_some());
    assert_eq!(done.steps[1].contacts.len(), 1);
    assert_eq!(done.steps[2].contacts.len(), 1);
}

// AC: MP-01.4, MP-01.8
#[test]
fn the_committed_example_is_what_the_value_writes() {
    assert!(
        example_bytes(EXAMPLE) == episode_bytes(),
        "the example is stale: run the ignored test `write_the_example`"
    );
}

#[test]
#[ignore = "run by hand to write the example again"]
fn write_the_example() {
    let path = crate::support::contracts_dir()
        .join("examples")
        .join(EXAMPLE);
    std::fs::write(&path, episode_bytes()).expect("the example is written");
}

const NAN_PAYLOAD: f32 = f32::from_bits(0x7fc0_1234);
const NAN_SIGNALLING: f32 = f32::from_bits(0xffa0_0001);
const SUBNORMAL: f32 = f32::from_bits(1);

fn special_part() -> PartState {
    PartState {
        position: [NAN_PAYLOAD, f32::INFINITY, f32::NEG_INFINITY],
        rotation: [-0.0, SUBNORMAL, NAN_SIGNALLING, f32::MAX],
        velocity: [f32::MAX, SUBNORMAL, -0.0],
        angular_velocity: [NAN_SIGNALLING, NAN_PAYLOAD, f32::INFINITY],
    }
}

// AC: MP-01.4, MP-01.8
#[test]
fn every_float_comes_back_with_its_bits() {
    let mut header = episode_header();
    let mut steps = episode_steps(&header);
    header.start[0] = special_part();
    steps[1].parts[0] = special_part();
    steps[1].targets[0].angle = NAN_PAYLOAD;
    steps[1].targets[0].velocity = -0.0;
    steps[1].helper.force = [NAN_SIGNALLING, f32::NEG_INFINITY, SUBNORMAL];
    steps[1].helper.torque = [-0.0, NAN_PAYLOAD, NAN_SIGNALLING];
    steps[1].contacts[0].point = [NAN_PAYLOAD, -0.0, SUBNORMAL];
    steps[1].contacts[0].normal = [NAN_SIGNALLING, f32::NEG_INFINITY, -0.0];
    steps[1].contacts[0].impulse = NAN_PAYLOAD;
    steps[1].rewards = vec![NAN_PAYLOAD, -0.0];
    let bytes = write_episode(&header, &steps, EndReason::Stopped);

    let done = run(&bytes).expect("the episode reads back");
    assert_eq!(bits_of(&done.header.start), bits_of(&header.start));
    for (back, put) in done.steps.iter().zip(&steps) {
        assert_eq!(step_bits(back), step_bits(put));
        assert_eq!(back.step, put.step);
        let others = |step: &Step| step.contacts.iter().map(|c| c.other).collect::<Vec<_>>();
        assert_eq!(others(back), others(put));
    }
    assert_eq!(done.steps.len(), 3);
    assert_eq!(
        done.end,
        End {
            steps: 3,
            reason: EndReason::Stopped
        }
    );
}

// AC: MP-01.4, MP-01.8
#[test]
fn the_header_comes_back_whole() {
    let header = episode_header();
    let done = run(&episode_bytes()).expect("the episode reads back");
    assert_eq!(done.header, header);
    assert_eq!(done.header.conditions, header.conditions);
}

// AC: MP-01.4, MP-01.8
#[test]
fn an_episode_without_steps_or_conditions_reads_back() {
    let mut header = episode_header();
    header.conditions = None;
    let done = run(&write_episode(&header, &[], EndReason::Finished)).expect("reads back");
    assert_eq!(done.steps.len(), 0);
    assert!(done.header.conditions.is_none());
    assert_eq!(
        done.end,
        End {
            steps: 0,
            reason: EndReason::Finished
        }
    );
}

// --- rejections of the stream -----------------------------------------------------------------

// AC: MP-01.4, MP-01.8
#[test]
fn a_stream_that_does_not_start_with_a_header_is_refused() {
    let bytes = encode(&[
        json!({"step": step_values()[0]}),
        json!({"end": end_value(1)}),
    ]);
    assert!(message(check(&bytes)).contains("`header`"));
    let bytes = encode(&[json!({"end": end_value(0)})]);
    assert!(message(check(&bytes)).contains("`header`"));
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_json_text_is_a_parse_error_and_not_an_incomplete_episode() {
    let text = serde_json::to_vec(&json!({"header": header_value()})).expect("JSON");
    assert!(matches!(check(&text), Err(FormatError::Parse { .. })));
}

// AC: MP-01.4, MP-01.8
#[test]
fn an_empty_stream_and_a_cut_header_are_incomplete() {
    assert!(matches!(
        check(&[]),
        Err(FormatError::Incomplete { steps: 0 })
    ));
    let bytes = good_stream();
    let header_end = rmp_serde::to_vec_named(&json!({"header": header_value()}))
        .expect("MP")
        .len();
    for cut in [1, 5, header_end / 2, header_end - 1, header_end] {
        let error = check(&bytes[..cut]).expect_err("cut");
        assert!(
            matches!(error, FormatError::Incomplete { steps: 0 }),
            "{cut}: {error}"
        );
    }
}

// AC: MP-01.4, MP-01.8
#[test]
fn version_two_is_not_supported_whatever_else_the_header_holds() {
    let mut header = json!({"format": "episode", "version": 2, "future": "x".repeat(100_000)});
    header["other"] = json!([1, 2, 3]);
    let bytes = stream(&header, Vec::new(), None);
    assert!(matches!(
        check(&bytes),
        Err(FormatError::UnsupportedVersion {
            format: "episode",
            version: 2
        })
    ));
}

// AC: MP-01.4, MP-01.8
#[test]
fn an_episode_with_a_scene_of_version_one_is_refused_with_that_version() {
    let mut header = header_value();
    set(&mut header, "/scene/version", json!(1));
    let refused = message(check(&stream(&header, Vec::new(), None)));
    assert!(refused.contains("version 1 of `scene`"), "{refused}");
}

// AC: MP-01.4, MP-01.8
#[test]
fn another_format_is_refused() {
    let mut header = header_value();
    set(&mut header, "/format", json!("body"));
    let bytes = stream(&header, step_values(), Some(end_value(3)));
    assert!(matches!(
        check(&bytes),
        Err(FormatError::WrongFormat {
            expected: "episode"
        })
    ));
}

// AC: MP-01.4, MP-01.8
#[test]
fn anything_after_the_end_is_refused() {
    let mut bytes = good_stream();
    bytes.push(0);
    assert!(message(check(&bytes)).contains("after the end"));

    let mut twice = good_stream();
    twice.extend(good_stream());
    assert!(message(check(&twice)).contains("after the end"));
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_second_header_is_refused() {
    let mut records = vec![
        json!({"header": header_value()}),
        json!({"step": step_values()[0]}),
    ];
    records.push(json!({"header": header_value()}));
    assert!(message(check(&encode(&records))).contains("second header"));
}

// AC: MP-01.4, MP-01.8
#[test]
fn an_unknown_record_is_refused() {
    let mut records = vec![json!({"header": header_value()})];
    records.push(json!({"note": "hello"}));
    assert!(matches!(
        check(&encode(&records)),
        Err(FormatError::Parse { .. })
    ));
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_parse_error_at_the_end_of_the_stream_is_not_incomplete() {
    // A complete record of the wrong type, and a byte that is no `MessagePack` marker.
    let mut bytes = stream(&header_value(), step_values(), None);
    bytes.push(0xc1);
    assert!(matches!(check(&bytes), Err(FormatError::Parse { .. })));
    let mut bytes = stream(&header_value(), Vec::new(), None);
    bytes.extend(encode(&[json!({"step": 5})]));
    assert!(matches!(check(&bytes), Err(FormatError::Parse { .. })));
}

// --- the reader as an iterator ----------------------------------------------------------------

// AC: MP-01.4, MP-01.8
#[test]
fn the_reader_ends_after_the_first_error_and_has_no_end() {
    let mut steps = step_values();
    set(&mut steps[1], "/step", json!(7));
    let bytes = stream(&header_value(), steps, None);
    let mut reader = EpisodeReader::new(bytes.as_slice()).expect("the header is right");
    assert!(reader.next().expect("a first step").is_ok());
    assert!(reader.next().expect("an error").is_err());
    assert!(reader.next().is_none());
    assert!(reader.next().is_none());
    assert!(reader.end().is_none());
}

// AC: MP-01.4, MP-01.8
#[test]
fn the_end_is_known_only_once_the_stream_was_read_to_its_end() {
    let bytes = good_stream();
    let mut reader = EpisodeReader::new(bytes.as_slice()).expect("reads");
    assert!(reader.end().is_none());
    assert!(reader.next().is_some());
    assert!(reader.end().is_none());
    assert_eq!(reader.by_ref().count(), 2);
    assert_eq!(
        reader.end(),
        Some(End {
            steps: 3,
            reason: EndReason::Fell
        })
    );
    assert!(reader.next().is_none());
}

/// Gives `left` bytes of `data`, then an error that is not the end of the file.
struct Failing<'a> {
    data: &'a [u8],
    left: usize,
}

impl Read for Failing<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Err(io::Error::other("the disk went away"));
        }
        let n = buf.len().min(self.left).min(self.data.len());
        buf[..n].copy_from_slice(&self.data[..n]);
        self.data = &self.data[n..];
        self.left -= n;
        Ok(n)
    }
}

// AC: MP-01.4, MP-01.8
#[test]
fn an_io_error_is_io_and_not_incomplete() {
    let bytes = good_stream();
    // Inside the header, inside a step, and when asking for the byte after the end.
    for left in [10, bytes.len() / 2, bytes.len()] {
        let failing = Failing { data: &bytes, left };
        let result = EpisodeReader::new(failing)
            .and_then(|mut reader| reader.by_ref().collect::<Result<Vec<_>, _>>().map(|_| ()));
        assert!(
            matches!(result, Err(FormatError::Io(_))),
            "{left}: {result:?}"
        );
    }
}

// --- the writer -------------------------------------------------------------------------------

// AC: MP-01.4, MP-01.8
#[test]
fn the_writer_stays_usable_after_a_refused_step_and_wrote_nothing_of_it() {
    let header = episode_header();
    let steps = episode_steps(&header);
    let mut bad = steps[0].clone();
    bad.parts.pop();
    let mut writer = EpisodeWriter::new(Vec::new(), &header).expect("valid header");
    assert!(writer.step(&bad).is_err());
    for step in &steps {
        writer.step(step).expect("the good steps are written");
    }
    let bytes = writer.finish(EndReason::Fell).expect("the end is written");
    assert!(
        bytes == episode_bytes(),
        "the refused step left bytes in the stream"
    );
}

// --- records written as arrays ----------------------------------------------------------------

/// A record under its tag, with the content written by `content`: `{"<tag>": content}`.
fn tagged(tag: &str, content: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0x81, 0xa0 | u8::try_from(tag.len()).expect("a short tag")];
    bytes.extend(tag.as_bytes());
    bytes.extend(content);
    bytes
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_header_written_as_an_array_is_refused() {
    let header = rmp_serde::to_vec(&episode_header()).expect("array header");
    let mut bytes = tagged("header", &header);
    bytes.extend(encode(&[json!({"end": end_value(0)})]));
    assert!(matches!(check(&bytes), Err(FormatError::Parse { .. })));
}

// AC: MP-01.4
/// Documents what the reader does not refuse: the content of a step as an array is read in the
/// order the writer writes the fields (the page `episode.md` says so).
#[test]
fn a_step_written_as_an_array_is_still_read() {
    let header = episode_header();
    let steps = episode_steps(&header);
    let mut bytes = encode(&[json!({"header": header_value()})]);
    for step in &steps {
        bytes.extend(tagged(
            "step",
            &rmp_serde::to_vec(step).expect("array step"),
        ));
    }
    bytes.extend(encode(&[json!({"end": end_value(3)})]));
    let done = run(&bytes).expect("a step as an array is read");
    assert_eq!(done.steps, steps);
}
