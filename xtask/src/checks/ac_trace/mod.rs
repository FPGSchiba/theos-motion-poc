//! The `ac-trace` check: every acceptance criterion of the phase has a test that proves it, and
//! every tag names a criterion that exists (`docs/gate.md` §4).
//!
//! A test proves criteria by a `// AC: <id>[, <id>]*` comment directly above it, or `# AC: …` in
//! Python ([`rust_tags`], [`python_tags`]). The core is [`check`]: the umbrella spec, the phase and
//! the tags in, a verdict and a table of criteria out. [`run`] and [`run_phase`] gather the tags
//! from the repository and the phase from the branch.
//!
//! The table is for people. Its lines come from the pull request (paths and test names), and
//! the runner reads a line that starts with `::` as a workflow command, so every line starts with
//! fixed text and the text from sources has its control characters replaced.

pub mod python_tags;
pub mod rust_tags;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

use crate::branch::{BranchKind, Phase, parse_branch, phase_of};
use crate::ci::CiEvent;
use crate::git::Git;
use crate::python_source;
use crate::umbrella::{self, Umbrella};
use crate::verdict::{Check, Finding, Verdict};
use crate::view::{Shared, View};
use crate::{Error, Result};

/// A `// AC: <id>[, <id>]*` comment, or `# AC: …` in Python, that is directly above a test.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tag {
    /// The file, repo-relative with `/`.
    pub file: String,
    /// The line of the comment, counting from 1.
    pub line: u32,
    /// The ids the comment names, in the order written.
    pub ids: Vec<String>,
    /// The name of the test function.
    pub test: Option<String>,
    /// Whether the test proves its criteria: it is not ignored or skipped, and no `cfg` can
    /// switch it off.
    pub counts: bool,
}

/// Compares the tags with the umbrella spec and writes the table of criteria to `out`.
///
/// Every id of a tag must be in the umbrella. With a `phase` every criterion of the phase also
/// needs a tag that counts; without a phase only the rules for tags apply.
///
/// A table that cannot be written is a note: the report writes to the same `out` right after and
/// fails there.
#[must_use]
pub fn check(
    umbrella: &Umbrella,
    phase: Option<Phase>,
    tags: &[Tag],
    out: &mut dyn Write,
) -> Verdict {
    let mut verdict = Verdict::pass(Check::AcTrace);
    let known = umbrella.all_ids();
    for tag in tags {
        for id in tag.ids.iter().filter(|id| !known.contains(*id)) {
            verdict.findings.push(Finding::at(
                &tag.file,
                tag.line,
                format!(
                    "the tag names `{id}`, which is not an acceptance criterion of the umbrella \
                     spec ({})",
                    umbrella::PATH
                ),
            ));
        }
    }

    let (heading, listed) = match phase {
        None => {
            verdict.notes.push(
                "there is no phase (the branch is not `phase/PNN-…`), so only the rules for tags \
                 were checked"
                    .to_owned(),
            );
            let tagged: BTreeSet<&String> = tags
                .iter()
                .flat_map(|tag| &tag.ids)
                .filter(|id| known.contains(*id))
                .collect();
            let heading = format!("no phase; criteria with a tag: {}", tagged.len());
            (heading, tagged.into_iter().cloned().collect())
        }
        Some(phase) => match umbrella.phase(phase) {
            None => {
                verdict.findings.push(Finding::new(format!(
                    "the umbrella spec ({}) has no phase {phase}",
                    umbrella::PATH
                )));
                (phase.to_string(), Vec::new())
            }
            Some(info) => {
                for id in info.acs.iter().filter(|id| !proven(tags, id)) {
                    verdict.findings.push(Finding::new(format!(
                        "{id} of {phase} has no test that counts: put `// AC: {id}` (Rust) or \
                         `# AC: {id}` (Python) directly above a test that is not ignored or \
                         skipped and not behind a `cfg` other than the target OS"
                    )));
                }
                let heading = format!("{phase} {}; criteria: {}", info.name, info.acs.len());
                (heading, info.acs.clone())
            }
        },
    };

    let mut lines = vec![format!("ac-trace: {heading}")];
    for id in &listed {
        lines.extend(
            tags.iter()
                .filter(|tag| tag.ids.contains(id))
                .map(|tag| row(id, tag)),
        );
        if !proven(tags, id) {
            lines.push(line(id, "no counting test"));
        }
    }
    for text in &lines {
        if let Err(error) = writeln!(out, "{text}") {
            verdict.notes.push(format!(
                "the table of criteria could not be written: {error}"
            ));
            break;
        }
    }
    verdict
}

/// Whether some tag that counts names `id`.
fn proven(tags: &[Tag], id: &str) -> bool {
    tags.iter()
        .any(|tag| tag.counts && tag.ids.iter().any(|named| named == id))
}

/// The table row of `tag`, which names `id`.
fn row(id: &str, tag: &Tag) -> String {
    let mut place = format!("{}:{}", printable(&tag.file), tag.line);
    if let Some(test) = &tag.test {
        place.push(' ');
        place.push_str(&printable(test));
    }
    if !tag.counts {
        place.push_str(" (does not count)");
    }
    line(id, &place)
}

/// One line of the table: the id and the text.
fn line(id: &str, text: &str) -> String {
    format!("{id:<9} {text}")
}

/// `text` with every control character and line break replaced by `?`.
fn printable(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
                '?'
            } else {
                c
            }
        })
        .collect()
}

/// Runs the check on the repository at `root`, for the phase of the branch.
///
/// The branch is the head branch of a pull request event, or else the one that is checked out;
/// only `phase/PNN-…` has a phase. The Rust tests come from the workspace view of `shared`, the
/// Python tests from the files of the repository.
///
/// # Errors
///
/// Fails when the umbrella spec or a source file cannot be read, the umbrella lists no criteria,
/// the workspace view cannot be built, or `HEAD` is detached outside a pull request.
pub fn run(
    root: &Path,
    ci: Option<&CiEvent>,
    shared: &Shared,
    out: &mut dyn Write,
) -> Result<Verdict> {
    // Only a run under GitHub Actions reads the ref: a unit test that calls `run` without an event
    // must not see the ref of the CI job it runs in (on a tag it would take the tag's path).
    let github_ref = ci.and_then(|_| std::env::var("GITHUB_REF").ok());
    let (branch, note) = branch_for(root, ci, github_ref.as_deref())?;
    let mut verdict = run_phase(root, phase_of(&branch), shared, out)?;
    verdict.notes.extend(note);
    Ok(verdict)
}

/// The tag name of a `GITHUB_REF` of the form `refs/tags/<name>`; `None` for any other ref.
#[must_use]
pub fn tag_of(github_ref: Option<&str>) -> Option<&str> {
    github_ref
        .and_then(|name| name.strip_prefix("refs/tags/"))
        .filter(|name| !name.is_empty())
}

/// The kind of branch the run is for: the head branch of a pull request, else the checked-out
/// branch. A detached `HEAD` at a tag (`github_ref` names it) is a run for the tag, which has no
/// phase. Only [`run`] reads `GITHUB_REF`.
fn branch_for(
    root: &Path,
    ci: Option<&CiEvent>,
    github_ref: Option<&str>,
) -> Result<(BranchKind, Option<String>)> {
    match ci {
        Some(CiEvent::PullRequest(pull_request)) => {
            Ok((parse_branch(&pull_request.head_ref), None))
        }
        Some(CiEvent::Push(_) | CiEvent::Other) | None => match Git::new(root).current_branch()? {
            Some(name) => Ok((parse_branch(&name), None)),
            None => match tag_of(github_ref) {
                Some(tag) => Ok((
                    BranchKind::Other(tag.to_owned()),
                    Some(format!("the run is for the tag {tag}, which has no phase")),
                )),
                None => Err(Error::Missing {
                    what: "the branch name: HEAD is detached, so pass `--phase PNN`".to_owned(),
                }),
            },
        },
    }
}

/// Runs the check on the repository at `root` for `phase`; `shared` holds the workspace
/// view, as in [`run`].
///
/// # Errors
///
/// Fails when the umbrella spec or a source file cannot be read, the umbrella lists no criteria,
/// or the workspace view cannot be built.
pub fn run_phase(
    root: &Path,
    phase: Option<Phase>,
    shared: &Shared,
    out: &mut dyn Write,
) -> Result<Verdict> {
    let umbrella = umbrella::load(root)?;
    let (tags, mut findings) = scan_files(root, shared.view(root)?)?;
    let mut verdict = check(&umbrella, phase, &tags, out);
    // The problems with tags come first, in file order, then the ones about ids and criteria.
    findings.append(&mut verdict.findings);
    verdict.findings = findings;
    Ok(verdict)
}

/// The tags and the malformed or dangling tags of every file that is read.
///
/// The Rust files are those of the workspace `view`, which compile in some target; the findings
/// of the view (files that do not parse) come first. A tag in a file that no test target compiles
/// is dangling. The Python files are those of [`python_source::sources`]; one that does not parse
/// is a finding.
///
/// # Errors
///
/// Fails when the Python files cannot be listed or read.
fn scan_files(root: &Path, view: &View) -> Result<(Vec<Tag>, Vec<Finding>)> {
    let mut tags = Vec::new();
    let mut findings = view.findings.clone();
    let test_files = view.test_files();
    for source in view.sources() {
        let (found, problems) = rust_tags::scan(source, test_files.contains(source.path.as_str()));
        tags.extend(found);
        findings.extend(problems);
    }
    for (path, source) in python_source::sources(root)? {
        match source {
            Ok(source) => {
                let (found, problems) = python_tags::scan(&path, &source);
                tags.extend(found);
                findings.extend(problems);
            }
            Err(finding) => findings.push(finding),
        }
    }
    Ok((tags, findings))
}

/// A test function.
struct Test {
    name: String,
    /// Whether it proves the criteria of its tags.
    counts: bool,
}

/// A line comment of a source file.
struct TagLine<'a> {
    /// The line, counting from 1.
    line: u32,
    text: &'a str,
    /// Whether nothing else is on the line.
    alone: bool,
}

/// The tags among the `comments` of `file`, and the malformed and dangling ones.
///
/// A comment starts with `prefix`. `tests` are the tests of the file, each by the line it starts
/// at. The tags of a test are in the run of comments, each alone on its line, that ends directly
/// above it; for any other tag `why` says what is wrong.
fn resolve(
    file: &str,
    prefix: &str,
    comments: &[TagLine<'_>],
    tests: &BTreeMap<u32, Test>,
    why: &str,
) -> (Vec<Tag>, Vec<Finding>) {
    let owners = owners(tests, comments);
    let mut tags = Vec::new();
    let mut findings = Vec::new();
    for comment in comments {
        match classify(comment.text, prefix) {
            Comment::Other => {}
            Comment::Malformed => findings.push(malformed(file, comment.line, prefix)),
            Comment::Tag(ids) => match owners.get(&comment.line) {
                Some(test) => tags.push(Tag {
                    file: file.to_owned(),
                    line: comment.line,
                    ids,
                    test: Some(test.name.clone()),
                    counts: test.counts,
                }),
                None => findings.push(dangling(file, comment.line, why)),
            },
        }
    }
    (tags, findings)
}

/// The test each comment line is above, for the lines of the run of comments (alone on their
/// line) that ends directly above the test.
fn owners<'a>(tests: &'a BTreeMap<u32, Test>, comments: &[TagLine<'_>]) -> BTreeMap<u32, &'a Test> {
    let alone: BTreeSet<u32> = comments
        .iter()
        .filter(|comment| comment.alone)
        .map(|comment| comment.line)
        .collect();
    let mut owners = BTreeMap::new();
    for (start, test) in tests {
        let mut line = *start;
        while line > 1 && alone.contains(&(line - 1)) {
            line -= 1;
            owners.insert(line, test);
        }
    }
    owners
}

/// What a line is, as far as tags are concerned.
enum Comment {
    /// A well-formed tag, with its ids.
    Tag(Vec<String>),
    /// A line that starts like a tag and is not one.
    Malformed,
    /// Anything else.
    Other,
}

/// Sorts a source line into a tag, a malformed tag or something else. Comments start with
/// `prefix`: `//` or `#`.
///
/// A tag line is exactly `// AC: <id>[, <id>]*`, with white space allowed around it. Any other
/// comment that starts with `AC` as a word, such as `//AC: x` or `// AC - x`, is malformed;
/// `// ACs …` is not, and neither are doc comments (`///`).
fn classify(line: &str, prefix: &str) -> Comment {
    let Some(after_prefix) = line.trim().strip_prefix(prefix) else {
        return Comment::Other;
    };
    let Some(after_ac) = after_prefix.trim_start().strip_prefix("AC") else {
        return Comment::Other;
    };
    if after_ac.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return Comment::Other;
    }
    let ids: Option<Vec<String>> = after_prefix
        .strip_prefix(" AC: ")
        .map(|list| list.split(", ").map(str::to_owned).collect());
    match ids {
        Some(ids) if ids.iter().all(|id| is_tag_id(id)) => Comment::Tag(ids),
        _ => Comment::Malformed,
    }
}

/// An id as a tag may write it: ASCII letters, digits, `.`, `-` and `_`. Whether it is a
/// criterion is for [`check`].
fn is_tag_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// The finding for a comment that looks like a tag and is not one.
fn malformed(file: &str, line: u32, prefix: &str) -> Finding {
    Finding::at(
        file,
        line,
        format!(
            "this comment starts like a tag but is not one: a tag is exactly `{prefix} AC: <id>`, \
             or `{prefix} AC: <id>, <id>` for several, with one space after `{prefix}` and after \
             `:`"
        ),
    )
}

/// The finding for a tag that is not directly above a test; `why` says what is in the way.
fn dangling(file: &str, line: u32, why: &str) -> Finding {
    Finding::at(
        file,
        line,
        format!("this tag is not directly above a test: {why}"),
    )
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;
    use crate::git::testing::{TestResult, commit, git, init_repo};
    use crate::view::ViewOptions;
    use crate::{Error, umbrella};

    const UMBRELLA: &str =
        include_str!("../../../tests/fixtures/ac-trace/complete-phase/docs/specs/00-umbrella.md");

    /// A holder of a view that builds on a fixture workspace: offline, no `--locked`.
    fn shared() -> Shared {
        Shared::with(ViewOptions::FIXTURE)
    }

    fn phase(text: &str) -> TestResult<Phase> {
        Ok(text.parse()?)
    }

    fn tag(file: &str, line: u32, ids: &[&str], test: Option<&str>, counts: bool) -> Tag {
        Tag {
            file: file.to_owned(),
            line,
            ids: ids.iter().map(|id| (*id).to_owned()).collect(),
            test: test.map(str::to_owned),
            counts,
        }
    }

    /// The verdict and the table of a check against the fixture umbrella (P90, two criteria).
    fn run_check(phase: Option<Phase>, tags: &[Tag]) -> TestResult<(Verdict, Vec<String>)> {
        let mut out = Vec::new();
        let verdict = check(&umbrella::parse(UMBRELLA)?, phase, tags, &mut out);
        let table = String::from_utf8(out)?.lines().map(str::to_owned).collect();
        Ok((verdict, table))
    }

    // AC: MP-00.5
    #[test]
    fn a_phase_criterion_without_a_counting_tag_is_a_finding() -> TestResult {
        let p90 = Some(phase("P90")?);
        let first = tag("src/a.rs", 3, &["MP-90.1"], Some("one"), true);

        let (verdict, _) = run_check(p90, std::slice::from_ref(&first))?;
        assert_eq!(verdict.check, Check::AcTrace);
        assert_eq!(verdict.findings.len(), 1, "{:?}", verdict.findings);
        assert!(verdict.findings[0].message.contains("MP-90.2"));

        // A tag that does not count proves nothing.
        let ignored = tag("src/a.rs", 9, &["MP-90.2"], Some("two"), false);
        let (verdict, _) = run_check(p90, &[first.clone(), ignored])?;
        assert_eq!(verdict.findings.len(), 1, "{:?}", verdict.findings);

        // One tag may prove several criteria.
        let both = tag("src/a.rs", 3, &["MP-90.1", "MP-90.2"], Some("both"), true);
        let (verdict, _) = run_check(p90, &[both])?;
        assert!(verdict.passed(), "{:?}", verdict.findings);
        Ok(())
    }

    // AC: MP-00.5
    #[test]
    fn an_unknown_id_is_a_finding_at_its_tag() -> TestResult {
        let tags = [
            tag("src/a.rs", 3, &["MP-90.1", "MP-90.2"], Some("one"), true),
            tag("src/b.rs", 7, &["MP-99.9"], Some("two"), true),
            // Even a test that does not count must name a criterion that exists.
            tag("src/c.rs", 2, &["MP-98.1"], Some("three"), false),
            // An id of another phase is known; it just proves nothing for this one.
            tag("src/d.rs", 4, &["MP-91.1"], Some("four"), true),
        ];
        for phase in [Some(phase("P90")?), None] {
            let (verdict, _) = run_check(phase, &tags)?;
            let places: Vec<(Option<&str>, Option<u32>)> = verdict
                .findings
                .iter()
                .map(|finding| (finding.file.as_deref(), finding.line))
                .collect();
            assert_eq!(
                places,
                [(Some("src/b.rs"), Some(7)), (Some("src/c.rs"), Some(2))]
            );
            assert!(verdict.findings[0].message.contains("MP-99.9"));
            assert!(verdict.findings[1].message.contains("MP-98.1"));
        }
        Ok(())
    }

    #[test]
    fn without_a_phase_only_the_rules_for_tags_apply() -> TestResult {
        let (verdict, table) = run_check(None, &[])?;
        assert!(verdict.passed(), "{:?}", verdict.findings);
        assert_eq!(verdict.notes.len(), 1, "{:?}", verdict.notes);
        assert_eq!(table, ["ac-trace: no phase; criteria with a tag: 0"]);
        Ok(())
    }

    #[test]
    fn a_phase_that_is_not_in_the_umbrella_is_a_finding() -> TestResult {
        let (verdict, _) = run_check(Some(phase("P77")?), &[])?;
        assert_eq!(verdict.findings.len(), 1, "{:?}", verdict.findings);
        assert!(verdict.findings[0].message.contains("P77"));
        Ok(())
    }

    #[test]
    fn the_table_lists_every_criterion_with_its_tests() -> TestResult {
        let tags = [
            tag("src/a.rs", 3, &["MP-90.1"], Some("one"), true),
            tag(
                "tests/a.rs",
                12,
                &["MP-90.1", "MP-90.2"],
                Some("shows_a_record"),
                true,
            ),
            tag("src/a.rs", 20, &["MP-90.1"], None, true),
            tag("src/a.rs", 30, &["MP-90.2"], Some("later"), false),
        ];
        let (verdict, table) = run_check(Some(phase("P90")?), &tags)?;
        assert!(verdict.passed(), "{:?}", verdict.findings);
        assert_eq!(
            table,
            [
                "ac-trace: P90 Fixture phase; criteria: 2",
                "MP-90.1   src/a.rs:3 one",
                "MP-90.1   tests/a.rs:12 shows_a_record",
                "MP-90.1   src/a.rs:20",
                "MP-90.2   tests/a.rs:12 shows_a_record",
                "MP-90.2   src/a.rs:30 later (does not count)",
            ]
        );

        let (_, table) = run_check(Some(phase("P90")?), &tags[..1])?;
        assert_eq!(
            table.last().map(String::as_str),
            Some("MP-90.2   no counting test")
        );

        // Without a phase the table is every criterion that has a tag.
        let (_, table) = run_check(None, &tags[..1])?;
        assert_eq!(
            table,
            [
                "ac-trace: no phase; criteria with a tag: 1",
                "MP-90.1   src/a.rs:3 one",
            ]
        );
        Ok(())
    }

    #[test]
    fn every_line_of_the_table_starts_with_fixed_text() -> TestResult {
        // Paths and names come from the pull request; the runner reads a line that starts with
        // two colons as a workflow command, and a lone carriage return starts a new line.
        let tags = [
            tag(
                "a\r::error x.rs",
                1,
                &["MP-90.1"],
                Some("t\n::error b\r::warning c"),
                true,
            ),
            tag(
                "src/\u{2028}::error.rs",
                2,
                &["MP-90.2"],
                Some("\u{85}::error"),
                false,
            ),
        ];
        let (_, table) = run_check(Some(phase("P90")?), &tags)?;
        assert!(table.len() >= 3, "{table:?}");
        for line in &table {
            assert!(
                line.starts_with("ac-trace: ") || line.starts_with("MP-90."),
                "{line:?}"
            );
            assert!(
                !line.contains(['\r', '\n', '\u{85}', '\u{2028}']),
                "{line:?}"
            );
        }

        // The umbrella is part of the pull request too, and the name of the phase goes into the
        // heading of the table. The parser does not let it hold a line break or a control
        // character, so no such line can be written.
        let p90 = "| P90 | Fixture phase | – | 0 |";
        assert!(UMBRELLA.contains(p90));
        for cell in [
            "A\r::error::x",
            "A\u{2028}::error",
            "A\u{85}::error",
            "A\t::error",
        ] {
            let hostile = UMBRELLA.replace(p90, &format!("| P90 | {cell} | – | 0 |"));
            let result = umbrella::parse(&hostile);
            assert!(
                matches!(result, Err(Error::Parse { .. })),
                "{cell:?}: {result:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_table_that_cannot_be_written_is_a_note() -> TestResult {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("closed"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let verdict = check(&umbrella::parse(UMBRELLA)?, None, &[], &mut Closed);
        assert!(verdict.passed());
        assert!(
            verdict.notes.iter().any(|note| note.contains("closed")),
            "{:?}",
            verdict.notes
        );
        Ok(())
    }

    #[test]
    fn printable_text_has_no_line_breaks_or_control_characters() {
        assert_eq!(printable("a/b.rs"), "a/b.rs");
        assert_eq!(
            printable("a\r\nb\tc\u{0}d\u{85}e\u{2028}f\u{2029}g"),
            "a??b?c?d?e?f?g"
        );
        assert_eq!(printable("ünï/ć.rs"), "ünï/ć.rs");
    }

    /// A git repository with the fixture umbrella, a file that tags `MP-90.1` and one that tags
    /// `MP-90.2`, on a branch called `branch`.
    fn repository(branch: &str) -> TestResult<tempfile::TempDir> {
        let dir = init_repo()?;
        let path = dir.path();
        std::fs::create_dir_all(path.join("docs").join("specs"))?;
        std::fs::write(path.join(umbrella::PATH), UMBRELLA)?;
        std::fs::create_dir_all(path.join("src"))?;
        std::fs::write(
            path.join("Cargo.toml"),
            "[package]
name = \"fixture\"
version = \"0.0.0\"
edition = \"2024\"

[lib]
path = \"src/lib.rs\"

[workspace]
",
        )?;
        std::fs::write(
            path.join("Cargo.lock"),
            "version = 4

[[package]]
name = \"fixture\"
version = \"0.0.0\"
",
        )?;
        std::fs::write(
            path.join("src").join("lib.rs"),
            "// AC: MP-90.1\n#[test]\nfn proves_the_first() {}\n",
        )?;
        commit(path, "chore: start")?;
        git(path, &["switch", "-q", "-c", branch])?;
        Ok(dir)
    }

    fn pull_request(head_ref: &str) -> CiEvent {
        CiEvent::PullRequest(crate::ci::PullRequestEvent {
            action: "synchronize".to_owned(),
            number: 1,
            title: "feat(xtask): a title (P90)".to_owned(),
            body: None,
            base_sha: "a".repeat(40),
            head_sha: "b".repeat(40),
            head_ref: head_ref.to_owned(),
            label: None,
        })
    }

    // AC: MP-00.5
    #[test]
    fn the_phase_comes_from_the_branch_or_from_the_pull_request() -> TestResult {
        let dir = repository("phase/P90-fixture")?;
        let path = dir.path();
        let verdict = run(path, None, &shared(), &mut Vec::new())?;
        assert_eq!(verdict.findings.len(), 1, "{:?}", verdict.findings);
        assert!(verdict.findings[0].message.contains("MP-90.2"));

        // The head branch of the pull request wins over the one checked out.
        let verdict = run(
            path,
            Some(&pull_request("fix/x")),
            &shared(),
            &mut Vec::new(),
        )?;
        assert!(verdict.passed(), "{:?}", verdict.findings);
        let on_phase = pull_request("phase/P90-fixture");
        assert!(!run(path, Some(&on_phase), &shared(), &mut Vec::new())?.passed());
        Ok(())
    }

    #[test]
    fn a_branch_without_a_phase_checks_only_the_tags() -> TestResult {
        for branch in ["fix/x", "spec/P90-x", "docs/x", "gate/x"] {
            let dir = repository(branch)?;
            let verdict = run(dir.path(), None, &shared(), &mut Vec::new())?;
            assert!(verdict.passed(), "{branch}: {:?}", verdict.findings);
        }
        let dir = repository("fix/x")?;
        std::fs::write(
            dir.path().join("src").join("lib.rs"),
            "mod more;\n// AC: MP-90.1\n#[test]\nfn proves_the_first() {}\n",
        )?;
        std::fs::write(
            dir.path().join("src").join("more.rs"),
            "// AC: MP-99.9\n#[test]\nfn unknown() {}\n",
        )?;
        let verdict = run(dir.path(), None, &shared(), &mut Vec::new())?;
        assert_eq!(verdict.findings.len(), 1, "{:?}", verdict.findings);
        Ok(())
    }

    #[test]
    fn a_detached_head_outside_a_pull_request_is_an_error() -> TestResult {
        let dir = repository("fix/x")?;
        git(dir.path(), &["switch", "-q", "--detach", "HEAD"])?;
        let result = run(dir.path(), None, &shared(), &mut Vec::new());
        assert!(
            matches!(&result, Err(Error::Missing { what }) if what.contains("--phase")),
            "{result:?}"
        );
        // The pull request says which branch it is from.
        assert!(
            run(
                dir.path(),
                Some(&pull_request("fix/x")),
                &shared(),
                &mut Vec::new()
            )?
            .passed()
        );
        Ok(())
    }

    #[test]
    fn tag_of_reads_only_tag_refs() {
        assert_eq!(tag_of(Some("refs/tags/v0.1.0-rc.1")), Some("v0.1.0-rc.1"));
        assert_eq!(tag_of(Some("refs/heads/main")), None);
        assert_eq!(tag_of(None), None);
        assert_eq!(tag_of(Some("refs/tags/")), None);
    }

    #[test]
    fn a_detached_head_at_a_tag_checks_without_a_phase() -> TestResult {
        let dir = repository("phase/P90-fixture")?;
        git(dir.path(), &["switch", "-q", "--detach", "HEAD"])?;
        let (branch, note) = branch_for(dir.path(), None, Some("refs/tags/v0.1.0"))?;
        assert_eq!(branch, BranchKind::Other("v0.1.0".to_owned()));
        assert_eq!(phase_of(&branch), None);
        assert_eq!(
            note.as_deref(),
            Some("the run is for the tag v0.1.0, which has no phase")
        );
        let result = branch_for(dir.path(), None, None);
        assert!(
            matches!(&result, Err(Error::Missing { what }) if what.contains("HEAD is detached")),
            "{result:?}"
        );
        Ok(())
    }
}
