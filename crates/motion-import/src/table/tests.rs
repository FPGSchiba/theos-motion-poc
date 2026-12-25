//! Tests of the licence table. Every table here is synthetic.

use xtask::checks::data_licences::{DataFile, check};

use super::*;

/// `with`, for rows that are fine.
trait Add {
    fn w(&self, row: &Row) -> LicenceTable;
}

impl Add for LicenceTable {
    fn w(&self, row: &Row) -> LicenceTable {
        self.with(row).expect("a fine row")
    }
}

const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// The committed file when it holds no clip yet.
const EMPTY: &str = "# Motion data licences\n\nOne entry per file in `data/` (umbrella G8). \
Written by `motion fetch-clips`; checked by\n`cargo xtask data-licences`.\n\n\
| File | Source | URL | Licence | Fetched | SHA-256 |\n|---|---|---|---|---|---|\n";

fn row(file: &str, source: &str, hash: &str) -> Row {
    Row {
        file: file.to_owned(),
        source: source.to_owned(),
        url: "https://example.org/a.zip".to_owned(),
        licence: "CC-BY-3.0".to_owned(),
        fetched: "2026-12-24".to_owned(),
        sha256: hash.to_owned(),
    }
}

fn line_of(row: &Row) -> String {
    format!(
        "| `{}` | {} | {} | {} | {} | {} |\n",
        row.file, row.source, row.url, row.licence, row.fetched, row.sha256
    )
}

fn table(text: &str) -> LicenceTable {
    LicenceTable::parse(text).expect("has a table")
}

fn passes(text: &str, files: &[(&str, &str)]) {
    let files: Vec<DataFile> = files
        .iter()
        .map(|(path, sha256)| DataFile {
            path: (*path).to_owned(),
            sha256: (*sha256).to_owned(),
        })
        .collect();
    let verdict = check(&[], text, &files);
    assert!(verdict.passed(), "{:?}\n{text}", verdict.findings);
}

// AC: MP-03.4
#[test]
fn a_row_is_added_to_the_empty_committed_table_and_the_check_accepts_it() {
    let new = row("accad-male2/Male2_B3_Walk.bvh", "ACCAD, Male2 walk", HASH);
    let result = table(EMPTY).w(&new);
    assert_eq!(result.text(), format!("{EMPTY}{}", line_of(&new)));
    assert_eq!(result.row("accad-male2/Male2_B3_Walk.bvh"), Some(new));
    passes(result.text(), &[("accad-male2/Male2_B3_Walk.bvh", HASH)]);
    passes(result.text(), &[]);
}

// AC: MP-03.4
#[test]
fn a_new_row_follows_the_last_one_and_a_changed_row_replaces_its_own_bytes() {
    let (a, b) = (row("s/a.bvh", "A", HASH), row("s/b.bvh", "B", HASH));
    let two = table(EMPTY).w(&a).w(&b);
    assert_eq!(two.text(), format!("{EMPTY}{}{}", line_of(&a), line_of(&b)));
    let changed = row("s/a.bvh", "A, retargeted", &"f".repeat(64));
    let result = two.w(&changed);
    assert_eq!(
        result.text(),
        format!("{EMPTY}{}{}", line_of(&changed), line_of(&b))
    );
    assert_eq!(result.row("s/b.bvh"), Some(b));
    assert_eq!(result.row("s/none.bvh"), None);
}

// AC: MP-03.4
#[test]
fn the_same_row_gives_the_same_text() {
    let a = row("s/a.bvh", "A", HASH);
    let once = table(EMPTY).w(&a);
    assert_eq!(once.w(&a), once);
    let odd = format!(
        "{EMPTY}|  `s/a.bvh`  |A|https://example.org/a.zip| CC-BY-3.0 |2026-12-24|{HASH}|\n"
    );
    let odd = table(&odd);
    assert_eq!(odd.w(&a).text(), odd.text());
}

// AC: MP-03.4
#[test]
fn a_bar_in_a_text_is_escaped_and_read_back() {
    let a = row("s/a.bvh", "A | B, the walk", HASH);
    let result = table(EMPTY).w(&a);
    assert!(
        result.text().contains("A \\| B, the walk"),
        "{}",
        result.text()
    );
    assert_eq!(result.row("s/a.bvh"), Some(a));
    passes(result.text(), &[("s/a.bvh", HASH)]);
}

// AC: MP-03.4
#[test]
fn a_table_without_a_final_newline_gets_a_row_and_stays_without_one() {
    let bare = EMPTY.trim_end();
    let a = row("s/a.bvh", "A", HASH);
    let result = table(bare).w(&a);
    assert_eq!(result.text(), format!("{bare}\n{}", line_of(&a).trim_end()));
    let b = row("s/b.bvh", "B", HASH);
    let more = result.w(&b);
    assert_eq!(
        more.text(),
        format!("{bare}\n{}{}", line_of(&a), line_of(&b).trim_end())
    );
    passes(more.text(), &[]);
}

// AC: MP-03.4
#[test]
fn a_hand_edited_row_stays_as_it_is_whatever_the_column_order() {
    let text = "# Licences\n\n| SHA-256   |  File |Source|URL|Licence | Fetched |\n|--|--|--|--|--|--|\n\
| 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef |   `x/hand.bvh`|Me|https://me.org|CC0-1.0|2026-01-01|\n";
    let a = row("s/a.bvh", "A", HASH);
    let result = table(text).w(&a);
    assert!(result.text().starts_with(text), "{}", result.text());
    let added = &result.text()[text.len()..];
    assert_eq!(
        added,
        format!(
            "| {HASH} | `s/a.bvh` | A | https://example.org/a.zip | CC-BY-3.0 | 2026-12-24 |\n"
        )
    );
    assert_eq!(
        result.row("x/hand.bvh").map(|r| r.sha256),
        Some(HASH.to_owned())
    );
    assert_eq!(result.row("s/a.bvh"), Some(a));
    passes(result.text(), &[]);
}

// AC: MP-03.4
#[test]
fn text_before_and_after_the_table_stays() {
    let a = row("s/a.bvh", "A", HASH);
    let text = format!("{EMPTY}{}\nNotes after the table.\n\n- one\n", line_of(&a));
    let b = row("s/b.bvh", "B", HASH);
    let result = table(&text).w(&b);
    let expected = format!(
        "{EMPTY}{}{}\nNotes after the table.\n\n- one\n",
        line_of(&a),
        line_of(&b)
    );
    assert_eq!(result.text(), expected);
    let changed = result.w(&row("s/a.bvh", "A2", HASH));
    assert!(
        changed
            .text()
            .ends_with("\nNotes after the table.\n\n- one\n")
    );
    assert!(
        changed
            .text()
            .starts_with("# Motion data licences\n\nOne entry")
    );
}

// AC: MP-03.4
#[test]
fn crlf_files_get_crlf() {
    let crlf = EMPTY.replace('\n', "\r\n");
    let a = row("s/a.bvh", "A", HASH);
    let result = table(&crlf).w(&a);
    assert_eq!(
        result.text(),
        format!("{crlf}{}", line_of(&a).replace('\n', "\r\n"))
    );
    assert_eq!(result.row("s/a.bvh"), Some(a));
}

// AC: MP-03.4
#[test]
fn a_text_without_the_table_is_an_error() {
    for text in [
        "",
        "# Licences\n\nNo table here.\n",
        "| File | SHA-256 |\n|---|---|\n| a | b |\n",
    ] {
        assert_eq!(
            LicenceTable::parse(text),
            Err(TableError::NoTable),
            "{text:?}"
        );
    }
}

// AC: MP-03.4
#[test]
fn the_table_is_found_by_its_header_even_after_another_table() {
    let other = "| A | B |\n|---|---|\n| 1 | 2 |\n\n";
    let a = row("s/a.bvh", "A", HASH);
    let result = table(&format!("{other}{EMPTY}")).w(&a);
    assert_eq!(result.text(), format!("{other}{EMPTY}{}", line_of(&a)));
}

fn nasty() -> Vec<&'static str> {
    vec![
        "a\\|b",
        "a | b",
        "*fast*",
        "`walk`",
        "<b>x</b>",
        "&amp;",
        "[x](y)",
        "trailing\\",
        "~~x~~",
        "# h",
        "1. x",
        "- x",
        "a_b_c",
        "https://x.org/a_b_c?x=1&y=2*",
        "<https://x.org>",
        "![i](j)",
        "\\*",
        "&copy; 2026",
        "plain text, fine",
    ]
}

// AC: MP-03.4
#[test]
fn every_nasty_value_reads_back_in_every_text_cell_and_a_second_write_changes_nothing() {
    for value in nasty() {
        for column in 0..4 {
            let mut a = row("s/a.bvh", "A", HASH);
            match column {
                0 => a.source = value.to_owned(),
                1 => a.url = value.to_owned(),
                2 => a.licence = value.to_owned(),
                _ => a.fetched = value.to_owned(),
            }
            let once = table(EMPTY).w(&a);
            assert_eq!(
                once.row("s/a.bvh"),
                Some(a.clone()),
                "{value}\n{}",
                once.text()
            );
            assert_eq!(once.w(&a), once, "{value}");
            passes(once.text(), &[]);
        }
    }
}

// AC: MP-03.4
#[test]
fn plain_values_stay_readable() {
    let a = row("s/a.bvh", "A | B, the walk", HASH);
    let text = table(EMPTY).w(&a);
    assert!(
        text.text().contains("| A \\| B, the walk |"),
        "{}",
        text.text()
    );
}

// AC: MP-03.4
#[test]
fn a_file_that_is_not_a_clean_path_or_a_line_break_in_a_cell_is_refused() {
    for file in [
        "", "/a.bvh", "a//b.bvh", "../a.bvh", "a/./b", "a b.bvh", "a\\b", "`x`", "a|b", "a/",
    ] {
        let result = table(EMPTY).with(&row(file, "A", HASH));
        assert!(
            matches!(result, Err(TableError::BadFile { .. })),
            "{file:?}: {result:?}"
        );
    }
    for source in ["a\nb", "a\rb"] {
        let result = table(EMPTY).with(&row("s/a.bvh", source, HASH));
        assert!(
            matches!(result, Err(TableError::LineBreak { .. })),
            "{source:?}"
        );
    }
}

// AC: MP-03.4
#[test]
fn two_tables_with_the_columns_are_refused() {
    let text = format!("{EMPTY}\n{EMPTY}");
    assert_eq!(LicenceTable::parse(&text), Err(TableError::TwoTables));
}

// AC: MP-03.4
#[test]
fn a_table_inside_a_quote_or_a_list_is_no_table() {
    let quoted = format!("> {}", EMPTY.replace('\n', "\n> "));
    let listed = format!("- item\n\n  {}", EMPTY.lines().last().map_or("", |_| "| File | Source | URL | Licence | Fetched | SHA-256 |\n  |---|---|---|---|---|---|\n"));
    for text in [quoted, listed] {
        assert_eq!(
            LicenceTable::parse(&text),
            Err(TableError::NoTable),
            "{text}"
        );
    }
}
