"""Shared pytest setup: the `needs` marker of CONTRIBUTING.md §4."""

from __future__ import annotations

import pytest

NEEDS_OPTION = "--needs"
MARKER_HELP = 'needs("<what>"): skip the test unless pytest gets --needs <what>'


def pytest_addoption(parser: pytest.Parser) -> None:
    """Add the repeatable `--needs <what>` option."""
    parser.addoption(
        NEEDS_OPTION,
        action="append",
        default=[],
        metavar="WHAT",
        help="run tests marked needs(WHAT); repeatable",
    )


def pytest_configure(config: pytest.Config) -> None:
    """Register the `needs` marker."""
    config.addinivalue_line("markers", MARKER_HELP)


def _needed(item: pytest.Item, marker: pytest.Mark) -> str:
    """Return what a marker needs, or fail with a usage error naming the test."""
    if marker.kwargs or len(marker.args) != 1:
        raise pytest.UsageError(f"{item.nodeid}: needs() takes exactly one argument")
    what = marker.args[0]
    if not isinstance(what, str) or not what.strip():
        raise pytest.UsageError(f"{item.nodeid}: needs() takes one non-empty string")
    return what


def pytest_collection_modifyitems(config: pytest.Config, items: list[pytest.Item]) -> None:
    """Skip every test whose `needs` markers are not all given with `--needs`."""
    given = set(config.getoption(NEEDS_OPTION))
    for item in items:
        for marker in item.iter_markers(name="needs"):
            what = _needed(item, marker)
            if what not in given:
                item.add_marker(pytest.mark.skip(reason=f"needs {what}"))
