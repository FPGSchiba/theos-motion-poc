//! Reading and changing the table of `data/LICENSES.md` (§5.5 of the phase spec).
//!
//! The table is found with `pulldown-cmark` by its header. A changed row replaces its own bytes, a
//! new row follows the last one, and every other byte of the file stays as it is, so a hand edit
//! of the file survives a run of `motion fetch-clips`.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// The columns of the table (umbrella G8), by the names of its header.
const COLUMNS: [&str; 6] = ["File", "Source", "URL", "Licence", "Fetched", "SHA-256"];

/// One row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The file below `data/`, written with `/`.
    pub file: String,
    /// Author and title, and for our own clip files the word "retargeted".
    pub source: String,
    /// Where the download is.
    pub url: String,
    /// The licence id.
    pub licence: String,
    /// The date of the download.
    pub fetched: String,
    /// The SHA-256 of the file, as hex.
    pub sha256: String,
}

/// Why the table could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TableError {
    /// No table has all of the columns File, Source, URL, Licence, Fetched and SHA-256.
    #[error("the text has no table with the columns File, Source, URL, Licence, Fetched, SHA-256")]
    NoTable,
    /// Two tables have all of the columns, so it is not clear which one is meant.
    #[error(
        "the text has two tables with the columns of the licence table; only one may have them"
    )]
    TwoTables,
    /// A file is not a path of `[A-Za-z0-9._-]` parts joined by `/`.
    #[error("`{file}` is not a path of letters, digits, `.`, `_` and `-` joined by `/`")]
    BadFile {
        /// The file as given.
        file: String,
    },
    /// A cell has a line break.
    #[error("the column {column} has a line break")]
    LineBreak {
        /// The column.
        column: &'static str,
    },
}

/// The text of `data/LICENSES.md`, with a table in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenceTable {
    text: String,
}

impl LicenceTable {
    /// Checks that `text` has the table.
    ///
    /// # Errors
    /// [`TableError::NoTable`] when it has none.
    pub fn parse(text: &str) -> Result<Self, TableError> {
        locate(text)?;
        Ok(Self {
            text: text.to_owned(),
        })
    }

    /// The row of `file`, if the table has one.
    #[must_use]
    pub fn row(&self, file: &str) -> Option<Row> {
        locate(&self.text)
            .ok()?
            .rows
            .into_iter()
            .map(|(_, row)| row)
            .find(|row| row.file == file)
    }

    /// The table with `row` added after the last row, or in the place of the row of the same file.
    /// Every other byte stays.
    ///
    /// # Errors
    /// A [`TableError`] when the text has no table any more, the file is not a clean path or a cell
    /// has a line break.
    pub fn with(&self, row: &Row) -> Result<Self, TableError> {
        check_row(row)?;
        let found = locate(&self.text)?;
        let line = found.format(row);
        let text = match found.rows.iter().find(|(_, old)| old.file == row.file) {
            Some((_, old)) if old == row => return Ok(self.clone()),
            Some((range, _)) => splice(&self.text, range.clone(), &line),
            None => {
                let at = found.insert_at;
                splice(&self.text, at..at, &format!("{}{line}", found.eol))
            }
        };
        Ok(Self { text })
    }

    /// The whole text of the file.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

fn splice(text: &str, range: Range<usize>, new: &str) -> String {
    format!("{}{new}{}", &text[..range.start], &text[range.end..])
}

/// The table in a text: where its rows are and how to write one.
struct Located {
    /// The names of the header cells, in order.
    header: Vec<String>,
    /// The byte range of every row (without its line end) and what it says.
    rows: Vec<(Range<usize>, Row)>,
    /// Where a new row goes: after the last line of the table, before its line end.
    insert_at: usize,
    /// The line end the table uses.
    eol: &'static str,
}

impl Located {
    /// `row` as a line of this table, in its column order.
    fn format(&self, row: &Row) -> String {
        let cells: Vec<String> = self
            .header
            .iter()
            .map(|name| {
                let name = name.trim();
                let field = |column: &str| name.eq_ignore_ascii_case(column);
                let value = if field(COLUMNS[0]) {
                    return format!("`{}`", row.file);
                } else if field(COLUMNS[1]) {
                    &row.source
                } else if field(COLUMNS[2]) {
                    &row.url
                } else if field(COLUMNS[3]) {
                    &row.licence
                } else if field(COLUMNS[4]) {
                    &row.fetched
                } else if field(COLUMNS[5]) {
                    &row.sha256
                } else {
                    return String::new();
                };
                escape(value)
            })
            .collect();
        format!("| {} |", cells.join(" | "))
    }
}

/// `value` as the text of a cell that reads back as `value`: `\` and `|` escaped, and when
/// that is not enough (`*x*`, `<b>`, `&amp;` …) every ASCII punctuation character escaped.
fn escape(value: &str) -> String {
    let light = value.replace('\\', "\\\\").replace('|', "\\|");
    if reads_back(&light, value) {
        return light;
    }
    let mut heavy = String::new();
    for c in value.chars() {
        if c.is_ascii_punctuation() {
            heavy.push('\\');
        }
        heavy.push(c);
    }
    heavy
}

/// Whether a cell written as `written` is read as `value`.
fn reads_back(written: &str, value: &str) -> bool {
    let text = format!("| A |\n|---|\n| {written} |\n");
    raw_tables(&text)
        .first()
        .and_then(|table| table.rows.first())
        .is_some_and(|(_, cells)| {
            cells
                .first()
                .is_some_and(|cell| cell.trim() == value.trim())
        })
}

/// The refusals of [`LicenceTable::with`] that need no table.
fn check_row(row: &Row) -> Result<(), TableError> {
    let clean = |part: &str| {
        !matches!(part, "" | "." | "..")
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };
    if !row.file.split('/').all(clean) {
        return Err(TableError::BadFile {
            file: row.file.clone(),
        });
    }
    let cells = [
        (COLUMNS[1], &row.source),
        (COLUMNS[2], &row.url),
        (COLUMNS[3], &row.licence),
        (COLUMNS[4], &row.fetched),
        (COLUMNS[5], &row.sha256),
    ];
    match cells.iter().find(|(_, text)| text.contains(['\r', '\n'])) {
        Some((column, _)) => Err(TableError::LineBreak { column }),
        None => Ok(()),
    }
}

/// A table as the parser sees it.
struct Raw {
    range: Range<usize>,
    header: Vec<String>,
    rows: Vec<(Range<usize>, Vec<String>)>,
}

/// The table that has every column, in the text.
fn locate(text: &str) -> Result<Located, TableError> {
    let mut found = raw_tables(text)
        .into_iter()
        .filter(|raw| starts_lines(text, raw))
        .filter_map(|raw| located(text, raw));
    let first = found.next().ok_or(TableError::NoTable)?;
    if found.next().is_some() {
        return Err(TableError::TwoTables);
    }
    Ok(first)
}

/// Whether the table and its rows start at the start of a line, which they do not inside a quote
/// or a list (an indented table is taken for one too).
fn starts_lines(text: &str, raw: &Raw) -> bool {
    std::iter::once(&raw.range)
        .chain(raw.rows.iter().map(|(range, _)| range))
        .all(|range| {
            let before = &text[..range.start];
            before.rsplit('\n').next().is_some_and(str::is_empty)
        })
}

/// `raw` as the licence table, if it has every column.
fn located(text: &str, raw: Raw) -> Option<Located> {
    let position = |name: &str| {
        raw.header
            .iter()
            .position(|cell| cell.trim().eq_ignore_ascii_case(name))
    };
    let at: Vec<usize> = COLUMNS.iter().filter_map(|name| position(name)).collect();
    let [file, source, url, licence, fetched, sha256] = at[..] else {
        return None;
    };
    let rows = raw
        .rows
        .iter()
        .map(|(range, cells)| {
            let cell = |index: usize| cells.get(index).map_or("", |c| c.trim()).to_owned();
            let row = Row {
                file: cell(file),
                source: cell(source),
                url: cell(url),
                licence: cell(licence),
                fetched: cell(fetched),
                sha256: cell(sha256),
            };
            (range.clone(), row)
        })
        .collect();
    let eol = if text[raw.range.clone()].contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    Some(Located {
        header: raw.header,
        rows,
        insert_at: raw.range.end,
        eol,
    })
}

fn raw_tables(text: &str) -> Vec<Raw> {
    let mut found = Vec::new();
    let mut table: Option<Raw> = None;
    let mut row: Vec<String> = Vec::new();
    let mut row_range = 0..0;
    let mut cell: Option<String> = None;
    for (event, range) in Parser::new_ext(text, Options::ENABLE_TABLES).into_offset_iter() {
        match event {
            Event::Start(Tag::Table(_)) => {
                table = Some(Raw {
                    range: trim_end(text, range),
                    header: Vec::new(),
                    rows: Vec::new(),
                });
            }
            Event::End(TagEnd::Table) => found.extend(table.take()),
            Event::Start(Tag::TableHead) => row.clear(),
            Event::Start(Tag::TableRow) => {
                row.clear();
                row_range = trim_end(text, range);
            }
            Event::End(TagEnd::TableHead) => {
                if let Some(table) = table.as_mut() {
                    table.header = std::mem::take(&mut row);
                }
            }
            Event::End(TagEnd::TableRow) => {
                if let Some(table) = table.as_mut() {
                    table
                        .rows
                        .push((row_range.clone(), std::mem::take(&mut row)));
                }
            }
            Event::Start(Tag::TableCell) => cell = Some(String::new()),
            Event::End(TagEnd::TableCell) => row.extend(cell.take()),
            Event::Text(t) | Event::Code(t) => {
                if let Some(cell) = cell.as_mut() {
                    cell.push_str(&t);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some(cell) = cell.as_mut() {
                    cell.push(' ');
                }
            }
            _ => {}
        }
    }
    found
}

/// `range` without the line end at its end.
fn trim_end(text: &str, range: Range<usize>) -> Range<usize> {
    let kept = text[range.clone()].trim_end_matches(['\r', '\n']).len();
    range.start..range.start + kept
}

#[cfg(test)]
mod tests;
