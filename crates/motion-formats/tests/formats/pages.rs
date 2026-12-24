//! The pages of `docs/contracts/` say what the formats hold: the keys of their tables are the
//! keys of the example, and each page links its example.

use std::collections::BTreeSet;
use std::path::Path;

use motion_formats::episode::EpisodeReader;
use motion_formats::{FormatError, body, clip, layout, results, scene, strike};
use serde::Serialize;
use serde_json::Value;

use crate::support;

/// One row per page: the page, its example, and the example as a JSON value.
struct Row {
    page: &'static str,
    example: &'static str,
    value: fn(&[u8]) -> Value,
    /// Keys whose contents are free text of the file and not part of the format's key set.
    opaque: &'static [&'static str],
}

fn utf8(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).expect("a text example is UTF-8")
}

/// The loaded example as a JSON value.
fn value_of<T: Serialize>(loaded: Result<T, FormatError>) -> Value {
    let loaded = loaded.expect("the example loads");
    serde_json::to_value(loaded).expect("the example is a JSON value")
}

/// An episode as a list of its records: the header, every step and the end, without their tags.
fn episode_value(bytes: &[u8]) -> Value {
    let mut reader = EpisodeReader::new(bytes).expect("the example loads");
    let mut records = vec![serde_json::to_value(reader.header()).expect("a JSON value")];
    for step in reader.by_ref() {
        records.push(serde_json::to_value(step.expect("a step")).expect("a JSON value"));
    }
    records.push(serde_json::to_value(reader.end().expect("an end")).expect("a JSON value"));
    Value::Array(records)
}

const PAGES: &[Row] = &[
    Row {
        page: "body.md",
        example: "doll.body.ron",
        value: |bytes| value_of(body::load(utf8(bytes))),
        opaque: &[],
    },
    Row {
        page: "clip.md",
        example: "step.clip.json",
        value: |bytes| value_of(clip::load(utf8(bytes))),
        opaque: &[],
    },
    Row {
        page: "scene.md",
        example: "bumps.scene.ron",
        value: |bytes| value_of(scene::load(utf8(bytes))),
        opaque: &[],
    },
    Row {
        page: "layout.md",
        example: "reach.layout.json",
        value: |bytes| value_of(layout::load(utf8(bytes))),
        opaque: &[],
    },
    Row {
        page: "strikes.md",
        example: "punch.strikes.json",
        value: |bytes| value_of(strike::load(utf8(bytes))),
        opaque: &[],
    },
    Row {
        page: "episode.md",
        example: "fall.episode.msgpack",
        value: episode_value,
        opaque: &["body", "scene", "physics", "conditions"],
    },
    Row {
        page: "results.md",
        example: "sweep.results.json",
        value: |bytes| value_of(results::load(utf8(bytes))),
        opaque: &["conditions"],
    },
];

/// Every key of every object in `value`, at any depth, without what is below an `opaque` key.
fn keys_of(value: &Value, opaque: &[&str], into: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                into.insert(key.clone());
                if !opaque.contains(&key.as_str()) {
                    keys_of(inner, opaque, into);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| keys_of(item, opaque, into)),
        _ => {}
    }
}

/// The first cells of the rows of every table whose header starts with `header`, as bare words:
/// without back quotes and without a `?` that marks an optional key.
fn first_cells(page: &str, header: &str) -> BTreeSet<String> {
    let mut cells = BTreeSet::new();
    let mut in_table = false;
    for line in page.lines() {
        let line = line.trim();
        if !line.starts_with('|') {
            in_table = false;
        } else if line.starts_with(header) {
            in_table = true;
        } else if in_table && !line.starts_with("|--") && !line.starts_with("| ---") {
            let cell = line.trim_start_matches('|').split('|').next().unwrap_or("");
            let cell = cell.trim();
            assert!(
                cell.starts_with('`') && cell.ends_with('`'),
                "the first cell must be a word in back quotes: {line}"
            );
            cells.insert(cell.trim_matches('`').trim_end_matches('?').to_owned());
        }
    }
    cells
}

// AC: MP-01.8
#[test]
fn the_keys_of_every_page_are_the_keys_of_its_example() {
    for row in PAGES {
        let page = support::page(row.page);
        let variants = first_cells(&page, "| Variant |");
        let documented = first_cells(&page, "| Key |");
        let mut used = BTreeSet::new();
        keys_of(
            &(row.value)(&support::example_bytes(row.example)),
            row.opaque,
            &mut used,
        );
        let used: BTreeSet<String> = used.difference(&variants).cloned().collect();
        let only_page: Vec<_> = documented.difference(&used).collect();
        let only_example: Vec<_> = used.difference(&documented).collect();
        assert!(
            only_page.is_empty() && only_example.is_empty(),
            "{}: only on the page {only_page:?}, only in the example {only_example:?}",
            row.page
        );
    }
}

// AC: MP-01.8
#[test]
fn every_page_links_its_example() {
    for row in PAGES {
        let link = format!("examples/{}", row.example);
        assert!(
            support::page(row.page).contains(&link),
            "{} lacks {link}",
            row.page
        );
    }
}

// AC: MP-01.8
#[test]
fn the_readme_links_every_page_and_every_example() {
    let readme = support::page("README.md");
    for row in PAGES {
        for target in [row.page.to_owned(), format!("examples/{}", row.example)] {
            let link = format!("]({target})");
            assert!(readme.contains(&link), "README.md lacks {link}");
        }
    }
}

// AC: MP-01.8
#[test]
fn every_page_in_the_folder_has_a_row() {
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(support::contracts_dir()).expect("the contracts folder exists") {
        let name = entry
            .expect("a readable entry")
            .file_name()
            .to_string_lossy()
            .into_owned();
        let is_page =
            Path::new(&name).extension().is_some_and(|e| e == "md") && name != "README.md";
        if is_page && !PAGES.iter().any(|row| row.page == name) {
            missing.push(name);
        }
    }
    assert!(missing.is_empty(), "pages without a row: {missing:?}");
}
