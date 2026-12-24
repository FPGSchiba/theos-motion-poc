use super::*;
use crate::sample::{Kind, Sample};

fn sample() -> Sample {
    Sample::new(1.5, Some([1.0, 2.0, 3.0]), Kind::Round { radius: 0.25 })
}

fn parse_error(result: Result<Sample, FormatError>) -> (String, Option<usize>, String) {
    match result {
        Err(FormatError::Parse {
            path,
            line,
            message,
        }) => (path, line, message),
        other => panic!("expected a parse error, got {other:?}"),
    }
}

const RON_OK: &str = "(format: \"sample\", version: 1, x: 1.5, kind: Plain)";
const JSON_OK: &str = r#"{"format":"sample","version":1,"x":1.5,"kind":"Plain"}"#;

#[test]
fn ron_round_trips_and_writes_vectors_without_some() {
    let text = save_ron(&sample()).unwrap();
    assert_eq!(load_ron::<Sample>(&text).unwrap(), sample());
    assert!(text.contains("(1.0, 2.0, 3.0)"), "{text}");
    assert!(!text.contains("Some"), "{text}");
    let unset = Sample::new(0.0, None, Kind::Plain);
    let text = save_ron(&unset).unwrap();
    assert!(!text.contains(" v:"), "{text}");
    assert_eq!(load_ron::<Sample>(&text).unwrap(), unset);
}

#[test]
fn json_round_trips_in_both_styles() {
    for style in [JsonStyle::Pretty, JsonStyle::Compact] {
        let text = save_json(&sample(), style).unwrap();
        assert_eq!(load_json::<Sample>(&text).unwrap(), sample());
    }
    let unset = Sample::new(0.0, None, Kind::Plain);
    let text = save_json(&unset, JsonStyle::Compact).unwrap();
    assert!(!text.contains("\"v\""), "{text}");
    assert!(
        !save_json(&unset, JsonStyle::Compact)
            .unwrap()
            .contains('\n')
    );
}

#[test]
fn format_and_version_may_come_last_and_ron_accepts_the_type_name() {
    let ron = "(x: 1.5, kind: Plain, version: 1, format: \"sample\")";
    assert_eq!(load_ron::<Sample>(ron).unwrap().x, 1.5);
    let json = r#"{"x":1.5,"kind":"Plain","version":1,"format":"sample"}"#;
    assert_eq!(load_json::<Sample>(json).unwrap().x, 1.5);
    let named = "Sample(format: \"sample\", version: 1, x: 1.5, kind: Plain)";
    assert_eq!(load_ron::<Sample>(named).unwrap().x, 1.5);
}

#[test]
fn version_two_is_unsupported_even_with_unknown_keys() {
    let ron = "(format: \"sample\", version: 2, brand_new: 7)";
    assert!(matches!(
        load_ron::<Sample>(ron),
        Err(FormatError::UnsupportedVersion {
            format: "sample",
            version: 2
        })
    ));
    let json = r#"{"format":"sample","version":2,"brand_new":[1]}"#;
    assert!(matches!(
        load_json::<Sample>(json),
        Err(FormatError::UnsupportedVersion { version: 2, .. })
    ));
}

#[test]
fn another_formats_name_is_refused() {
    let ron = "(format: \"body\", version: 1, x: 1.5)";
    assert!(matches!(
        load_ron::<Sample>(ron),
        Err(FormatError::WrongFormat { expected: "sample" })
    ));
    let json = r#"{"format":"clip","version":1}"#;
    assert!(matches!(
        load_json::<Sample>(json),
        Err(FormatError::WrongFormat { .. })
    ));
}

#[test]
fn missing_envelope_keys_empty_text_and_bad_versions_are_parse_errors() {
    for text in [
        "(version: 1, x: 1.5, kind: Plain)",
        "(format: \"sample\", x: 1.5, kind: Plain)",
        "",
        "(format: \"sample\", version: -1, x: 1.5, kind: Plain)",
    ] {
        assert!(
            matches!(load_ron::<Sample>(text), Err(FormatError::Parse { .. })),
            "{text}"
        );
    }
    for text in [
        r#"{"version":1,"x":1.5,"kind":"Plain"}"#,
        r#"{"format":"sample","x":1.5}"#,
        "",
        r#"{"format":"sample","version":-1}"#,
    ] {
        assert!(
            matches!(load_json::<Sample>(text), Err(FormatError::Parse { .. })),
            "{text}"
        );
    }
}

#[test]
fn unknown_keys_name_their_path_and_line() {
    let ron = "(\n  format: \"sample\",\n  version: 1,\n  x: 1.5,\n  kind: Plain,\n  extra: 1,\n)";
    let (path, line, _) = parse_error(load_ron(ron));
    assert_eq!(path, "extra");
    assert_eq!(line, Some(6));
    let ron = "(format: \"sample\",\nversion: 1, x: 1.5,\nkind: Round(radius: 1.0, colour: 2))";
    let (path, line, _) = parse_error(load_ron(ron));
    assert_eq!(path, "kind.Round.colour");
    assert_eq!(line, Some(3));
    let json = "{\"format\":\"sample\",\n\"version\":1,\"x\":1.5,\n\"kind\":{\"Round\":{\"radius\":1,\"colour\":2}}}";
    let (path, line, _) = parse_error(load_json(json));
    assert_eq!(path, "kind.Round.colour");
    assert_eq!(line, Some(3));
}

#[test]
fn a_missing_key_names_the_parent_and_the_key() {
    let (path, _, message) = parse_error(load_ron("(format: \"sample\", version: 1, kind: Plain)"));
    assert_eq!(path, "");
    assert!(message.contains('x'), "{message}");
    let ron = "(format: \"sample\", version: 1, x: 1.0, kind: Round())";
    let (path, _, message) = parse_error(load_ron(ron));
    assert_eq!(path, "kind.Round");
    assert!(message.contains("radius"), "{message}");
    let json = r#"{"format":"sample","version":1,"x":1,"kind":{"Round":{}}}"#;
    let (path, _, message) = parse_error(load_json(json));
    assert_eq!(path, "kind.Round");
    assert!(message.contains("radius"), "{message}");
}

#[test]
fn duplicate_keys_and_trailing_text_are_refused() {
    let ron = "(format: \"sample\", version: 1, x: 1.5, x: 2.0, kind: Plain)";
    assert!(matches!(
        load_ron::<Sample>(ron),
        Err(FormatError::Parse { .. })
    ));
    let ron = format!("{RON_OK} extra");
    assert!(matches!(
        load_ron::<Sample>(&ron),
        Err(FormatError::Parse { .. })
    ));
    let json = r#"{"format":"sample","version":1,"x":1.5,"x":2,"kind":"Plain"}"#;
    assert!(matches!(
        load_json::<Sample>(json),
        Err(FormatError::Parse { .. })
    ));
    let json = format!("{JSON_OK} {{}}");
    assert!(matches!(
        load_json::<Sample>(&json),
        Err(FormatError::Parse { .. })
    ));
    let twice = r#"{"format":"sample","format":"sample","version":1}"#;
    assert!(matches!(
        load_json::<Sample>(twice),
        Err(FormatError::Parse { .. })
    ));
}

#[test]
fn a_bom_and_crlf_load_like_any_other_file() {
    let ron = format!("\u{feff}{}", RON_OK.replace(", ", ",\r\n  "));
    assert_eq!(load_ron::<Sample>(&ron).unwrap().x, 1.5);
    let json = format!("\u{feff}{}", JSON_OK.replace(',', ",\r\n"));
    assert_eq!(load_json::<Sample>(&json).unwrap().x, 1.5);
}

#[test]
fn an_integer_loads_where_a_float_is_expected() {
    assert_eq!(
        load_ron::<Sample>("(format: \"sample\", version: 1, x: 2, kind: Plain)")
            .unwrap()
            .x,
        2.0
    );
    assert_eq!(
        load_json::<Sample>(r#"{"format":"sample","version":1,"x":2,"kind":"Plain"}"#)
            .unwrap()
            .x,
        2.0
    );
}

#[test]
fn json_refuses_a_float_that_overflows() {
    let json = r#"{"format":"sample","version":1,"x":1e39,"kind":"Plain"}"#;
    let (path, _, _) = parse_error(load_json(json));
    assert_eq!(path, "x");
}
