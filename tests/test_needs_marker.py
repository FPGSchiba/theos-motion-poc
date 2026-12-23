"""Tests of the `needs` marker and the `--needs` option defined in `conftest.py`."""

from __future__ import annotations

from pathlib import Path

import pytest

pytest_plugins = ["pytester"]

CONFTEST = Path(__file__).with_name("conftest.py").read_text(encoding="utf-8")

MARKED = """
import pytest

@pytest.mark.needs("gpu")
def test_marked():
    pass
"""


@pytest.fixture
def project(pytester: pytest.Pytester) -> pytest.Pytester:
    pytester.makeconftest(CONFTEST)
    return pytester


def test_marked_test_is_skipped_with_reason(project: pytest.Pytester) -> None:
    project.makepyfile(MARKED)
    result = project.runpytest("-rs", "--strict-markers")
    result.assert_outcomes(skipped=1)
    result.stdout.fnmatch_lines(["*needs gpu*"])


def test_option_runs_the_marked_test(project: pytest.Pytester) -> None:
    project.makepyfile(MARKED)
    result = project.runpytest("--strict-markers", "--needs", "gpu")
    result.assert_outcomes(passed=1)


def test_other_option_still_skips(project: pytest.Pytester) -> None:
    project.makepyfile(MARKED)
    result = project.runpytest("--strict-markers", "--needs", "clip")
    result.assert_outcomes(skipped=1)


def test_two_markers_need_both_options(project: pytest.Pytester) -> None:
    project.makepyfile(
        """
        import pytest

        @pytest.mark.needs("gpu")
        @pytest.mark.needs("clip")
        def test_both():
            pass
        """
    )
    first = project.runpytest("--needs", "gpu")
    first.assert_outcomes(skipped=1)
    result = project.runpytest("--needs", "gpu", "--needs", "clip")
    result.assert_outcomes(passed=1)


def test_unmarked_test_runs(project: pytest.Pytester) -> None:
    project.makepyfile("def test_plain():\n    pass\n")
    result = project.runpytest("--strict-markers")
    result.assert_outcomes(passed=1)


@pytest.mark.parametrize("args", ["", '"a", "b"', '""', "1", 'what="gpu"'])
def test_malformed_marker_is_a_usage_error(project: pytest.Pytester, args: str) -> None:
    project.makepyfile(
        f"""
        import pytest

        @pytest.mark.needs({args})
        def test_bad_marker():
            pass
        """
    )
    result = project.runpytest("--strict-markers")
    assert result.ret != 0
    result.stderr.fnmatch_lines(["*test_bad_marker*needs()*"])
