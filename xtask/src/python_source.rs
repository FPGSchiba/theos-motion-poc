//! The one place that reads Python files: their comments, their syntax tree and what their names
//! mean in `pytest`.
//!
//! The parser of ruff does the reading; nothing here lexes Python. Apart from the syntax tree
//! ([`ast`]), no type of ruff leaves this module.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub use ruff_python_ast as ast;
use ruff_python_ast::name::UnqualifiedName;
use ruff_python_ast::statement_visitor::{StatementVisitor, walk_stmt};
use ruff_python_ast::token::TokenKind;
use ruff_python_ast::{Expr, ModModule, Stmt, Suite};
use ruff_python_parser::{Parsed, parse_module};
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextSize};

use crate::files::{extension, is_fixture, is_outside, repo_files};
use crate::verdict::Finding;
use crate::{Error, Result};

/// The module whose names [`PythonSource::pytest_name`] knows.
const PYTEST: &str = "pytest";

/// A Python file that parses.
#[derive(Debug)]
pub struct PythonSource {
    body: Suite,
    comments: Vec<Comment>,
    lines: LineIndex,
    /// The names the file's imports bind to `pytest` or to something in it, each with what it
    /// means: `pt` to `pytest`, `m` to `pytest.mark`.
    names: BTreeMap<String, String>,
}

/// A `#` comment.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Comment {
    /// The line, counting from 1.
    pub line: u32,
    /// The comment from its `#` to the end of the line, without the line ending.
    pub text: String,
    /// Whether only whitespace precedes the comment on its line.
    pub own_line: bool,
}

/// The Python files the gate reads: every `.py` and `.pyi` file that is neither outside the
/// checks nor a fixture.
///
/// # Errors
///
/// Fails when the files of the repository cannot be listed.
pub fn python_files(root: &Path) -> Result<Vec<String>> {
    let mut files = repo_files(root)?;
    files.retain(|path| {
        matches!(extension(path), Some("py" | "pyi")) && !is_outside(path) && !is_fixture(path)
    });
    Ok(files)
}

/// What [`parse`] makes of a file: the file, or the finding that says why it cannot be read.
pub type ParseResult = std::result::Result<PythonSource, Finding>;

/// Every file of [`python_files`], by its path, as [`parse`] reads it.
///
/// # Errors
///
/// Fails when the files cannot be listed or read.
pub fn sources(root: &Path) -> Result<Vec<(String, ParseResult)>> {
    python_files(root)?
        .into_iter()
        .map(|path| {
            let full = root.join(&path);
            let bytes = fs::read(&full).map_err(|source| Error::Io { path: full, source })?;
            let source = parse(&path, &bytes);
            Ok((path, source))
        })
        .collect()
}

/// Reads `bytes` as the Python file `path`.
///
/// # Errors
///
/// A file that is not UTF-8 or does not parse is a finding at the line of the first error. Its
/// message never quotes the text.
pub fn parse(path: &str, bytes: &[u8]) -> ParseResult {
    let text = std::str::from_utf8(bytes).map_err(|error| {
        let line = lines_in(&bytes[..error.valid_up_to()]);
        Finding::at(path, line, "this file is not UTF-8")
    })?;
    let lines = LineIndex::from_source_text(text);
    let parsed = parse_module(text).map_err(|error| {
        let line = line_at(&lines, error.location.start());
        Finding::at(path, line, "this file does not parse as Python")
    })?;
    let mut names = PytestNames::default();
    names.visit_body(parsed.suite());
    Ok(PythonSource {
        comments: comments(text, &parsed, &lines),
        body: parsed.into_syntax().body,
        lines,
        names: names.0,
    })
}

impl PythonSource {
    /// The comments, in order. A `#` in a string is none.
    #[must_use]
    pub fn comments(&self) -> &[Comment] {
        &self.comments
    }

    /// The statements at the top level of the file.
    #[must_use]
    pub fn body(&self) -> &[Stmt] {
        &self.body
    }

    /// The line of the first character of `node`, counting from 1. A decorated function or class
    /// starts at its first decorator.
    #[must_use]
    pub fn line_of(&self, node: impl Ranged) -> u32 {
        line_at(&self.lines, node.start())
    }

    /// The full name, such as `pytest.mark.skip`, of an expression that means `pytest` or
    /// something in it through the file's own imports. Anything but a dotted name is `None`; for
    /// a call, ask for its function.
    ///
    /// Scopes are not told apart: an import inside a function counts for the whole file. The
    /// names of `from pytest import *` are not resolved.
    #[must_use]
    pub fn pytest_name(&self, expr: &Expr) -> Option<String> {
        let name = UnqualifiedName::from_expr(expr)?;
        let (first, rest) = name.segments().split_first()?;
        let start = self.names.get(*first)?;
        Some(
            rest.iter()
                .fold(start.clone(), |full, segment| format!("{full}.{segment}")),
        )
    }
}

/// The comments of `text`, which parsed to `parsed`.
fn comments(text: &str, parsed: &Parsed<ModModule>, lines: &LineIndex) -> Vec<Comment> {
    parsed
        .tokens()
        .iter()
        .filter(|token| token.kind() == TokenKind::Comment)
        .map(|token| {
            let line = lines.line_index(token.start());
            let before = &text[lines.line_start(line, text).to_usize()..token.start().to_usize()];
            Comment {
                line: line_at(lines, token.start()),
                text: text[token.range()].to_owned(),
                own_line: before.trim_start_matches('\u{feff}').trim().is_empty(),
            }
        })
        .collect()
}

/// The line of the byte `offset`, counting from 1.
fn line_at(lines: &LineIndex, offset: TextSize) -> u32 {
    u32::try_from(lines.line_index(offset).get()).unwrap_or(u32::MAX)
}

/// The number of the last line of `bytes`, the readable start of a file that is not UTF-8.
fn lines_in(bytes: &[u8]) -> u32 {
    let lines = LineIndex::from_source_text(&String::from_utf8_lossy(bytes));
    u32::try_from(lines.line_count()).unwrap_or(u32::MAX)
}

/// Collects what [`PythonSource::names`] holds from the imports at any depth.
#[derive(Default)]
struct PytestNames(BTreeMap<String, String>);

impl StatementVisitor<'_> for PytestNames {
    fn visit_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Import(import) => {
                for alias in &import.names {
                    if alias.name.as_str() == PYTEST {
                        let bound = alias.asname.as_ref().unwrap_or(&alias.name);
                        self.0.insert(bound.to_string(), PYTEST.to_owned());
                    }
                }
            }
            Stmt::ImportFrom(import) => {
                let module = import.module.as_ref().map(ast::Identifier::as_str);
                if import.level == 0 && module == Some(PYTEST) {
                    for alias in &import.names {
                        let bound = alias.asname.as_ref().unwrap_or(&alias.name);
                        let full = format!("{PYTEST}.{}", alias.name);
                        self.0.insert(bound.to_string(), full);
                    }
                }
            }
            _ => walk_stmt(self, stmt),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

    fn source(text: &str) -> TestResult<PythonSource> {
        parse("a.py", text.as_bytes()).map_err(|finding| format!("{finding:?}").into())
    }

    fn comment(line: u32, text: &str, own_line: bool) -> Comment {
        Comment {
            line,
            text: text.to_owned(),
            own_line,
        }
    }

    /// The `pytest` name of the expression statement that ends `text`.
    fn name_of_last(text: &str) -> TestResult<Option<String>> {
        let source = source(text)?;
        let Some(Stmt::Expr(last)) = source.body().last() else {
            return Err(format!("no expression at the end of {text:?}").into());
        };
        Ok(source.pytest_name(&last.value))
    }

    #[test]
    fn comments_know_their_line_and_whether_they_stand_alone() -> TestResult {
        let text = "# first\nx = 1  # noqa: F401 - why\ndef f():\n    # inner\n    return (\n        \
                    # in brackets\n        x\n    )\n# last";
        assert_eq!(
            source(text)?.comments(),
            [
                comment(1, "# first", true),
                comment(2, "# noqa: F401 - why", false),
                comment(4, "# inner", true),
                comment(6, "# in brackets", true),
                comment(9, "# last", true),
            ]
        );
        Ok(())
    }

    #[test]
    fn a_hash_in_a_string_is_no_comment() -> TestResult {
        for text in [
            "x = \"# noqa\"\n",
            "x = \"\"\"\n# noqa\n\"\"\"\n",
            "def f():\n    '''Doc.\n\n    # AC: MP-00.1\n    '''\n",
            "x = f\"# {1} # noqa\"\n",
        ] {
            let text = format!("{text}# real\n");
            let source = source(&text)?;
            let found: Vec<&str> = source.comments().iter().map(|c| c.text.as_str()).collect();
            assert_eq!(found, ["# real"], "{text:?}");
        }
        Ok(())
    }

    #[test]
    fn lines_are_right_with_any_line_end_a_byte_order_mark_and_non_ascii_text() -> TestResult {
        let lf = "# ü €\nx = \"é\"  # trailing 🦀\n\n# alone\ny = 2\n";
        for text in [
            lf.to_owned(),
            lf.replace('\n', "\r\n"),
            lf.replace('\n', "\r"),
            format!("\u{feff}{lf}"),
            format!("\u{feff}{}", lf.replace('\n', "\r\n")),
        ] {
            let source = source(&text)?;
            assert_eq!(
                source.comments(),
                [
                    comment(1, "# ü €", true),
                    comment(2, "# trailing 🦀", false),
                    comment(4, "# alone", true),
                ],
                "{text:?}"
            );
            let lines: Vec<u32> = source.body().iter().map(|s| source.line_of(s)).collect();
            assert_eq!(lines, [2, 5], "{text:?}");
        }
        Ok(())
    }

    #[test]
    fn a_decorated_function_starts_at_its_first_decorator() -> TestResult {
        let source = source("\n@a\n@b\ndef f():\n    pass\n")?;
        let [Stmt::FunctionDef(function)] = source.body() else {
            return Err("no function".into());
        };
        assert_eq!(source.line_of(function), 2);
        assert_eq!(source.line_of(&function.name), 4);
        Ok(())
    }

    #[test]
    fn a_file_that_does_not_parse_is_a_finding_without_its_text() {
        let found = parse("pkg/a.py", b"x = 1\r\n\r\ndef secret(:\r\n    pass\r\n").err();
        assert_eq!(
            found,
            Some(Finding::at(
                "pkg/a.py",
                3,
                "this file does not parse as Python"
            ))
        );
    }

    #[test]
    fn a_file_that_is_not_utf8_is_a_finding_at_the_line_of_the_bad_byte() {
        let found = parse("pkg/a.py", b"x = 1\n# ok\ny = \"secret \xff\"\nz = 1\n").err();
        assert_eq!(
            found,
            Some(Finding::at("pkg/a.py", 3, "this file is not UTF-8"))
        );
    }

    #[test]
    fn a_stub_file_parses() -> TestResult {
        let stub = b"def f(x: int) -> str: ...  # stub\n";
        let source = parse("a.pyi", stub).map_err(|finding| format!("{finding:?}"))?;
        assert_eq!(source.body().len(), 1);
        assert_eq!(source.comments(), [comment(1, "# stub", false)]);
        Ok(())
    }

    #[test]
    fn a_pytest_name_is_resolved_through_the_imports() -> TestResult {
        for (text, name) in [
            ("import pytest\npytest", "pytest"),
            ("import pytest\npytest.mark.skip", "pytest.mark.skip"),
            ("import os, pytest\npytest.skip", "pytest.skip"),
            ("import pytest as pt\npt.mark.xfail", "pytest.mark.xfail"),
            ("from pytest import mark\nmark.skipif", "pytest.mark.skipif"),
            ("from pytest import mark as m\nm.skip", "pytest.mark.skip"),
            ("from pytest import skip\nskip", "pytest.skip"),
            (
                "def f():\n    if x:\n        import pytest as pt\npt.skip",
                "pytest.skip",
            ),
            (
                "class A:\n    def f(self):\n        from pytest import xfail\nxfail",
                "pytest.xfail",
            ),
        ] {
            assert_eq!(name_of_last(text)?.as_deref(), Some(name), "{text:?}");
        }
        Ok(())
    }

    #[test]
    fn other_expressions_have_no_pytest_name() -> TestResult {
        for text in [
            "import pytest\nother.mark.skip",
            "import pytest\nother.pytest.skip",
            "import pytest as pt\npytest.skip",
            "from pytest import mark as m\nmark.skip",
            "from other import mark\nmark.skip",
            "from .pytest import mark\nmark.skip",
            "from . import pytest\npytest.skip",
            "import pytest_asyncio\npytest_asyncio.fixture",
            "pytest.mark.skip",
            "import pytest\npytest.skip()",
            "import pytest\npytest.param(1).skip",
            "import pytest\n\"pytest.skip\"",
        ] {
            assert_eq!(name_of_last(text)?, None, "{text:?}");
        }
        Ok(())
    }

    #[test]
    fn python_files_leaves_out_other_files_old_probes_and_fixtures() -> TestResult {
        let dir = tempfile::tempdir()?;
        for relative in [
            "a.py",
            "pkg/b.pyi",
            "pkg/c.pyc",
            "pkg/py",
            "README.md",
            "reference/a.py",
            "tests/fixtures/a.py",
            "tests/test_a.py",
            "xtask/tests/fixtures/x/a.py",
        ] {
            let path = dir.path().join(relative);
            fs::create_dir_all(path.parent().ok_or("no parent")?)?;
            fs::write(path, "")?;
        }
        assert_eq!(
            python_files(dir.path())?,
            ["a.py", "pkg/b.pyi", "tests/test_a.py"]
        );
        Ok(())
    }
}
