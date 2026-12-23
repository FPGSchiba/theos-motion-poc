//! Tags in Python sources: a `# AC: <id>` comment above a test.
//!
//! A test is a function `test_*` at the top level of a file `test_*.py` or `*_test.py` under
//! `tests/`, the folder pytest runs, but in no folder `fixtures`, which pytest skips, or a method
//! `test_*` of a class `Test*` there (or of such a class inside another). Its tags are in the run of `#` comments, each alone on its line, that
//! ends on the line above the test or its first decorator, as for Rust. A test counts as proof
//! unless it is switched off:
//!
//! - it or a class around it is decorated with the mark `skip`, `skipif`, `xfail` or `needs`, or
//!   the `pytestmark` of the class or the file holds one. A mark or a list of marks that the file
//!   gives a name of its own (`slow = pytest.mark.skip(…)`) is known by that name too;
//! - `pytest.skip(…)`, `pytest.xfail(…)` or `pytest.importorskip(…)` is a statement, or the value
//!   of an assignment, directly in the body of the test, the class or the file. Inside an `if` it
//!   leaves the test counting, because some runs go on.
//!
//! A mark on a single parameter set of a test does not switch the test off.

use std::collections::{BTreeMap, BTreeSet};

use super::{Tag, TagLine, Test, resolve};
use crate::python_source::PythonSource;
use crate::python_source::ast::{Decorator, Expr, Stmt};
use crate::verdict::Finding;

/// The marks that may keep a test from running or passing.
const SWITCHING_OFF: [&str; 4] = [
    "pytest.mark.skip",
    "pytest.mark.skipif",
    "pytest.mark.xfail",
    "pytest.mark.needs",
];

/// The functions that may end a test, or the import of its file, without a pass.
const STOPPING: [&str; 3] = ["pytest.skip", "pytest.xfail", "pytest.importorskip"];

/// The variable whose marks pytest gives to every test of a file or a class.
const PYTESTMARK: &str = "pytestmark";

/// The folder whose tests pytest runs: `testpaths` in `pyproject.toml`.
const TESTS_FOLDER: &str = "tests";

/// The folder pytest skips at any depth: `norecursedirs` in `pyproject.toml`.
const SKIPPED_FOLDER: &str = "fixtures";

/// Why a tag of a test file is dangling.
const NO_TEST: &str = "no test follows: a tag must be in the run of `#` comment lines, each alone \
on its line, that ends directly above a test or its first decorator, and a test is a function \
`test_*` at the top level or in a class `Test*`";

/// Why every tag of any other file is dangling.
const NO_TEST_FILE: &str = "pytest runs only the tests under `tests/`, in files \
named `test_*.py` or `*_test.py`, and skips every folder `fixtures`";

/// Finds the tags in the Python file `source`, whose repo-relative path is `path`.
///
/// A comment that starts like a tag and is not one, and a tag that is not directly above a test,
/// are findings. A tag above a test that is switched off is a [`Tag`] that does not count.
#[must_use]
pub fn scan(path: &str, source: &PythonSource) -> (Vec<Tag>, Vec<Finding>) {
    let lines: Vec<TagLine<'_>> = source
        .comments()
        .iter()
        .map(|comment| TagLine {
            line: comment.line,
            text: &comment.text,
            alone: comment.own_line,
        })
        .collect();
    let (tests, why) = if is_test_file(path) {
        (tests(source), NO_TEST)
    } else {
        (BTreeMap::new(), NO_TEST_FILE)
    };
    resolve(path, "#", &lines, &tests, why)
}

/// Whether pytest looks for tests in the file `path`: its folder and its name say so.
fn is_test_file(path: &str) -> bool {
    let Some((folder, name)) = path.rsplit_once('/') else {
        return false;
    };
    folder.split('/').next() == Some(TESTS_FOLDER)
        && !folder.split('/').any(|part| part == SKIPPED_FOLDER)
        && name
            .strip_suffix(".py")
            .is_some_and(|stem| stem.starts_with("test_") || stem.ends_with("_test"))
}

/// The tests of `source`, by the line of the `def` or of the first decorator.
fn tests(source: &PythonSource) -> BTreeMap<u32, Test> {
    let mut finder = TestFinder {
        source,
        named_marks: BTreeSet::new(),
        tests: BTreeMap::new(),
    };
    // In order, so that a list may hold a mark that was named before it.
    for (name, value) in source.body().iter().filter_map(assignment) {
        if finder.holds_switching_off(value) {
            finder.named_marks.insert(name);
        }
    }
    finder.visit(source.body(), false);
    finder.tests
}

/// Collects the tests of a file.
struct TestFinder<'a> {
    source: &'a PythonSource,
    /// The names that the file gives to marks that switch a test off, and to lists with one.
    named_marks: BTreeSet<&'a str>,
    tests: BTreeMap<u32, Test>,
}

impl<'a> TestFinder<'a> {
    /// Collects the tests in `body`, that of the file or of a test class; `switched_off` says
    /// whether something around it switches them off.
    fn visit(&mut self, body: &'a [Stmt], switched_off: bool) {
        let switched_off = switched_off
            || self.stops(body)
            || body
                .iter()
                .filter_map(assignment)
                .any(|(name, value)| name == PYTESTMARK && self.holds_switching_off(value));
        for stmt in body {
            match stmt {
                Stmt::FunctionDef(function) if function.name.starts_with("test_") => {
                    let test = Test {
                        name: function.name.to_string(),
                        counts: !(switched_off
                            || self.is_decorated_off(&function.decorator_list)
                            || self.stops(&function.body)),
                    };
                    self.tests.insert(self.source.line_of(function), test);
                }
                Stmt::ClassDef(class) if class.name.starts_with("Test") => {
                    let off = switched_off || self.is_decorated_off(&class.decorator_list);
                    self.visit(&class.body, off);
                }
                _ => {}
            }
        }
    }

    fn is_decorated_off(&self, decorators: &[Decorator]) -> bool {
        decorators
            .iter()
            .any(|decorator| self.is_switching_off(&decorator.expression))
    }

    /// Whether the value of a `pytestmark`, a mark or a list of marks, holds one that switches
    /// off.
    fn holds_switching_off(&self, value: &Expr) -> bool {
        match value {
            Expr::List(list) => list.elts.iter().any(|mark| self.is_switching_off(mark)),
            mark => self.is_switching_off(mark),
        }
    }

    /// Whether `mark` is one of [`SWITCHING_OFF`] or a name the file gives one, called or not.
    fn is_switching_off(&self, mark: &Expr) -> bool {
        let function = match mark {
            Expr::Call(call) => &call.func,
            other => other,
        };
        let is_named = matches!(function, Expr::Name(name)
            if self.named_marks.contains(name.id.as_str()));
        is_named
            || self
                .source
                .pytest_name(function)
                .is_some_and(|name| SWITCHING_OFF.contains(&name.as_str()))
    }

    /// Whether a call of one of [`STOPPING`] is a statement, or the value of an assignment,
    /// directly in `body`.
    fn stops(&self, body: &[Stmt]) -> bool {
        body.iter().any(|stmt| {
            let value = match stmt {
                Stmt::Expr(statement) => Some(&statement.value),
                Stmt::Assign(assign) => Some(&assign.value),
                Stmt::AnnAssign(assign) => assign.value.as_ref(),
                _ => None,
            };
            let Some(Expr::Call(call)) = value.map(|value| &**value) else {
                return false;
            };
            self.source
                .pytest_name(&call.func)
                .is_some_and(|name| STOPPING.contains(&name.as_str()))
        })
    }
}

/// The name and the value of an assignment to one name: `x = …`, `x: … = …` or `x += …`.
fn assignment(stmt: &Stmt) -> Option<(&str, &Expr)> {
    let (target, value) = match stmt {
        Stmt::Assign(assign) => match assign.targets.as_slice() {
            [target] => (target, &assign.value),
            _ => return None,
        },
        Stmt::AnnAssign(assign) => (&*assign.target, assign.value.as_ref()?),
        Stmt::AugAssign(assign) => (&*assign.target, &assign.value),
        _ => return None,
    };
    match target {
        Expr::Name(name) => Some((name.id.as_str(), value)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::python_source::parse;

    type TestResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

    fn scan_file(path: &str, text: &str) -> TestResult<(Vec<Tag>, Vec<Finding>)> {
        let source = parse(path, text.as_bytes()).map_err(|finding| format!("{finding:?}"))?;
        Ok(scan(path, &source))
    }

    /// The tag of a test file that has exactly one tag and no finding.
    fn only_tag(text: &str) -> TestResult<Tag> {
        let (mut tags, findings) = scan_file("tests/test_a.py", text)?;
        assert!(findings.is_empty(), "{text:?}: {findings:?}");
        assert_eq!(tags.len(), 1, "{text:?}: {tags:?}");
        Ok(tags.remove(0))
    }

    /// Asserts that `text` has one finding, at `line`, and no tag; returns its message.
    fn only_finding(path: &str, text: &str, line: u32) -> TestResult<String> {
        let (tags, mut findings) = scan_file(path, text)?;
        assert!(tags.is_empty(), "{path} {text:?}: {tags:?}");
        assert_eq!(findings.len(), 1, "{path} {text:?}: {findings:?}");
        let finding = findings.remove(0);
        assert_eq!(finding.file.as_deref(), Some(path));
        assert_eq!(finding.line, Some(line), "{text:?}");
        Ok(finding.message)
    }

    // AC: MP-00.5
    #[test]
    fn a_tag_directly_above_a_test_counts() -> TestResult {
        for (text, line) in [
            ("# AC: MP-00.1\ndef test_x():\n    pass\n", 1),
            ("# AC: MP-00.1\nasync def test_x():\n    pass\n", 1),
            (
                "import a\n\n# AC: MP-00.1\n@a.b\n@a.c(\n    1,\n)\ndef test_x():\n    pass\n",
                3,
            ),
            (
                "class TestA:\n    # AC: MP-00.1\n    def test_x(self):\n        pass\n",
                2,
            ),
            (
                "class TestA:\n    class TestB:\n        # AC: MP-00.1\n        \
                 def test_x(self):\n            pass\n",
                3,
            ),
            (
                "# AC: MP-00.1\n# an explanation\ndef test_x():\n    pass\n",
                1,
            ),
            (
                "# an explanation\n# AC: MP-00.1\ndef test_x():\n    pass\n",
                2,
            ),
        ] {
            for text in [
                text.to_owned(),
                text.replace('\n', "\r\n"),
                format!("\u{feff}{text}"),
            ] {
                assert_eq!(
                    only_tag(&text)?,
                    Tag {
                        file: "tests/test_a.py".to_owned(),
                        line,
                        ids: vec!["MP-00.1".to_owned()],
                        test: Some("test_x".to_owned()),
                        counts: true,
                    },
                    "{text:?}"
                );
            }
        }
        Ok(())
    }

    // AC: MP-00.5
    #[test]
    fn a_test_may_have_several_ids_and_several_tags() -> TestResult {
        let text = "# AC: MP-00.1, MP-00.2\n# AC: MP-00.3\ndef test_x():\n    pass\n";
        let (tags, findings) = scan_file("tests/a_test.py", text)?;
        assert!(findings.is_empty(), "{findings:?}");
        let ids: Vec<&[String]> = tags.iter().map(|tag| tag.ids.as_slice()).collect();
        assert_eq!(ids, [&["MP-00.1", "MP-00.2"][..], &["MP-00.3"]]);
        Ok(())
    }

    // AC: MP-00.5
    #[test]
    fn a_tag_that_is_not_directly_above_a_test_is_a_finding() -> TestResult {
        for (text, line) in [
            ("# AC: MP-00.1\n\ndef test_x():\n    pass\n", 1),
            ("# AC: MP-00.1\ndef helper():\n    pass\n", 1),
            ("# AC: MP-00.1\ndef testing():\n    pass\n", 1),
            (
                "# AC: MP-00.1\nclass TestA:\n    def test_x(self):\n        pass\n",
                1,
            ),
            (
                "def test_x():\n    # AC: MP-00.1\n    def test_y():\n        pass\n",
                2,
            ),
            (
                "class Cases:\n    # AC: MP-00.1\n    def test_x(self):\n        pass\n",
                2,
            ),
            (
                "class Cases:\n    class TestA:\n        # AC: MP-00.1\n        \
                 def test_x(self):\n            pass\n",
                3,
            ),
            ("@a\n# AC: MP-00.1\ndef test_x():\n    pass\n", 2),
            ("def test_x():  # AC: MP-00.1\n    pass\n", 1),
            ("x = 1  # AC: MP-00.1\ndef test_x():\n    pass\n", 1),
            ("def test_x():\n    pass\n# AC: MP-00.1\n", 3),
        ] {
            let message = only_finding("tests/test_a.py", text, line)?;
            assert!(message.contains("no test follows"), "{message}");
            assert!(!message.contains("  "), "{message}");
        }
        Ok(())
    }

    // AC: MP-00.5
    #[test]
    fn only_the_files_pytest_collects_have_tests() -> TestResult {
        let text = "# AC: MP-00.1\ndef test_x():\n    pass\n";
        for path in [
            "tests/test_a.py",
            "tests/test_.py",
            "tests/unit/a_test.py",
            "tests/fixtures_of_x/test_a.py",
            "tests/test_fixtures.py",
        ] {
            let (tags, findings) = scan_file(path, text)?;
            assert_eq!((tags.len(), findings.len()), (1, 0), "{path}");
        }
        for path in [
            "helpers.py",
            "tests/helpers.py",
            "tests/conftest.py",
            "test_x/helpers.py",
            "test_a.py",
            "tools/test_a.py",
            "tools/tests/test_a.py",
            "tests_old/test_a.py",
            "tests/testing.py",
            "tests/latest.py",
            "tests/test_a.pyi",
            "tests/fixtures/test_a.py",
            "tests/unit/fixtures/test_a.py",
            "tests/fixtures/x/test_a.py",
        ] {
            let message = only_finding(path, text, 1)?;
            assert!(message.contains("`tests/`"), "{message}");
            assert!(message.contains("`test_*.py`"), "{message}");
        }
        Ok(())
    }

    #[test]
    fn the_tests_folder_and_the_skipped_folder_are_those_of_pytest() -> TestResult {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pyproject.toml");
        let project: toml::Table = std::fs::read_to_string(path)?.parse()?;
        let options = &project["tool"]["pytest"]["ini_options"];
        assert_eq!(options["testpaths"], toml::Value::from(vec![TESTS_FOLDER]));
        assert_eq!(
            options["norecursedirs"],
            toml::Value::from(vec![SKIPPED_FOLDER])
        );
        Ok(())
    }

    // AC: MP-00.5
    #[test]
    fn a_malformed_tag_is_a_finding() -> TestResult {
        for line in [
            "#AC: MP-00.1",
            "# AC:MP-00.1",
            "# AC - MP-00.1",
            "#  AC: MP-00.1",
            "# AC: MP-00.1,MP-00.2",
            "# AC: secret words",
            "# AC:",
        ] {
            let text = format!("{line}\ndef test_x():\n    pass\n");
            for path in ["tests/test_a.py", "helpers.py"] {
                let message = only_finding(path, &text, 1)?;
                assert!(message.contains("`# AC: <id>`"), "{message}");
                assert!(!message.contains("//"), "{message}");
                assert!(!message.contains("secret"), "{message}");
            }
        }
        Ok(())
    }

    // AC: MP-00.5
    #[test]
    fn strings_and_other_comments_are_no_tags() -> TestResult {
        for text in [
            "x = \"\"\"\n# AC: MP-00.1\n#AC: broken\n\"\"\"\ndef test_x():\n    pass\n",
            "def test_x():\n    '''\n    # AC: MP-00.1\n    '''\n",
            "# ACs are criteria\n# the AC: MP-00.1 tag\nx = 1\n",
        ] {
            let (tags, findings) = scan_file("tests/test_a.py", text)?;
            assert!(tags.is_empty() && findings.is_empty(), "{text:?}");
        }
        Ok(())
    }

    /// The marks that switch a test off, each as an import and an expression.
    const MARKS: [(&str, &str); 8] = [
        ("import pytest", "pytest.mark.skip"),
        ("import pytest", "pytest.mark.skip(reason=\"why\")"),
        ("import pytest", "pytest.mark.skipif(x, reason=\"why\")"),
        ("import pytest", "pytest.mark.xfail(reason=\"why\")"),
        ("import pytest", "pytest.mark.needs(\"gpu\")"),
        ("import pytest as pt", "pt.mark.needs(\"gpu\")"),
        ("from pytest import mark", "mark.skipif(x, reason=\"why\")"),
        ("from pytest import mark as m", "m.xfail"),
    ];

    /// The places of a mark that decide about `test_x`; `MARK` stands for the mark.
    const PLACES: [&str; 13] = [
        "# AC: MP-00.1\n@MARK\ndef test_x():\n    pass\n",
        "# AC: MP-00.1\n@other\n@MARK\nasync def test_x():\n    pass\n",
        "@MARK\nclass TestA:\n    # AC: MP-00.1\n    def test_x(self):\n        pass\n",
        "@MARK\n\
         class TestA:\n    class TestB:\n        # AC: MP-00.1\n        \
         def test_x(self):\n            pass\n",
        "class TestA:\n    pytestmark = MARK\n\
         \n    # AC: MP-00.1\n    def test_x(self):\n        pass\n",
        "pytestmark = MARK\n\n# AC: MP-00.1\ndef test_x():\n    pass\n",
        "pytestmark = [other, MARK]\n\n# AC: MP-00.1\ndef test_x():\n    pass\n",
        "pytestmark: list = [MARK]\n\n# AC: MP-00.1\ndef test_x():\n    pass\n",
        "pytestmark = []\npytestmark += [MARK]\n\n# AC: MP-00.1\ndef test_x():\n    pass\n",
        "# AC: MP-00.1\ndef test_x():\n    pass\n\n\npytestmark = MARK\n",
        "slow = MARK\n\n\n# AC: MP-00.1\n@slow\ndef test_x():\n    pass\n",
        "marks = [other, MARK]\npytestmark = marks\n\n# AC: MP-00.1\ndef test_x():\n    pass\n",
        "slow = MARK\nmarks = [slow]\npytestmark = marks\n\n\
         # AC: MP-00.1\ndef test_x():\n    pass\n",
    ];

    // AC: MP-00.5
    #[test]
    fn a_test_that_a_mark_switches_off_does_not_count() -> TestResult {
        for (import, mark) in MARKS {
            for place in PLACES {
                let text = format!("{import}\n{}", place.replace("MARK", mark));
                assert!(!only_tag(&text)?.counts, "{text}");
            }
        }
        Ok(())
    }

    // AC: MP-00.5
    #[test]
    fn a_named_mark_that_is_called_switches_the_test_off() -> TestResult {
        for (mark, counts) in [("needs", false), ("skipif", false), ("slow", true)] {
            let text = format!(
                "import pytest\nnamed = pytest.mark.{mark}\n\n\n\
                 # AC: MP-00.1\n@named(\"gpu\")\ndef test_x():\n    pass\n"
            );
            assert_eq!(only_tag(&text)?.counts, counts, "{text}");
        }
        Ok(())
    }

    // AC: MP-00.5
    #[test]
    fn a_call_that_ends_the_test_directly_in_a_body_switches_it_off() -> TestResult {
        let function = "# AC: MP-00.1\ndef test_x():\n";
        let method = "    # AC: MP-00.1\n    def test_x(self):\n        pass\n";
        for stop in [
            "pytest.skip(\"why\")",
            "pytest.xfail(\"why\")",
            "pytest.importorskip(\"numpy\")",
            "np = pytest.importorskip(\"numpy\")",
            "np: object = pytest.importorskip(\"numpy\")",
        ] {
            for (text, counts) in [
                (format!("{function}    {stop}\n"), false),
                (format!("{stop}\n\n{function}    pass\n"), false),
                (format!("class TestA:\n    {stop}\n\n{method}"), false),
                (format!("{function}    if x:\n        {stop}\n"), true),
                (format!("if x:\n    {stop}\n\n{function}    pass\n"), true),
            ] {
                let text = format!("import pytest\n{text}");
                assert_eq!(only_tag(&text)?.counts, counts, "{text}");
            }
        }
        Ok(())
    }

    // AC: MP-00.5
    #[test]
    fn other_marks_leave_a_test_counting() -> TestResult {
        for place in PLACES {
            for mark in ["pytest.mark.slow", "other.mark.skip", "skip(\"why\")"] {
                let text = format!("import pytest\n{}", place.replace("MARK", mark));
                assert!(only_tag(&text)?.counts, "{text}");
            }
        }
        for text in [
            // The mark is on one parameter set, on another test or on another class.
            "@pytest.mark.parametrize(\"x\", [1, pytest.param(2, marks=pytest.mark.skip)])\n\
             def test_x(x):\n    pass\n",
            "def test_x():\n    pass\n\n\n@pytest.mark.skip\ndef test_y():\n    pass\n",
            "def test_x():\n    pass\n\n\nclass TestA:\n    pytestmark = pytest.mark.skip\n",
        ] {
            let text = format!("import pytest\n\n\n# AC: MP-00.1\n{text}");
            assert!(only_tag(&text)?.counts, "{text}");
        }
        Ok(())
    }

    // AC: MP-00.5
    #[test]
    fn a_skip_directly_in_the_body_switches_the_test_off() -> TestResult {
        let test = "# AC: MP-00.1\ndef test_x():\n    ";
        for (text, counts) in [
            (
                format!("import pytest\n{test}pytest.skip(\"why\")\n"),
                false,
            ),
            (
                format!("import pytest\n{test}x = 1\n    pytest.skip(\"why\")\n"),
                false,
            ),
            (
                format!("from pytest import skip as s\n{test}s(\"why\")\n"),
                false,
            ),
            (
                format!(
                    "import pytest\npytest.skip(\"why\", allow_module_level=True)\n{test}pass\n"
                ),
                false,
            ),
            (
                format!("import pytest\n{test}if x:\n        pytest.skip(\"why\")\n"),
                true,
            ),
            (
                format!("import pytest\n{test}def f():\n        pytest.skip(\"why\")\n"),
                true,
            ),
            (
                format!(
                    "import pytest\nif x:\n    pytest.skip(\"why\", allow_module_level=True)\n\
                     {test}pass\n"
                ),
                true,
            ),
            (format!("{test}skip(\"why\")\n"), true),
        ] {
            assert_eq!(only_tag(&text)?.counts, counts, "{text}");
        }
        Ok(())
    }
}
