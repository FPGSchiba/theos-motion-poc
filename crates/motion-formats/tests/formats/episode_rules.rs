//! The rules of §6.4 one by one: every rejection of the header and of a step names its path, by
//! the reader and by the writer. A malformed stream is made of the example's records as JSON values,
//! changed in one place.

use motion_formats::episode::{EpisodeWriter, Header, Step};
use serde_json::{Value, json};

use crate::episode::{
    add_extra_key, check, end_value, header_value, pop, push_copy, set, step_values, stream, typed,
};
use crate::support::{episode_header, parse_path, paths};

// --- rejections of the header -----------------------------------------------------------------

type Edit = fn(&mut Value);

const HASH_63: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde";
const HASH_UPPER: &str = "0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF";

/// Each rejection of the header: the path it names and the edit that breaks the rule.
const HEADER_RULES: &[(&str, &str, Edit)] = &[
    ("an invalid body", "header.body.parts[0].mass", |h| {
        set(h, "/body/parts/0/mass", json!(-1.0));
    }),
    ("an invalid scene", "header.scene.steps", |h| {
        set(h, "/scene/steps", json!(0));
    }),
    (
        "a shove on a missing part",
        "header.scene.shoves[0].part",
        |h| {
            set(h, "/scene/shoves/0/part", json!("no-such-part"));
        },
    ),
    ("a hash of 63 digits", "header.clips[0].sha256", |h| {
        set(h, "/clips/0/sha256", json!(HASH_63));
    }),
    ("an upper-case hash", "header.clips[1].sha256", |h| {
        set(h, "/clips/1/sha256", json!(HASH_UPPER));
    }),
    ("one hash too few", "header.clips", |h| pop(h, "/clips")),
    ("one hash too many", "header.clips", |h| {
        push_copy(h, "/clips");
    }),
    ("an empty controller", "header.controller", |h| {
        set(h, "/controller", json!(""));
    }),
    ("a bad commit", "header.commit", |h| {
        set(h, "/commit", json!("main"));
    }),
    ("a start state too few", "header.start", |h| {
        pop(h, "/start");
    }),
    ("a start state too many", "header.start", |h| {
        push_copy(h, "/start");
    }),
    ("an empty reward name", "header.rewards[0]", |h| {
        set(h, "/rewards/0", json!(""));
    }),
    ("a reward name twice", "header.rewards[1]", |h| {
        set(h, "/rewards/1", json!("upright"));
    }),
    ("invalid physics", "header.physics.steps_per_second", |h| {
        set(h, "/physics/steps_per_second", json!(0));
    }),
    ("a condition without a name", "header.conditions", |h| {
        set(h, "/conditions", json!({"": 1.0}));
    }),
];

fn header_paths_by_reader(header: &Value) -> Vec<String> {
    paths(check(&stream(header, step_values(), Some(end_value(3)))))
}

fn header_paths_by_writer(header: &Value) -> Vec<String> {
    let header: Header = serde_json::from_value(header.clone()).expect("still a header");
    paths(EpisodeWriter::new(Vec::new(), &header).map(|_| ()))
}

// AC: MP-01.4, MP-01.8
#[test]
fn every_rule_of_the_header_is_refused_with_its_path() {
    for (name, path, edit) in HEADER_RULES {
        let mut header = header_value();
        edit(&mut header);
        assert_eq!(header_paths_by_reader(&header), [*path], "reader, {name}");
        assert_eq!(header_paths_by_writer(&header), [*path], "writer, {name}");
    }
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_float_that_is_not_finite_is_refused_in_the_header_outside_the_start_state() {
    let mut header = episode_header();
    header.body.parts[0].mass = f32::NAN;
    let by_writer = paths(EpisodeWriter::new(Vec::new(), &header).map(|_| ()));
    assert_eq!(by_writer, ["header.body.parts[0].mass"]);
    let by_reader = paths(check(&typed(&header, &[], None)));
    assert_eq!(by_reader, ["header.body.parts[0].mass"]);

    let mut header = episode_header();
    header.scene.start.yaw = f32::INFINITY;
    let by_reader = paths(check(&typed(&header, &[], None)));
    assert_eq!(by_reader, ["header.scene.start.yaw"]);
}

// --- rejections of the steps ------------------------------------------------------------------

/// Each rejection of a step: the path, the step it is made in and the edit.
const STEP_RULES: &[(&str, &str, usize, Edit)] = &[
    ("a part too few", "step[1].parts", 1, |s| pop(s, "/parts")),
    ("a part too many", "step[2].parts", 2, |s| {
        push_copy(s, "/parts");
    }),
    ("a target too few", "step[1].targets", 1, |s| {
        pop(s, "/targets");
    }),
    ("a target too many", "step[0].targets", 0, |s| {
        push_copy(s, "/targets");
    }),
    ("a reward too few", "step[2].rewards", 2, |s| {
        pop(s, "/rewards");
    }),
    ("a reward too many", "step[1].rewards", 1, |s| {
        push_copy(s, "/rewards");
    }),
    (
        "a contact with a missing part",
        "step[1].contacts[0].part",
        1,
        |s| {
            set(s, "/contacts/0/part", json!(5));
        },
    ),
    (
        "a contact with a missing other part",
        "step[2].contacts[0].other",
        2,
        |s| {
            set(s, "/contacts/0/other", json!({"Part": 5}));
        },
    ),
    ("a first step that is 1", "step[0].step", 0, |s| {
        set(s, "/step", json!(1));
    }),
    ("a step that skips 1", "step[1].step", 1, |s| {
        set(s, "/step", json!(2));
    }),
    ("a step that repeats", "step[2].step", 2, |s| {
        set(s, "/step", json!(1));
    }),
];

fn steps_with(index: usize, edit: Edit) -> Vec<Value> {
    let mut steps = step_values();
    edit(&mut steps[index]);
    steps
}

fn step_paths_by_writer(steps: &[Value]) -> Vec<String> {
    let mut writer = EpisodeWriter::new(Vec::new(), &episode_header()).expect("valid header");
    for value in steps {
        let step: Step = serde_json::from_value(value.clone()).expect("still a step");
        if let Err(error) = writer.step(&step) {
            return paths(Err(error));
        }
    }
    Vec::new()
}

// AC: MP-01.4, MP-01.8
#[test]
fn every_rule_of_a_step_is_refused_with_its_path() {
    for (name, path, index, edit) in STEP_RULES {
        let steps = steps_with(*index, *edit);
        let bytes = stream(&header_value(), steps.clone(), Some(end_value(3)));
        assert_eq!(paths(check(&bytes)), [*path], "reader, {name}");
        assert_eq!(step_paths_by_writer(&steps), [*path], "writer, {name}");
    }
}

// AC: MP-01.4, MP-01.8
#[test]
fn an_end_with_the_wrong_count_is_refused() {
    for steps in [0, 2, 4] {
        let bytes = stream(&header_value(), step_values(), Some(end_value(steps)));
        assert_eq!(paths(check(&bytes)), ["end.steps"], "{steps}");
    }
}

// AC: MP-01.4, MP-01.8
#[test]
fn a_parse_error_in_a_step_names_the_step() {
    let steps = steps_with(1, |s| set(s, "/parts/0/position", json!("up")));
    let bytes = stream(&header_value(), steps, Some(end_value(3)));
    assert_eq!(parse_path(check(&bytes)), "step[1].parts[0].position");
}

// AC: MP-01.4, MP-01.8
#[test]
fn an_unknown_key_in_a_step_is_refused() {
    let mut steps = step_values();
    steps[1]["extra"] = json!(1);
    let bytes = stream(&header_value(), steps, Some(end_value(3)));
    assert_eq!(parse_path(check(&bytes)), "step[1].extra");
}

// AC: MP-01.4, MP-01.8
#[test]
fn an_unknown_key_in_the_header_or_the_end_is_refused() {
    let mut header = header_value();
    header["extra"] = json!(1);
    let bytes = stream(&header, step_values(), Some(end_value(3)));
    assert_eq!(parse_path(check(&bytes)), "header.extra");

    let mut end = end_value(3);
    end["extra"] = json!(1);
    let bytes = stream(&header_value(), step_values(), Some(end));
    assert_eq!(parse_path(check(&bytes)), "end.extra");
}

/// Each type of a step or the header that refuses a key of its own: the path and the edit.
const UNKNOWN_KEYS: &[(&str, usize, Edit)] = &[
    ("step[1].parts[0].extra", 1, |s| {
        add_extra_key(s, "/parts/0");
    }),
    ("step[1].targets[0].extra", 1, |s| {
        add_extra_key(s, "/targets/0");
    }),
    ("step[1].helper.extra", 1, |s| {
        add_extra_key(s, "/helper");
    }),
    ("step[1].contacts[0].extra", 1, |s| {
        add_extra_key(s, "/contacts/0");
    }),
];

// AC: MP-01.4, MP-01.8
#[test]
fn an_unknown_key_in_a_part_state_target_helper_contact_or_clip_hash_is_refused() {
    for (path, index, edit) in UNKNOWN_KEYS {
        let steps = steps_with(*index, *edit);
        let bytes = stream(&header_value(), steps, Some(end_value(3)));
        assert_eq!(parse_path(check(&bytes)), *path);
    }
    let mut header = header_value();
    add_extra_key(&mut header, "/clips/0");
    let bytes = stream(&header, step_values(), Some(end_value(3)));
    assert_eq!(parse_path(check(&bytes)), "header.clips[0].extra");
    let mut header = header_value();
    add_extra_key(&mut header, "/start/0");
    let bytes = stream(&header, step_values(), Some(end_value(3)));
    assert_eq!(parse_path(check(&bytes)), "header.start[0].extra");
}
