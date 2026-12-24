//! The export of layouts: `check_exported` fails for a layout that changed without a new version,
//! and `export` writes a new version but never overwrites an old one.

use std::fs;
use std::path::Path;

use motion_formats::layout::{self, ExportError, Layout, Unit, check_exported, export};
use tempfile::TempDir;

use crate::support::example;

fn reach() -> Layout {
    layout::load(&example("reach.layout.json")).expect("the example loads")
}

fn folder() -> TempDir {
    tempfile::tempdir().expect("a temporary folder")
}

/// Every kind of change a layout can have without a new version.
fn changes() -> Vec<(&'static str, Layout)> {
    let mut list = Vec::new();
    let mut add = |what, edit: &dyn Fn(&mut Layout)| {
        let mut changed = reach();
        edit(&mut changed);
        layout::validate(&changed).expect("a valid change");
        list.push((what, changed));
    };
    add("observation name", &|l| {
        l.observations[0].name = "other".to_owned();
    });
    add("component name", &|l| {
        l.observations[0].components[0] = "u".to_owned();
    });
    add("action name", &|l| l.actions[0].name = "other".to_owned());
    add("size", &|l| {
        l.observations[1].size = 2;
        l.observations[1].components.push("more".to_owned());
    });
    add("unit", &|l| l.observations[0].unit = Unit::Kilogram);
    add("action unit", &|l| l.actions[0].unit = Unit::One);
    add("order", &|l| l.observations.swap(0, 1));
    add("low", &|l| l.actions[0].low[0] = -0.75);
    add("high", &|l| l.actions[0].high[1] = 0.5);
    add("observation description", &|l| {
        l.observations[0].description = "Another text.".to_owned();
    });
    add("action description", &|l| {
        l.actions[0].description = "Another.".to_owned();
    });
    add("a new term", &|l| {
        let mut term = l.observations[1].clone();
        term.name = "extra".to_owned();
        l.observations.push(term);
    });
    list
}

fn file_in(folder: &Path, layout: &Layout) -> std::path::PathBuf {
    folder.join(layout.file_name())
}

// AC: MP-01.3, MP-01.8
#[test]
fn an_exported_layout_passes_the_check() {
    let dir = folder();
    let layout = reach();
    assert!(matches!(
        check_exported(&layout, dir.path()),
        Err(ExportError::Missing { .. })
    ));
    let written = export(&layout, dir.path()).expect("exports");
    assert_eq!(written, file_in(dir.path(), &layout));
    check_exported(&layout, dir.path()).expect("passes");
    let text = fs::read_to_string(&written).expect("readable");
    assert_eq!(text, layout::save(&layout).expect("valid"));
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_changed_layout_with_the_same_version_differs() {
    for (what, changed) in changes() {
        let dir = folder();
        let layout = reach();
        let path = export(&layout, dir.path()).expect("exports");
        let before = fs::read(&path).expect("readable");
        match check_exported(&changed, dir.path()) {
            Err(ExportError::Differs { path: named }) => assert_eq!(named, path, "{what}"),
            other => panic!("{what}: expected Differs, got {other:?}"),
        }
        match export(&changed, dir.path()) {
            Err(ExportError::Differs { path: named }) => assert_eq!(named, path, "{what}"),
            other => panic!("{what}: expected Differs, got {other:?}"),
        }
        assert_eq!(
            fs::read(&path).expect("readable"),
            before,
            "{what}: file changed"
        );
        assert_eq!(
            fs::read_dir(dir.path()).expect("folder").count(),
            1,
            "{what}"
        );
    }
}

// AC: MP-01.3, MP-01.8
#[test]
fn the_message_of_differs_names_the_way_out() {
    let dir = folder();
    export(&reach(), dir.path()).expect("exports");
    let mut changed = reach();
    changed.actions[0].high[0] = 0.75;
    let error = check_exported(&changed, dir.path()).expect_err("differs");
    let message = error.to_string();
    assert!(message.contains("layout_version"), "{message}");
    assert!(message.contains("export"), "{message}");
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_new_version_is_missing_and_exports_next_to_the_old_one() {
    for (what, mut changed) in changes() {
        let dir = folder();
        let old = reach();
        let old_path = export(&old, dir.path()).expect("exports");
        changed.layout_version = 2;
        assert!(
            matches!(
                check_exported(&changed, dir.path()),
                Err(ExportError::Missing { .. })
            ),
            "{what}"
        );
        let new_path = export(&changed, dir.path()).expect("exports");
        assert_ne!(new_path, old_path, "{what}");
        assert!(old_path.is_file() && new_path.is_file(), "{what}");
        check_exported(&old, dir.path()).expect("the old version still passes");
        check_exported(&changed, dir.path()).expect("the new version passes");
    }
}

// AC: MP-01.3, MP-01.8
#[test]
fn exporting_twice_is_fine_and_writes_nothing_the_second_time() {
    let dir = folder();
    let layout = reach();
    let path = export(&layout, dir.path()).expect("exports");
    // The same layout in another layout of the text: if export wrote again, it would show.
    let compact = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(&fs::read_to_string(&path).expect("readable"))
            .expect("JSON"),
    )
    .expect("text");
    fs::write(&path, &compact).expect("writes");
    assert_eq!(export(&layout, dir.path()).expect("fine"), path);
    assert_eq!(fs::read_to_string(&path).expect("readable"), compact);
}

// AC: MP-01.3, MP-01.8
#[test]
fn export_creates_the_folder() {
    let dir = folder();
    let nested = dir.path().join("layouts").join("deeper");
    let layout = reach();
    let path = export(&layout, &nested).expect("exports");
    assert!(path.is_file());
    check_exported(&layout, &nested).expect("passes");
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_broken_file_in_the_folder_is_a_format_error() {
    let layout = reach();
    for text in [
        "not json",
        "",
        "{}",
        "{\"format\":\"layout\",\"version\":1}",
    ] {
        let dir = folder();
        let path = file_in(dir.path(), &layout);
        fs::write(&path, text).expect("writes");
        for result in [
            check_exported(&layout, dir.path()).map(|()| path.clone()),
            export(&layout, dir.path()),
        ] {
            match result {
                Err(ExportError::Format { path: named, .. }) => assert_eq!(named, path),
                other => panic!("{text:?}: expected Format, got {other:?}"),
            }
        }
        assert_eq!(fs::read_to_string(&path).expect("readable"), text);
    }
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_file_that_is_invalid_by_the_rules_is_a_format_error() {
    let dir = folder();
    let layout = reach();
    // Written by hand, since save refuses it.
    let text = layout::save(&layout)
        .expect("valid")
        .replace("\"layout_version\": 1", "\"layout_version\": 0");
    fs::write(dir.path().join("reach.v1.json"), text).expect("writes");
    assert!(matches!(
        check_exported(&layout, dir.path()),
        Err(ExportError::Format { .. })
    ));
}

// AC: MP-01.3, MP-01.8
#[test]
fn an_invalid_layout_is_refused_and_nothing_is_written() {
    let dir = folder();
    for name in ["../x", "A", ""] {
        let mut layout = reach();
        layout.name = name.to_owned();
        let target = dir.path().join("out");
        assert!(
            matches!(export(&layout, &target), Err(ExportError::Format { .. })),
            "{name:?}"
        );
        assert!(
            matches!(
                check_exported(&layout, &target),
                Err(ExportError::Format { .. })
            ),
            "{name:?}"
        );
        assert!(!target.exists(), "{name:?}: the folder was created");
        assert_eq!(
            fs::read_dir(dir.path()).expect("folder").count(),
            0,
            "{name:?}"
        );
    }
}

// AC: MP-01.3, MP-01.8
#[test]
fn a_folder_that_cannot_be_used_is_an_io_error() {
    let dir = folder();
    let layout = reach();
    // The folder is a file.
    let file = dir.path().join("plain");
    fs::write(&file, "x").expect("writes");
    assert!(matches!(
        export(&layout, &file),
        Err(ExportError::Io { .. })
    ));
    // The file's name is a folder.
    let other = folder();
    fs::create_dir(file_in(other.path(), &layout)).expect("creates");
    assert!(matches!(
        check_exported(&layout, other.path()),
        Err(ExportError::Io { .. })
    ));
    assert!(matches!(
        export(&layout, other.path()),
        Err(ExportError::Io { .. })
    ));
}
