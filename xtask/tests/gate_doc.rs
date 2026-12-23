//! `docs/gate.md` describes the gate as it is built: its tables and lists are compared with the
//! code and the files they describe. Read through `xtask::markdown`, so only the content matters.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;

use xtask::checks::cargo_cmds::Packages;
use xtask::markdown::{self, Table};
use xtask::scope::{PythonNeed, RunScope, Scope, test_packages};
use xtask::verdict::{Check, GATE_ORDER, PR_ONLY};
use xtask::watch::lines::GITHUB_ERROR;
use xtask::watch::state::STATE_WORDS;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const GATE_DOC: &str = "docs/gate.md";

fn read(file: &str) -> TestResult<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("xtask has no parent folder")?;
    Ok(fs::read_to_string(root.join(file))?)
}

/// The body of section `number` of the gate document.
fn section(number: u8) -> TestResult<String> {
    let document = read(GATE_DOC)?;
    markdown::sections(&document, 2)
        .into_iter()
        .find(|section| section.heading.text.starts_with(&format!("{number}. ")))
        .map(|section| markdown::normalise(section.body).into_owned())
        .ok_or_else(|| format!("{GATE_DOC} has no section {number}").into())
}

/// The table of section 1 with the header `header`.
fn table(header: &[&str]) -> TestResult<Table> {
    markdown::tables(&section(1)?)
        .into_iter()
        .find(|table| table.header == header)
        .ok_or_else(|| format!("section 1 has no table with the header {header:?}").into())
}

/// The list `key` of strings at `path` in the TOML file `file`.
fn toml_list(file: &str, path: &[&str], key: &str) -> TestResult<Vec<String>> {
    let mut table: toml::Table = read(file)?.parse()?;
    for name in path {
        table = match table.remove(*name) {
            Some(toml::Value::Table(inner)) => inner,
            _ => return Err(format!("{file} has no table {name}").into()),
        };
    }
    table
        .get(key)
        .and_then(toml::Value::as_array)
        .ok_or_else(|| format!("{file} has no list {key}"))?
        .iter()
        .map(|item| Ok(item.as_str().ok_or("not a string")?.to_owned()))
        .collect()
}

fn sorted<T: Ord>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut items: Vec<T> = items.into_iter().collect();
    items.sort();
    items
}

// AC: MP-00.2
#[test]
fn the_table_of_checks_lists_every_check_once() -> TestResult {
    let table = table(&["Check", "Job", "What it runs"])?;
    let documented = sorted(table.rows.iter().filter_map(|row| row.first()).cloned());
    let built = GATE_ORDER.iter().chain(&PR_ONLY).map(|check| check.name());
    // P01 builds `results`.
    let expected = sorted(built.chain(["results"]).map(str::to_owned));
    assert_eq!(documented, expected);
    Ok(())
}

/// The two cells of the row of the not-needed table that starts with `start`.
fn change_cells(start: &str) -> TestResult<(String, String)> {
    let table = table(&["Change", "Runs"])?;
    let row = table
        .rows
        .iter()
        .find(|row| row.first().is_some_and(|cell| cell.starts_with(start)))
        .ok_or_else(|| format!("no row starts with \"{start}\""))?;
    let [change, runs] = &row[..] else {
        return Err("a row does not have two cells".into());
    };
    Ok((change.clone(), runs.clone()))
}

/// The row that starts with `start`: the globs after its colon, and what runs.
fn change_row(start: &str) -> TestResult<(Vec<String>, String)> {
    let (change, runs) = change_cells(start)?;
    let (_, globs) = change.split_once(": ").ok_or("the row lists no paths")?;
    Ok((globs.split(", ").map(str::to_owned).collect(), runs))
}

/// The checks of the gate that a run leaves out.
fn left_out(scope: Scope, python: PythonNeed) -> Vec<Check> {
    let run = RunScope { scope, python };
    GATE_ORDER
        .into_iter()
        .filter(|check| !run.runs(*check))
        .collect()
}

// AC: MP-00.2, MP-00.7
#[test]
fn the_not_needed_table_lists_the_paths_of_the_code_paths_file() -> TestResult {
    for (start, key) in [
        ("Only non-code paths", "non_code"),
        ("Those and gate documents", "gate_docs"),
        ("No Python path", "python"),
    ] {
        let (globs, _) = change_row(start)?;
        assert_eq!(globs, toml_list("gate/code-paths.toml", &[], key)?, "{key}");
    }
    Ok(())
}

// AC: MP-00.2
#[test]
fn the_not_needed_table_names_the_checks_that_run() -> TestResult {
    for (start, scope) in [
        ("Only non-code paths", Scope::DocsOnly),
        ("Those and gate documents", Scope::GateDocs),
    ] {
        let (_, runs) = change_row(start)?;
        let documented: BTreeSet<&str> = runs
            .split(|c: char| !(c.is_ascii_lowercase() || c == '-'))
            .filter_map(Check::from_name)
            .map(Check::name)
            .collect();
        let run = RunScope {
            scope,
            python: PythonNeed::Needed,
        };
        let expected: BTreeSet<&str> = GATE_ORDER
            .into_iter()
            .filter(|check| run.runs(*check))
            .map(Check::name)
            .collect();
        assert_eq!(documented, expected, "{start}");
    }
    Ok(())
}

// AC: MP-00.2, MP-00.7
#[test]
fn any_other_change_runs_every_check_but_python_without_python_paths() -> TestResult {
    let every = || Scope::Every { note: None };
    let (_, runs) = change_cells("Anything else")?;
    assert_eq!(runs, "every check");
    assert_eq!(left_out(every(), PythonNeed::Needed), []);
    let (_, runs) = change_cells("No Python path")?;
    assert!(runs.contains("without python"), "{runs}");
    assert_eq!(left_out(every(), PythonNeed::NotNeeded), [Check::Python]);
    Ok(())
}

// AC: MP-00.2
#[test]
fn a_change_of_gate_documents_tests_xtask_only() -> TestResult {
    let (_, runs) = change_cells("Those and gate documents")?;
    assert!(runs.contains("test for xtask only"), "{runs}");
    assert_eq!(test_packages(&Scope::GateDocs), Packages::Gate);
    Ok(())
}

// AC: MP-00.8
#[test]
fn the_pr_watch_paragraph_names_every_word_the_watch_prints() -> TestResult {
    let section = section(1)?;
    let paragraph = section
        .split("\n\n")
        .find(|paragraph| paragraph.trim_start().starts_with("**PR watch.**"))
        .ok_or("section 1 has no paragraph on the PR watch")?;
    let documented: BTreeSet<String> = markdown::code_spans(paragraph)
        .into_iter()
        .filter(|span| span.chars().all(|c| c.is_ascii_uppercase() || c == ' '))
        .collect();
    let printed: BTreeSet<String> = STATE_WORDS
        .into_iter()
        .chain([GITHUB_ERROR])
        .map(str::to_owned)
        .collect();
    assert_eq!(documented, printed);
    Ok(())
}

// AC: MP-00.7
#[test]
fn the_lints_section_names_the_rule_sets_of_ruff() -> TestResult {
    let section = section(2)?;
    let (_, python) = section
        .split_once("Python: ")
        .ok_or("section 2 says nothing about Python")?;
    let is_rule = |span: &String| {
        span.starts_with(|c: char| c.is_ascii_uppercase())
            && span
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    };
    let documented = sorted(markdown::code_spans(python).into_iter().filter(is_rule));
    let selected = sorted(toml_list(
        "pyproject.toml",
        &["tool", "ruff", "lint"],
        "select",
    )?);
    assert_eq!(documented, selected);
    Ok(())
}
