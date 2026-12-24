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
        locate(text).ok_or(TableError::NoTable)?;
        Ok(Self {
            text: text.to_owned(),
        })
    }

    /// The row of `file`, if the table has one.
    #[must_use]
    pub fn row(&self, file: &str) -> Option<Row> {
        locate(&self.text)?
            .rows
            .into_iter()
            .map(|(_, row)| row)
            .find(|row| row.file == file)
    }

    /// The table with `row` added after the last row, or in the place of the row of the same file.
    /// Every other byte stays.
    #[must_use]
    pub fn with(&self, row: &Row) -> Self {
        let Some(found) = locate(&self.text) else {
            return self.clone();
        };
        let line = found.format(row);
        let text = match found.rows.iter().find(|(_, old)| old.file == row.file) {
            Some((_, old)) if old == row => return self.clone(),
            Some((range, _)) => splice(&self.text, range.clone(), &line),
            None => {
                let at = found.insert_at;
                splice(&self.text, at..at, &format!("{}{line}", found.eol))
            }
        };
        Self { text }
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

/// `text` as the text of a cell: `|` escaped, line breaks as spaces.
fn escape(text: &str) -> String {
    text.replace(['\r', '\n'], " ").replace('|', "\\|")
}

/// A table as the parser sees it.
struct Raw {
    range: Range<usize>,
    header: Vec<String>,
    rows: Vec<(Range<usize>, Vec<String>)>,
}

/// The first table that has every column.
fn locate(text: &str) -> Option<Located> {
    raw_tables(text).into_iter().find_map(|raw| {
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
mod tests {
    use xtask::checks::data_licences::{DataFile, check};

    use super::*;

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
        let result = table(EMPTY).with(&new);
        assert_eq!(result.text(), format!("{EMPTY}{}", line_of(&new)));
        assert_eq!(result.row("accad-male2/Male2_B3_Walk.bvh"), Some(new));
        passes(result.text(), &[("accad-male2/Male2_B3_Walk.bvh", HASH)]);
        passes(result.text(), &[]);
    }

    // AC: MP-03.4
    #[test]
    fn a_new_row_follows_the_last_one_and_a_changed_row_replaces_its_own_bytes() {
        let (a, b) = (row("s/a.bvh", "A", HASH), row("s/b.bvh", "B", HASH));
        let two = table(EMPTY).with(&a).with(&b);
        assert_eq!(two.text(), format!("{EMPTY}{}{}", line_of(&a), line_of(&b)));
        let changed = row("s/a.bvh", "A, retargeted", &"f".repeat(64));
        let result = two.with(&changed);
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
        let once = table(EMPTY).with(&a);
        assert_eq!(once.with(&a), once);
        let odd = format!(
            "{EMPTY}|  `s/a.bvh`  |A|https://example.org/a.zip| CC-BY-3.0 |2026-12-24|{HASH}|\n"
        );
        let odd = table(&odd);
        assert_eq!(odd.with(&a).text(), odd.text());
    }

    // AC: MP-03.4
    #[test]
    fn a_bar_in_a_text_is_escaped_and_read_back() {
        let a = row("s/a.bvh", "A | B, the walk", HASH);
        let result = table(EMPTY).with(&a);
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
        let result = table(bare).with(&a);
        assert_eq!(result.text(), format!("{bare}\n{}", line_of(&a).trim_end()));
        let b = row("s/b.bvh", "B", HASH);
        let more = result.with(&b);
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
        let result = table(text).with(&a);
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
        let result = table(&text).with(&b);
        let expected = format!(
            "{EMPTY}{}{}\nNotes after the table.\n\n- one\n",
            line_of(&a),
            line_of(&b)
        );
        assert_eq!(result.text(), expected);
        let changed = result.with(&row("s/a.bvh", "A2", HASH));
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
        let result = table(&crlf).with(&a);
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
        let result = table(&format!("{other}{EMPTY}")).with(&a);
        assert_eq!(result.text(), format!("{other}{EMPTY}{}", line_of(&a)));
    }
}
