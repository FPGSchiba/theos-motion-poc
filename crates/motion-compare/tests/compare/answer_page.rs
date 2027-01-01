//! Making a page of `answer.md` and reading it as a reader sees it, for the tests of the answer.

use motion_compare::answer::answer;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::report::{report, wrapped};
use crate::support::results::Files;

/// The page of the synthetic files, after `change`.
pub(crate) fn page(change: impl FnOnce(&mut Files)) -> String {
    answer(&wrapped(report(change))).unwrap()
}

/// The tables of a page as rendered: rows of cells, the header first.
pub(crate) fn tables(page: &str) -> Vec<Vec<Vec<String>>> {
    let mut tables: Vec<Vec<Vec<String>>> = Vec::new();
    let mut cell: Option<String> = None;
    for event in Parser::new_ext(page, Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::Table(_)) => tables.push(Vec::new()),
            Event::Start(Tag::TableHead | Tag::TableRow) => {
                tables.last_mut().unwrap().push(Vec::new());
            }
            Event::Start(Tag::TableCell) => cell = Some(String::new()),
            Event::End(TagEnd::TableCell) => {
                let row = tables.last_mut().unwrap().last_mut().unwrap();
                row.push(cell.take().unwrap());
            }
            Event::Text(text) => {
                if let Some(cell) = &mut cell {
                    cell.push_str(&text);
                }
            }
            other => assert!(cell.is_none(), "{other:?} in a cell"),
        }
    }
    tables
}

/// The headline, which stands below the title and the question.
pub(crate) fn headline(page: &str) -> &str {
    page.split("\n\n").nth(2).unwrap()
}

/// The answer and the measures of a part, by the start of its name.
pub(crate) fn part(page: &str, name: &str) -> (String, String) {
    let parts = tables(page).remove(0);
    let row = parts.iter().find(|row| row[0].starts_with(name)).unwrap();
    (row[1].clone(), row[2].clone())
}

/// The value and the verdict of the row of "Every measure" whose measure starts with `measure` and
/// whose value has `unit` in it.
pub(crate) fn judged(page: &str, measure: &str, unit: &str) -> (String, String) {
    let rows = tables(page).remove(1);
    let row = rows
        .iter()
        .find(|row| row[1].starts_with(measure) && row[2].contains(unit))
        .unwrap();
    (row[2].clone(), row[4].clone())
}
