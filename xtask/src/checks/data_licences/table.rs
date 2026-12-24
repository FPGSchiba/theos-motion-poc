//! The table of `data/LICENSES.md`: its entries, and what is wrong with the table itself.
//!
//! The Markdown is read by [`crate::markdown::tables`]. Columns are found by their header, so their
//! order does not matter. Findings name the row by its line and never repeat a cell, because the
//! CI runner reads commands from output.

use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use super::LICENCES_FILE;
use crate::markdown::{self, Table};
use crate::verdict::Finding;

/// The columns every table has (umbrella G8): where the clip is from, under which licence, when.
const COLUMNS: [&str; 6] = ["File", "Source", "URL", "Licence", "Fetched", "SHA-256"];

/// The column that names the file, and the one that holds its hash.
const FILE: &str = "File";
const HASH: &str = "SHA-256";

/// One row of the table that names a usable path.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    /// The line of the row in `data/LICENSES.md`.
    pub line: u32,
    /// The hash as lower-case hex, or `None` when the row's hash is malformed (already a finding).
    pub sha256: Option<String>,
}

/// What the table says: its entries by path (see [`key`]) and its faults.
#[derive(Debug, Default)]
pub struct Parsed {
    /// The entries, by the key of their path.
    pub entries: HashMap<String, Entry>,
    /// Everything wrong with the table, in the order of the file.
    pub findings: Vec<Finding>,
}

/// The form in which paths are compared: NFC, so a name that macOS gives in decomposed form
/// matches one typed in composed form. Case is kept, so the comparison is exact.
#[must_use]
pub fn key(path: &str) -> String {
    path.nfc().collect()
}

/// Reads `text`, the content of `data/LICENSES.md`, or `None` when the file is missing.
#[must_use]
pub fn parse(text: Option<&str>) -> Parsed {
    let mut parsed = Parsed::default();
    let Some(text) = text else {
        parsed.findings.push(fault(
            None,
            "the licence table is missing: every file in `data/` needs an entry in it",
        ));
        return parsed;
    };
    let tables = markdown::tables(text);
    if tables.is_empty() {
        parsed
            .findings
            .push(fault(None, "the file has no table of licences"));
    }
    for table in &tables {
        read_table(table, &mut parsed);
    }
    parsed
}

fn fault(line: Option<u32>, message: impl Into<String>) -> Finding {
    Finding {
        file: Some(LICENCES_FILE.to_owned()),
        line,
        message: message.into(),
    }
}

fn read_table(table: &Table, parsed: &mut Parsed) {
    let column = |name: &str| {
        table
            .header
            .iter()
            .position(|cell| cell.trim().eq_ignore_ascii_case(name))
    };
    let positions: Vec<Option<usize>> = COLUMNS.iter().map(|name| column(name)).collect();
    if positions.iter().any(Option::is_none) {
        parsed.findings.push(fault(
            Some(table.line),
            format!("the table lacks a column of: {}", COLUMNS.join(", ")),
        ));
        return;
    }
    let (Some(file), Some(hash)) = (column(FILE), column(HASH)) else {
        return;
    };
    // The header and the delimiter row take the first two lines of the table.
    for (index, row) in table.rows.iter().enumerate() {
        let line = table
            .line
            .saturating_add(2 + u32::try_from(index).unwrap_or(u32::MAX));
        read_row(row, (file, hash), &positions, line, parsed);
    }
}

fn read_row(
    row: &[String],
    (file, hash): (usize, usize),
    positions: &[Option<usize>],
    line: u32,
    parsed: &mut Parsed,
) {
    let cell = |index: usize| row.get(index).map_or("", |text| text.trim());
    for (name, position) in COLUMNS.iter().zip(positions) {
        if position.is_some_and(|index| cell(index).is_empty()) {
            parsed.findings.push(fault(
                Some(line),
                format!("the cell of the column {name} is empty"),
            ));
        }
    }
    let path = cell(file);
    let sha256 = valid_hash(cell(hash));
    if !cell(hash).is_empty() && sha256.is_none() {
        parsed.findings.push(fault(
            Some(line),
            "the SHA-256 is not 64 hexadecimal digits",
        ));
    }
    if path.is_empty() {
        return;
    }
    if let Some(problem) = path_problem(path) {
        parsed.findings.push(fault(Some(line), problem));
        return;
    }
    match parsed.entries.get(&key(path)) {
        Some(first) => parsed.findings.push(fault(
            Some(line),
            format!("the file is already listed at line {}", first.line),
        )),
        None => {
            parsed.entries.insert(key(path), Entry { line, sha256 });
        }
    }
}

/// The hash as lower-case hex, if `text` is 64 hex digits.
fn valid_hash(text: &str) -> Option<String> {
    (text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| text.to_ascii_lowercase())
}

/// Why `path` cannot be a path relative to `data/` written with `/`, if it cannot.
fn path_problem(path: &str) -> Option<&'static str> {
    let bytes = path.as_bytes();
    if path.contains('\\') {
        Some("the path uses `\\`; write paths relative to `data/` with `/`")
    } else if path.starts_with('/')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
    {
        Some("the path is absolute; write it relative to `data/`")
    } else if path.split('/').any(|part| part == "..") {
        Some("the path leaves `data/` with `..`")
    } else if path.split('/').any(|part| part.is_empty() || part == ".") {
        Some("the path has an empty or `.` part; write it as `folder/file`")
    } else {
        None
    }
}
