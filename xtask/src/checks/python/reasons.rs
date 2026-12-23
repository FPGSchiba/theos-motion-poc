//! The rule that whoever silences ruff, a type checker or a test says why.
//!
//! - A suppression comment has ` - ` and a reason after it: `# noqa: F401 - re-exported`. Only
//!   comments that ruff and the type checkers act on count, so prose that mentions `noqa` and a
//!   directive that ruff rejects are left alone.
//! - A `skip`, `skipif` or `xfail` mark and a call of `pytest.skip` or `pytest.xfail` has a
//!   reason that is not `None` or an empty string. Any other expression is not judged.

use std::fs;
use std::path::Path;

use super::suppressions::suppressions;
use crate::python_source::ast::visitor::{Visitor, walk_expr};
use crate::python_source::ast::{Arguments, Expr};
use crate::python_source::{PythonSource, parse, python_files};
use crate::verdict::Finding;
use crate::{Error, Result};

/// Something of pytest that skips a test or expects it to fail.
struct Marker {
    /// Its full name.
    name: &'static str,
    /// Whether it is a mark, which works without a call too.
    is_mark: bool,
    /// Whether its first argument is the reason. For the others it is a condition.
    reason_first: bool,
}

/// Everything of pytest that needs a reason.
const MARKERS: [Marker; 5] = [
    Marker {
        name: "pytest.mark.skip",
        is_mark: true,
        reason_first: true,
    },
    Marker {
        name: "pytest.mark.skipif",
        is_mark: true,
        reason_first: false,
    },
    Marker {
        name: "pytest.mark.xfail",
        is_mark: true,
        reason_first: false,
    },
    Marker {
        name: "pytest.skip",
        is_mark: false,
        reason_first: true,
    },
    Marker {
        name: "pytest.xfail",
        is_mark: false,
        reason_first: true,
    },
];

/// The missing reasons in every Python file of the repository at `root`. A file that does not
/// parse is one finding.
///
/// # Errors
///
/// Fails when the files cannot be listed or read.
pub(super) fn findings(root: &Path) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    for path in python_files(root)? {
        let full = root.join(&path);
        let bytes = fs::read(&full).map_err(|source| Error::Io { path: full, source })?;
        match parse(&path, &bytes) {
            Ok(source) => findings.extend(in_source(&path, &source)),
            Err(finding) => findings.push(finding),
        }
    }
    Ok(findings)
}

/// The missing reasons in the file `path`, by line.
fn in_source(path: &str, source: &PythonSource) -> Vec<Finding> {
    let comments = source.comments().iter().flat_map(|comment| {
        suppressions(&comment.text)
            .into_iter()
            .filter(|suppression| !suppression.has_reason)
            .map(|suppression| {
                let message = format!(
                    "a `{}` comment without a reason: add ` - ` and the reason after it",
                    suppression.name
                );
                Finding::at(path, comment.line, message)
            })
    });
    let mut markers = MarkerVisitor {
        path,
        source,
        findings: comments.collect(),
    };
    markers.visit_body(source.body());
    let mut findings = markers.findings;
    findings.sort_by_key(|finding| finding.line);
    findings
}

/// Collects the uses of [`MARKERS`] that have no reason.
struct MarkerVisitor<'a> {
    path: &'a str,
    source: &'a PythonSource,
    findings: Vec<Finding>,
}

impl MarkerVisitor<'_> {
    fn marker(&self, expr: &Expr) -> Option<&'static Marker> {
        let name = self.source.pytest_name(expr)?;
        MARKERS.iter().find(|marker| marker.name == name)
    }

    fn report(&mut self, expr: &Expr, marker: &Marker) {
        let message = format!(
            "`{}` without a reason: give it a `reason` that is not empty",
            marker.name
        );
        let line = self.source.line_of(expr);
        self.findings.push(Finding::at(self.path, line, message));
    }
}

impl<'a> Visitor<'a> for MarkerVisitor<'_> {
    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr
            && let Some(marker) = self.marker(&call.func)
        {
            if !has_reason(marker, &call.arguments) {
                self.report(expr, marker);
            }
            self.visit_arguments(&call.arguments);
        } else if self.source.pytest_name(expr).is_some() {
            // A whole dotted name: its parts are not looked at, so `pytest.mark.skip.name` is
            // not a bare `pytest.mark.skip`.
            if let Some(marker) = self.marker(expr).filter(|marker| marker.is_mark) {
                self.report(expr, marker);
            }
        } else {
            walk_expr(self, expr);
        }
    }
}

/// Whether the call of `marker` with `arguments` gives a reason. `None` and an empty string are
/// none. Any other expression counts, and so does `**options`, which may hold it.
fn has_reason(marker: &Marker, arguments: &Arguments) -> bool {
    let positional = arguments.args.first().filter(|_| marker.reason_first);
    let reason = arguments
        .find_keyword("reason")
        .map(|keyword| &keyword.value)
        .or(positional);
    match reason {
        Some(Expr::NoneLiteral(_)) => false,
        Some(Expr::StringLiteral(text)) => !text.value.to_str().trim().is_empty(),
        Some(_) => true,
        None => arguments
            .keywords
            .iter()
            .any(|keyword| keyword.arg.is_none()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

    /// The findings in a file with this text.
    fn found(text: &str) -> TestResult<Vec<Finding>> {
        let source = parse("a.py", text.as_bytes()).map_err(|finding| format!("{finding:?}"))?;
        Ok(in_source("a.py", &source))
    }

    /// Asserts that `text` has findings at exactly these lines of `a.py`.
    fn assert_lines(text: &str, lines: &[u32]) -> TestResult {
        let found = found(text)?;
        let at: Vec<u32> = found.iter().filter_map(|finding| finding.line).collect();
        assert_eq!(at, lines, "{text:?}: {found:?}");
        assert!(found.iter().all(|f| f.file.as_deref() == Some("a.py")));
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn a_suppression_without_a_reason_is_a_finding() -> TestResult {
        for comment in [
            "# noqa",
            "#noqa",
            "# noqa: F401",
            "# noqa: F401, E501",
            "# noqa: F401 E501",
            "# noqa: F401 -",
            "# noqa: F401 -   ",
            "# noqa: F401 re-exported",
            "# noqa:, F401",
            "# noqa: F401F841",
            "# ruff: noqa: F401F841",
            "# noqa : F401",
            "# NOQA:F401",
            "# noqa for a good cause",
            "# ruff: noqa",
            "# ruff: noqa: F401",
            "#ruff:NOQA",
            "# flake8: noqa",
            "# ruff: ignore[F401]",
            "# ruff:ignore [unused-import]",
            "# ruff: disable[F401]",
            "# ruff: file-ignore[F401]",
            "# type: ignore",
            "#type:ignore",
            "# type: ignore[attr-defined]",
            "# type: ignore[x] stub is wrong",
            "# kept for the tests # noqa: F401",
        ] {
            assert_lines(&format!("x = 1\ny = 2  {comment}\n"), &[2])?;
            assert_lines(&format!("{comment}\nx = 1\n"), &[1])?;
        }
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn a_suppression_with_a_reason_is_none() -> TestResult {
        for comment in [
            "# noqa: F401 - re-exported",
            "# noqa: F401, E501 - re-exported",
            "# noqa: F401 - see issue #12",
            "# noqa: F401 - #12",
            "# ruff: noqa: F401 - re-exported",
            "# ruff: ignore[unused-import] - re-exported",
            "# ruff: disable[F401] - re-exported",
            "# type: ignore[x] - stub is wrong",
            "# type: ignore[x] - stub is wrong  # noqa: F401 - re-exported",
        ] {
            assert_lines(&format!("x = 1  {comment}\n"), &[])?;
        }
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn text_that_no_tool_acts_on_is_not_judged() -> TestResult {
        for line in [
            "s = \"# noqa\"",
            "x = 1  # see the noqa above",
            "x = 1  # noqa_marker",
            "x = 1  # noqa, noqa",
            "x = 1  # noqa: why",
            "x = 1  # noqa: f401",
            "x = 1  # noqa: F401x",
            "x = 1  # noqa: F401F",
            "x = 1  # noqa: F401F841x",
            "x = 1  # x ruff: noqa",
            "x = 1  # RUFF: noqa",
            "x = 1  # ruff: noqa: why",
            "x = 1  # ruff: ignore",
            "x = 1  # ruff: ignore[F401",
            "x = 1  # ruff: enable[F401]",
            "x = 1  # ruff: is fast",
            "x = 1  # type: ignored",
            "x = 1  # the type: ignore above",
            "x = 1  # type: int",
            "x = 1  # ü noqa",
        ] {
            assert_lines(&format!("{line}\n"), &[])?;
        }
        Ok(())
    }

    #[test]
    fn each_directive_of_a_comment_needs_its_own_reason() -> TestResult {
        assert_lines("x = 1  # type: ignore[x]  # noqa: F401\n", &[1, 1])?;
        assert_lines("x = 1  # type: ignore[x]  # noqa: F401 - why\n", &[1])?;
        assert_lines("x = 1  # type: ignore[x] - # noqa: F401 - why\n", &[1])?;
        let found = found("x = 1  # type: ignore[x] - why  # noqa: F401\n")?;
        assert_eq!(found.len(), 1);
        assert!(found[0].message.contains("`noqa`"), "{}", found[0].message);
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn a_skip_or_xfail_without_a_reason_is_a_finding() -> TestResult {
        for mark in [
            "skip",
            "skip()",
            "skip(\"\")",
            "skip(reason=\"\")",
            "skip(reason=\"  \")",
            "skip(reason=None)",
            "skipif(cond, reason=None)",
            "skipif(cond)",
            "skipif(cond, \"why\")",
            "skipif(cond, reason=\"\")",
            "xfail",
            "xfail()",
            "xfail(cond)",
            "xfail(strict=True)",
        ] {
            let def = "def test_a():\n    pass\n";
            for text in [
                format!("import pytest\n@pytest.mark.{mark}\n{def}"),
                format!("import pytest as pt\n@pt.mark.{mark}\n{def}"),
                format!("from pytest import mark\n@mark.{mark}\n{def}"),
                format!("from pytest import mark as m\n@m.{mark}\n{def}"),
                format!("import pytest\npytestmark = [pytest.mark.{mark}]\n"),
                format!("import pytest\nP = [pytest.param(1, marks=pytest.mark.{mark})]\n"),
            ] {
                assert_lines(&text, &[2])?;
            }
        }
        for call in [
            "skip()",
            "skip(\"\")",
            "skip(reason=\"\")",
            "skip(None)",
            "xfail(\" \")",
        ] {
            assert_lines(&format!("import pytest\n\npytest.{call}\n"), &[3])?;
            assert_lines(
                &format!("from pytest import skip, xfail\ndef f():\n    {call}\n"),
                &[3],
            )?;
        }
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn a_skip_or_xfail_with_a_reason_or_one_that_is_not_a_literal_is_none() -> TestResult {
        for expression in [
            "pytest.mark.skip(\"why\")",
            "pytest.mark.skip(reason=\"why\")",
            "pytest.mark.skipif(cond, reason=\"why\")",
            "pytest.mark.skipif(cond, reason=WHY)",
            "pytest.mark.skipif(cond, **options)",
            "pytest.mark.xfail(reason=\"why\")",
            "pytest.mark.xfail(reason=f\"{x}\")",
            "pytest.skip(\"why\")",
            "pytest.skip(reason=\"why\", allow_module_level=True)",
            "pytest.skip(why)",
            "pytest.skip(*why)",
            "pytest.xfail(\"why\")",
            // Not a skip.
            "pytest.skip.Exception",
            "pytest.raises(pytest.skip.Exception)",
            "pytest.mark.slow",
            "pytest.mark",
            "other.mark.skip",
            "skip()",
        ] {
            assert_lines(&format!("import pytest\nx = {expression}\n"), &[])?;
        }
        Ok(())
    }

    #[test]
    fn a_skip_inside_the_arguments_of_another_is_found() -> TestResult {
        assert_lines(
            "import pytest\npytest.mark.skipif(\n    pytest.skip(),\n    reason=\"why\",\n)\n",
            &[3],
        )
    }

    // AC: MP-00.7
    #[test]
    fn every_python_file_is_read_and_one_that_does_not_parse_is_one_finding() -> TestResult {
        let dir = tempfile::tempdir()?;
        for (path, text) in [
            ("pkg/a.pyi", "import os  # noqa\n"),
            ("broken.py", "x = 1\ndef secret(:  # noqa\n"),
            ("reference/a.py", "import os  # noqa\n"),
            ("tests/fixtures/a.py", "import os  # noqa\n"),
            ("a.txt", "# noqa\n"),
        ] {
            let full = dir.path().join(path);
            fs::create_dir_all(full.parent().ok_or("no parent")?)?;
            fs::write(full, text)?;
        }
        let found: Vec<_> = findings(dir.path())?
            .into_iter()
            .map(|finding| (finding.file.unwrap_or_default(), finding.line))
            .collect();
        assert_eq!(
            found,
            [
                ("broken.py".to_owned(), Some(2)),
                ("pkg/a.pyi".to_owned(), Some(1))
            ]
        );
        Ok(())
    }

    // AC: MP-00.7
    #[test]
    fn findings_come_by_line_and_never_repeat_the_source() -> TestResult {
        let text = "import pytest\n@pytest.mark.skipif(SECRET)\ndef test_a():  # noqa: SECRET1\n    \
                    pytest.skip()\n";
        assert_lines(text, &[2, 3, 4])?;
        for finding in found(text)? {
            assert!(!finding.message.contains("SECRET"), "{}", finding.message);
        }
        Ok(())
    }
}
