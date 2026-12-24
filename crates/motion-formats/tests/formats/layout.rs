//! The layout format: the example loads, and each rejection of §6.3 names its path. Most tests
//! change the example in one place and compare the paths of the problems.

use motion_formats::FormatError;
use motion_formats::layout::{self, Layout, Unit};
use serde_json::{Value, json};

use crate::support::{change, example, parse_path, paths};

const EXAMPLE: &str = "reach.layout.json";

/// The example as a value.
fn reach() -> Layout {
    layout::load(&example(EXAMPLE)).expect("the example loads")
}

/// The example as a JSON value, changed by `edit`, written as text.
fn json_after(edit: impl FnOnce(&mut Value)) -> String {
    let mut value: Value = serde_json::from_str(&example(EXAMPLE)).expect("the example is JSON");
    edit(&mut value);
    value.to_string()
}

/// The paths of the problems of the example after `edit` of the value.
fn edited(edit: impl FnOnce(&mut Layout)) -> Vec<String> {
    let mut layout = reach();
    edit(&mut layout);
    paths(layout::validate(&layout))
}

/// The paths of the problems of the example after `edit` of its JSON.
fn load_after(edit: impl FnOnce(&mut Value)) -> Vec<String> {
    paths(layout::load(&json_after(edit)).map(|_| ()))
}

fn none() -> Vec<String> {
    Vec::new()
}

fn at(path: &str) -> Vec<String> {
    vec![path.to_owned()]
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|&n| (*n).to_owned()).collect()
}

// AC: MP-01.3, MP-01.8
#[test]
fn the_example_loads_and_has_the_documented_shape() {
    let layout = reach();
    assert_eq!(layout.name, "reach");
    assert_eq!(layout.layout_version, 1);
    assert_eq!(layout.observations.len(), 2);
    assert_eq!(layout.actions.len(), 1);
    assert!(layout.observations[0].description.contains("Synthetic"));
    assert_eq!(layout.actions[0].low, [-0.5, -0.25]);
    assert_eq!(layout.actions[0].high, [0.5, 0.25]);
    assert_eq!(layout.file_name(), "reach.v1.json");
}

// AC: MP-01.3, MP-01.8
#[test]
fn the_example_saves_as_indented_json_and_loads_again() {
    let layout = reach();
    let text = layout::save(&layout).expect("valid");
    assert!(text.contains("\n  \"name\""), "indented");
    assert!(text.ends_with('\n'));
    assert_eq!(layout::load(&text).expect("loads"), layout);
}

// AC: MP-01.3, MP-01.8
#[test]
fn save_refuses_an_invalid_layout() {
    let mut layout = reach();
    layout.layout_version = 0;
    assert_eq!(
        paths(layout::save(&layout).map(|_| ())),
        at("layout_version")
    );
}

// AC: MP-01.3, MP-01.8
#[test]
fn the_format_and_version_keys_are_checked_first() {
    let wrong = change(&example(EXAMPLE), "\"layout\"", "\"clip\"");
    assert!(matches!(
        layout::load(&wrong),
        Err(FormatError::WrongFormat { expected: "layout" })
    ));
    let v2 = change(
        &example(EXAMPLE),
        "\"version\": 1",
        "\"version\": 2, \"later\": 1",
    );
    assert!(matches!(
        layout::load(&v2),
        Err(FormatError::UnsupportedVersion {
            format: "layout",
            version: 2
        })
    ));
}

// AC: MP-01.3, MP-01.8
#[test]
fn an_unknown_key_is_a_parse_error_at_every_level() {
    let top = layout::load(&json_after(|v| v["extra"] = json!(1)));
    assert_eq!(parse_path(top.map(|_| ())), "extra");
    let term = layout::load(&json_after(|v| v["observations"][1]["extra"] = json!(1)));
    assert_eq!(parse_path(term.map(|_| ())), "observations[1].extra");
    let action = layout::load(&json_after(|v| v["actions"][0]["extra"] = json!(1)));
    assert_eq!(parse_path(action.map(|_| ())), "actions[0].extra");
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_missing_key_is_reported_at_its_parent() {
    let result = layout::load(&json_after(|v| {
        v["actions"][0]
            .as_object_mut()
            .expect("object")
            .remove("high");
    }));
    let path = parse_path(result.map(|_| ()));
    assert_eq!(path, "actions[0]");
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_size_must_be_a_whole_number_from_zero() {
    for bad in [json!(-1), json!(1.5), json!(4_294_967_296_u64)] {
        let result = layout::load(&json_after(|v| v["observations"][0]["size"] = bad));
        assert_eq!(parse_path(result.map(|_| ())), "observations[0].size");
    }
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_layout_version_of_zero_is_rejected() {
    assert_eq!(edited(|l| l.layout_version = 0), at("layout_version"));
    assert_eq!(
        load_after(|v| v["layout_version"] = json!(0)),
        at("layout_version")
    );
    assert_eq!(edited(|l| l.layout_version = 7), none());
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_name_that_is_no_file_name_is_rejected() {
    for bad in ["../x", "A", "", "a b", "a.b", "a/b", "a\\b", "ä", "x\n"] {
        assert_eq!(edited(|l| l.name = bad.to_owned()), at("name"), "{bad:?}");
    }
    for good in ["a", "standing-2", "snake_case", "0"] {
        assert_eq!(edited(|l| l.name = good.to_owned()), none(), "{good:?}");
    }
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_layout_needs_an_observation_and_an_action() {
    assert_eq!(edited(|l| l.observations.clear()), at("observations"));
    assert_eq!(edited(|l| l.actions.clear()), at("actions"));
    assert_eq!(
        edited(|l| {
            l.observations.clear();
            l.actions.clear();
        }),
        names(&["observations", "actions"])
    );
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_size_of_zero_is_rejected() {
    assert_eq!(
        edited(|l| {
            l.observations[1].size = 0;
            l.observations[1].components.clear();
        }),
        at("observations[1].size")
    );
    assert_eq!(
        edited(|l| {
            let action = &mut l.actions[0];
            action.size = 0;
            action.components.clear();
            action.low.clear();
            action.high.clear();
        }),
        at("actions[0].size")
    );
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_size_that_differs_from_the_components_is_rejected() {
    assert_eq!(
        edited(|l| l.observations[0].size = 2),
        at("observations[0].size")
    );
    assert_eq!(
        edited(|l| l.observations[0].size = 4),
        at("observations[0].size")
    );
    assert_eq!(edited(|l| l.actions[0].size = 3), at("actions[0].size"));
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_huge_size_is_rejected_without_allocating() {
    assert_eq!(
        edited(|l| l.observations[0].size = u32::MAX),
        at("observations[0].size")
    );
    assert_eq!(
        load_after(|v| v["actions"][0]["size"] = json!(u32::MAX)),
        at("actions[0].size")
    );
}

// AC: MP-01.3, MP-01.8
#[test]
fn an_empty_description_is_rejected() {
    assert_eq!(
        edited(|l| l.observations[1].description.clear()),
        at("observations[1].description")
    );
    assert_eq!(
        edited(|l| l.actions[0].description.clear()),
        at("actions[0].description")
    );
}

// AC: MP-01.3, MP-01.8
#[test]
fn term_names_are_not_empty_and_unique() {
    assert_eq!(
        edited(|l| l.observations[1].name = "hand_to_target".to_owned()),
        at("observations[1].name")
    );
    assert_eq!(
        edited(|l| l.observations[0].name.clear()),
        at("observations[0].name")
    );
    assert_eq!(
        edited(|l| {
            let mut second = l.actions[0].clone();
            second.components = vec!["a".to_owned(), "b".to_owned()];
            l.actions.push(second);
        }),
        at("actions[1].name")
    );
    assert_eq!(edited(|l| l.actions[0].name.clear()), at("actions[0].name"));
    // An observation and an action may share a name: they are two lists.
    assert_eq!(
        edited(|l| l.actions[0].name = "time_left".to_owned()),
        none()
    );
}

// AC: MP-01.3, MP-01.8
#[test]
fn component_names_are_not_empty_and_unique_within_their_term() {
    assert_eq!(
        edited(|l| l.observations[0].components[1] = "x".to_owned()),
        at("observations[0].components[1]")
    );
    assert_eq!(
        edited(|l| l.observations[0].components[2].clear()),
        at("observations[0].components[2]")
    );
    assert_eq!(
        edited(|l| l.actions[0].components[1] = "swing".to_owned()),
        at("actions[0].components[1]")
    );
    assert_eq!(
        edited(|l| l.actions[0].components[0].clear()),
        at("actions[0].components[0]")
    );
    // The same component name in two terms is fine.
    assert_eq!(
        edited(|l| l.observations[1].components[0] = "x".to_owned()),
        none()
    );
}

// AC: MP-01.3, MP-01.8
#[test]
fn low_and_high_have_one_number_per_component() {
    assert_eq!(
        edited(|l| l.actions[0].low.push(-1.0)),
        at("actions[0].low")
    );
    assert_eq!(
        edited(|l| l.actions[0].low.truncate(1)),
        at("actions[0].low")
    );
    assert_eq!(
        edited(|l| l.actions[0].high.push(1.0)),
        at("actions[0].high")
    );
    assert_eq!(edited(|l| l.actions[0].high.clear()), at("actions[0].high"));
}

// AC: MP-01.3, MP-01.8
#[test]
fn low_must_be_below_high() {
    assert_eq!(
        edited(|l| l.actions[0].low[1] = 0.25),
        at("actions[0].low[1]")
    );
    assert_eq!(
        edited(|l| l.actions[0].low[0] = 0.75),
        at("actions[0].low[0]")
    );
    assert_eq!(
        edited(|l| {
            l.actions[0].low = vec![1.0, 1.0];
            l.actions[0].high = vec![0.0, 0.0];
        }),
        names(&["actions[0].low[0]", "actions[0].low[1]"])
    );
}

// AC: MP-01.3, MP-01.8
#[test]
fn bounds_must_be_finite() {
    assert_eq!(
        edited(|l| l.actions[0].low[0] = f32::NAN),
        at("actions[0].low")
    );
    assert_eq!(
        edited(|l| l.actions[0].high[1] = f32::INFINITY),
        at("actions[0].high")
    );
    assert_eq!(
        edited(|l| l.actions[0].low[1] = f32::NEG_INFINITY),
        at("actions[0].low")
    );
    // A number that overflows f32 is infinite once read.
    let text = change(
        &example(EXAMPLE),
        "\"high\": [0.5, 0.25]",
        "\"high\": [0.5, 1e999]",
    );
    assert_eq!(
        parse_path(layout::load(&text).map(|_| ())),
        "actions[0].high[1]"
    );
}

// AC: MP-01.3, MP-01.8
#[test]
fn every_unit_is_read_and_written_as_in_the_spec() {
    let units = [
        ("m", Unit::Metre),
        ("rad", Unit::Radian),
        ("m/s", Unit::MetrePerSecond),
        ("rad/s", Unit::RadianPerSecond),
        ("N", Unit::Newton),
        ("N·m", Unit::NewtonMetre),
        ("kg", Unit::Kilogram),
        ("s", Unit::Second),
        ("1", Unit::One),
    ];
    for (text, unit) in units {
        let loaded = layout::load(&json_after(|v| v["observations"][0]["unit"] = json!(text)))
            .expect("loads");
        assert_eq!(loaded.observations[0].unit, unit, "{text}");
        let saved = layout::save(&loaded).expect("valid");
        let written: Value = serde_json::from_str(&saved).expect("JSON");
        assert_eq!(written["observations"][0]["unit"], json!(text), "{text}");
    }
}

// AC: MP-01.3, MP-01.8
#[test]
fn an_unknown_unit_is_refused() {
    for bad in ["deg", "", "M", "n·m", "N*m"] {
        let result = layout::load(&json_after(|v| v["actions"][0]["unit"] = json!(bad)));
        assert_eq!(parse_path(result.map(|_| ())), "actions[0].unit", "{bad:?}");
    }
}

// AC: MP-01.3, MP-01.8
#[test]
fn offsets_are_the_sums_of_the_sizes_before() {
    let mut layout = reach();
    let mut third = layout.observations[0].clone();
    third.name = "third".to_owned();
    third.size = 2;
    third.components = vec!["a".to_owned(), "b".to_owned()];
    layout.observations.push(third);
    layout::validate(&layout).expect("valid");
    assert_eq!(layout.observation_offsets(), [0, 3, 4]);
    assert_eq!(layout.observation_size(), 6);
    assert_eq!(layout.action_offsets(), [0]);
    assert_eq!(layout.action_size(), 2);
}

// AC: MP-01.3, MP-01.8
#[test]
fn sizes_that_do_not_fit_are_summed_without_overflow() {
    let mut layout = reach();
    for term in &mut layout.observations {
        term.size = u32::MAX;
    }
    let each = usize::try_from(u32::MAX).expect("64-bit target");
    assert_eq!(layout.observation_offsets(), [0, each]);
    assert_eq!(layout.observation_size(), each * 2);
}

// AC: MP-01.3, MP-01.8
#[test]
fn the_file_name_has_the_name_and_the_version() {
    let mut layout = reach();
    layout.name = "standing".to_owned();
    layout.layout_version = 12;
    assert_eq!(layout.file_name(), "standing.v12.json");
}
