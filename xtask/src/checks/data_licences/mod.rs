//! The `data-licences` check (`docs/gate.md` §1, umbrella G8): no motion data is tracked by git, and
//! every file in `data/` has an entry in `data/LICENSES.md` with its SHA-256.
//!
//! - `table`: reads the table of the licence file and finds what is wrong with it.
//! - `files`: lists and hashes the files of `data/` on this machine.
//!
//! The rules (`docs/specs/phases/P00-foundation-and-gate.md` §5.4): git tracks nothing in `data/`
//! but the table, and no motion file outside `tests/fixtures/` (the index decides); every file in
//! `data/` has an entry and its hash matches (the disk decides); the table is well formed. An entry
//! whose file is not on this machine is a note, because CI has no data. The check does not judge
//! the licences themselves: `motion fetch-clips` does.
//!
//! Findings name a path or a line of the table and never repeat a cell or a file's content, because
//! the CI runner reads commands from output.

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::files::is_fixture;
use crate::git::Git;
use crate::verdict::{Check, Finding, Verdict};
use crate::{Error, Result};

mod files;
mod table;

pub use files::DataFile;

/// The licence table, repo-relative.
const LICENCES_FILE: &str = "data/LICENSES.md";

/// The extensions of motion files, in lower case.
const MOTION_EXTENSIONS: [&str; 5] = ["bvh", "fbx", "c3d", "amc", "asf"];

/// The files that Finder and the Windows Explorer write into the folders they show.
const SYSTEM_FILES: [&str; 3] = [".DS_Store", "Thumbs.db", "desktop.ini"];

/// Checks `tracked` (the files git tracks, repo-relative with `/`), `table` (the content of
/// `data/LICENSES.md`) and `files` (the files of `data/` on this machine).
#[must_use]
pub fn check(tracked: &[String], table: &str, files: &[DataFile]) -> Verdict {
    check_with(tracked, Some(table), files)
}

/// [`check`] with a table that may be missing.
fn check_with(tracked: &[String], table: Option<&str>, files: &[DataFile]) -> Verdict {
    let parsed = table::parse(table);
    let mut findings = tracked_findings(tracked);
    findings.extend(parsed.findings);
    let mut listed = HashSet::new();
    let mut sorted: Vec<&DataFile> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    for file in sorted {
        let key = table::key(&file.path);
        let path = format!("data/{}", file.path);
        match parsed.entries.get(&key) {
            None => findings.push(finding(&path, no_entry(&file.path))),
            Some(entry) => {
                listed.insert(key);
                if let Some(expected) = &entry.sha256
                    && !expected.eq_ignore_ascii_case(&file.sha256)
                {
                    findings.push(finding(
                        &path,
                        format!(
                            "the SHA-256 differs from the entry at line {} of `data/LICENSES.md`",
                            entry.line
                        ),
                    ));
                }
            }
        }
    }
    let mut verdict = Verdict::with(Check::DataLicences, findings);
    let absent = parsed.entries.len().saturating_sub(listed.len());
    if absent > 0 {
        verdict.notes.push(format!(
            "{absent} {} of `data/LICENSES.md` {} no file on this machine",
            if absent == 1 { "entry" } else { "entries" },
            if absent == 1 { "has" } else { "have" }
        ));
    }
    verdict
}

/// What to do about the file at `path`, which has no entry in the table.
fn no_entry(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    if SYSTEM_FILES.contains(&name) {
        "the operating system wrote this file, it is not motion data: delete it"
    } else {
        "the file has no entry in `data/LICENSES.md`; write the name relative to `data/`, with \
         `/`, in backticks"
    }
}

fn finding(file: &str, message: impl Into<String>) -> Finding {
    Finding {
        file: Some(file.to_owned()),
        line: None,
        message: message.into(),
    }
}

/// Rules 1 and 2, by the files git tracks. A tracked file in `data/` gets the first finding only.
fn tracked_findings(tracked: &[String]) -> Vec<Finding> {
    let mut sorted: Vec<&String> = tracked.iter().collect();
    sorted.sort();
    sorted.dedup();
    sorted
        .into_iter()
        .filter_map(|path| {
            if path == "data" || (path.starts_with("data/") && path != LICENCES_FILE) {
                Some(finding(
                    path,
                    "git tracks a file in `data/`: motion data is never committed (umbrella G8)",
                ))
            } else if is_motion_file(path) && !is_fixture(path) {
                Some(finding(
                    path,
                    "git tracks a motion file outside a `tests/fixtures/` folder (umbrella G8)",
                ))
            } else {
                None
            }
        })
        .collect()
}

/// Whether the file name of `path` has a motion extension, in any case.
fn is_motion_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').is_some_and(|(_, extension)| {
        MOTION_EXTENSIONS
            .iter()
            .any(|motion| extension.eq_ignore_ascii_case(motion))
    })
}

/// Runs the check on the repository at `root`.
///
/// # Errors
///
/// Fails when git cannot list the tracked files (also when `root` is not a git work tree), or
/// `data/` or the table cannot be read.
pub fn run(root: &Path) -> Result<Verdict> {
    // Git's own error says why the root cannot be listed, a missing work tree included.
    let tracked = Git::new(root).tracked_files()?;
    let table = read_table(root)?;
    let scan = files::scan(root)?;
    let mut verdict = check_with(&tracked, table.as_deref(), &scan.files);
    verdict.findings.extend(scan.findings);
    Ok(verdict)
}

/// The content of `data/LICENSES.md`, or `None` when there is no such file.
fn read_table(root: &Path) -> Result<Option<String>> {
    let path = root.join(LICENCES_FILE);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(source) if source.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Io { path, source }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str =
        "| File | Source | URL | Licence | Fetched | SHA-256 |\n|---|---|---|---|---|---|\n";
    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn row(file: &str, hash: &str) -> String {
        format!("| {file} | s | https://x | CC0 | 2026-01-01 | {hash} |\n")
    }

    fn table(rows: &[String]) -> String {
        format!("# Licences\n\n{HEADER}{}", rows.concat())
    }

    fn data_file(path: &str, hash: &str) -> DataFile {
        DataFile {
            path: path.to_owned(),
            sha256: hash.to_owned(),
        }
    }

    fn messages(verdict: &Verdict) -> Vec<String> {
        verdict
            .findings
            .iter()
            .map(|finding| {
                format!(
                    "{}:{}: {}",
                    finding.file.as_deref().unwrap_or("-"),
                    finding.line.unwrap_or(0),
                    finding.message
                )
            })
            .collect()
    }

    fn files_of(verdict: &Verdict) -> Vec<Option<&str>> {
        verdict.findings.iter().map(|f| f.file.as_deref()).collect()
    }

    // AC: MP-00.9
    #[test]
    fn an_empty_table_and_no_files_pass() {
        assert_eq!(
            check(&[], &table(&[]), &[]),
            Verdict::pass(Check::DataLicences)
        );
    }

    // AC: MP-00.9
    #[test]
    fn a_tracked_file_in_data_fails_but_the_licence_table_does_not() {
        let tracked = ["data/LICENSES.md".to_owned(), "data/walk.bvh".to_owned()];
        let verdict = check(&tracked, &table(&[]), &[]);
        assert_eq!(
            files_of(&verdict),
            [Some("data/walk.bvh")],
            "{:?}",
            messages(&verdict)
        );
    }

    // AC: MP-00.9
    #[test]
    fn a_tracked_motion_file_outside_fixtures_fails_whatever_its_case() {
        let tracked = [
            "clips/a.FBX".to_owned(),
            "clips/b.Bvh".to_owned(),
            "crates/a/tests/fixtures/a.bvh".to_owned(),
            "tests/fixtures/b.c3d".to_owned(),
            "clips/readme.md".to_owned(),
            "clips/amc".to_owned(),
        ];
        let verdict = check(&tracked, &table(&[]), &[]);
        assert_eq!(
            files_of(&verdict),
            [Some("clips/a.FBX"), Some("clips/b.Bvh")],
            "{:?}",
            messages(&verdict)
        );
    }

    // AC: MP-00.9
    #[test]
    fn a_tracked_file_in_data_gets_one_finding_for_being_tracked() {
        let tracked = ["data/walk.bvh".to_owned()];
        let verdict = check(
            &tracked,
            &table(&[row("walk.bvh", HASH)]),
            &[data_file("walk.bvh", HASH)],
        );
        assert_eq!(verdict.findings.len(), 1, "{:?}", messages(&verdict));
    }

    // AC: MP-00.9
    #[test]
    fn a_file_without_an_entry_fails_at_any_depth() {
        let files = [data_file("a/b/c.bvh", HASH), data_file("z.bin", HASH)];
        let verdict = check(&[], &table(&[]), &files);
        assert_eq!(
            files_of(&verdict),
            [Some("data/a/b/c.bvh"), Some("data/z.bin")],
            "{:?}",
            messages(&verdict)
        );
    }

    // AC: MP-00.9
    #[test]
    fn a_changed_hash_fails_and_an_upper_case_hash_matches() {
        let other = "f".repeat(64);
        let verdict = check(
            &[],
            &table(&[row("a.bvh", HASH)]),
            &[data_file("a.bvh", &other)],
        );
        assert_eq!(
            files_of(&verdict),
            [Some("data/a.bvh")],
            "{:?}",
            messages(&verdict)
        );
        let upper = HASH.to_ascii_uppercase();
        let verdict = check(
            &[],
            &table(&[row("a.bvh", &upper)]),
            &[data_file("a.bvh", HASH)],
        );
        assert_eq!(verdict, Verdict::pass(Check::DataLicences));
    }

    // AC: MP-00.9
    #[test]
    fn malformed_tables_fail_once_per_fault() {
        let no_column = "| File | SHA-256 |\n|---|---|\n| a.bvh | 00 |\n".to_owned();
        let faulty = [
            ("a missing column", no_column),
            (
                "an empty cell",
                table(&[format!("| a.bvh | | https://x | CC0 | d | {HASH} |\n")]),
            ),
            ("an absolute path", table(&[row("/abs", HASH)])),
            ("a drive path", table(&[row("C:/x", HASH)])),
            ("a parent", table(&[row("a/../b", HASH)])),
            ("a backslash", table(&[row("a\\b", HASH)])),
            ("a short hash", table(&[row("a.bvh", &HASH[..63])])),
            ("a long hash", table(&[row("a.bvh", &format!("{HASH}0"))])),
            ("a non-hex hash", table(&[row("a.bvh", &"g".repeat(64))])),
            ("no table at all", "# Licences\n".to_owned()),
            (
                "a path twice",
                table(&[row("a.bvh", HASH), row("a.bvh", HASH)]),
            ),
        ];
        for (name, text) in faulty {
            let verdict = check(&[], &text, &[]);
            assert_eq!(
                verdict.findings.len(),
                1,
                "{name}: {:?}",
                messages(&verdict)
            );
            assert_eq!(
                verdict.findings[0].file.as_deref(),
                Some("data/LICENSES.md"),
                "{name}"
            );
        }
    }

    // AC: MP-00.9
    #[test]
    fn a_finding_names_the_row_and_never_quotes_the_cell() {
        let text = table(&[row("ok.bvh", HASH), row("::error::boom/../x", HASH)]);
        let verdict = check(&[], &text, &[]);
        assert_eq!(verdict.findings.len(), 1);
        assert_eq!(verdict.findings[0].line, Some(6));
        assert!(!verdict.findings[0].message.contains("boom"));
    }

    // AC: MP-00.9
    #[test]
    fn names_with_spaces_bars_and_non_ascii_letters_match_with_or_without_backticks() {
        let names = [
            ("a b.bvh", "a b.bvh"),
            ("lauf_\u{fc}.bvh", "lauf_\u{fc}.bvh"),
            ("a\\|b.bvh", "a|b.bvh"),
        ];
        for (written, on_disk) in names {
            for cell in [written.to_owned(), format!("`{written}`")] {
                let verdict = check(
                    &[],
                    &table(&[row(&cell, HASH)]),
                    &[data_file(on_disk, HASH)],
                );
                assert_eq!(verdict, Verdict::pass(Check::DataLicences), "{cell}");
            }
        }
    }

    // AC: MP-00.9
    #[test]
    fn a_decomposed_name_on_disk_matches_a_composed_entry() {
        let composed = "lauf_\u{fc}.bvh";
        let decomposed = "lauf_u\u{308}.bvh";
        let verdict = check(
            &[],
            &table(&[row(composed, HASH)]),
            &[data_file(decomposed, HASH)],
        );
        assert_eq!(verdict, Verdict::pass(Check::DataLicences));
    }

    // AC: MP-00.9
    #[test]
    fn paths_are_compared_exactly() {
        let verdict = check(
            &[],
            &table(&[row("Walk.bvh", HASH)]),
            &[data_file("walk.bvh", HASH)],
        );
        assert_eq!(
            files_of(&verdict),
            [Some("data/walk.bvh")],
            "{:?}",
            messages(&verdict)
        );
    }

    // AC: MP-00.9
    #[test]
    fn an_entry_without_a_file_is_a_note_and_passes() {
        let verdict = check(&[], &table(&[row("gone.bvh", HASH)]), &[]);
        assert!(verdict.passed(), "{:?}", messages(&verdict));
        assert_eq!(verdict.notes.len(), 1);
        assert!(!verdict.notes[0].contains("gone"));
    }

    // AC: MP-00.9
    #[test]
    fn a_missing_table_is_a_finding_and_files_still_lack_entries() {
        let verdict = check_with(&[], None, &[data_file("a.bvh", HASH)]);
        assert_eq!(
            files_of(&verdict),
            [Some("data/LICENSES.md"), Some("data/a.bvh")],
            "{:?}",
            messages(&verdict)
        );
    }

    // AC: MP-00.9
    #[test]
    fn a_tracked_path_named_data_is_a_finding() {
        let verdict = check(&["data".to_owned()], &table(&[]), &[]);
        assert_eq!(
            files_of(&verdict),
            [Some("data")],
            "{:?}",
            messages(&verdict)
        );
    }

    // AC: MP-00.9
    #[test]
    fn the_no_entry_finding_says_how_to_write_a_name_and_one_entry_is_not_plural() {
        let verdict = check(&[], &table(&[row("gone.bvh", HASH)]), &[]);
        assert_eq!(
            verdict.notes,
            ["1 entry of `data/LICENSES.md` has no file on this machine"]
        );
        let verdict = check(&[], &table(&[]), &[data_file("a.bvh", HASH)]);
        assert!(
            verdict.findings[0].message.contains("backticks"),
            "{:?}",
            messages(&verdict)
        );
    }

    // AC: MP-00.9
    #[test]
    fn a_file_the_system_wrote_is_a_finding_that_says_to_delete_it() {
        for path in [".DS_Store", "walks/Thumbs.db", "a/b/desktop.ini"] {
            let verdict = check(&[], &table(&[]), &[data_file(path, HASH)]);
            assert_eq!(verdict.findings.len(), 1, "{path}");
            let message = &verdict.findings[0].message;
            assert!(message.contains("delete it"), "{path}: {message}");
            assert!(!message.contains("backticks"), "{path}: {message}");
        }
        // Only these exact names.
        for path in ["DS_Store", "a.DS_Store", "Thumbs.db/a.bvh", "thumbs.db"] {
            let verdict = check(&[], &table(&[]), &[data_file(path, HASH)]);
            let message = &verdict.findings[0].message;
            assert!(message.contains("backticks"), "{path}: {message}");
        }
    }

    // AC: MP-00.9
    #[test]
    fn paths_with_empty_or_dot_parts_are_malformed() {
        for path in ["./b.bvh", "a//b.bvh", "a/", "a/./b.bvh", "."] {
            let verdict = check(&[], &table(&[row(path, HASH)]), &[]);
            assert_eq!(
                verdict.findings.len(),
                1,
                "{path}: {:?}",
                messages(&verdict)
            );
        }
    }

    // AC: MP-00.9
    #[test]
    fn findings_come_in_a_stable_order() {
        let tracked = ["data/z.bvh".to_owned(), "clips/a.fbx".to_owned()];
        let files = [data_file("y.bin", HASH), data_file("b.bin", HASH)];
        let first = check(&tracked, &table(&[]), &files);
        let again = check(&tracked, &table(&[]), &files);
        assert_eq!(first, again);
        assert_eq!(
            files_of(&first),
            [
                Some("clips/a.fbx"),
                Some("data/z.bvh"),
                Some("data/b.bin"),
                Some("data/y.bin")
            ]
        );
    }
}
