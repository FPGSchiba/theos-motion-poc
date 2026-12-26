"""Unit tests of the smoke verdict on synthetic log lines (made up in this file)."""

from __future__ import annotations

from typing import Any

from smoke_limits import verdict


def lines(count: int, nulls: int, rise: float, length_rise: float) -> list[dict[str, Any]]:
    """Log lines with `nulls` empty ones first, then values rising by `rise` / `length_rise`."""
    out: list[dict[str, Any]] = []
    for i in range(count):
        if i < nulls:
            out.append({"mean_return": None, "mean_length": None})
        else:
            k = i - nulls
            out.append({"mean_return": rise * k, "mean_length": 100 + length_rise * k})
    return out


# AC: MP-09.2
def test_a_rising_run_passes() -> None:
    v = verdict(lines(25, 3, 5.0, 3.0))
    assert v.iterations_with_return == 22
    assert v.passed


# AC: MP-09.2
def test_too_few_iterations_with_a_return_fails() -> None:
    v = verdict(lines(22, 3, 5.0, 3.0))
    assert v.iterations_with_return == 19
    assert not v.passed


# AC: MP-09.2
def test_a_return_rise_below_the_limit_fails() -> None:
    # windows of 10 over 22 lines are 12 steps apart, so a slope of 49.9 / 12 is a rise of 49.9
    v = verdict(lines(25, 3, 49.9 / 12, 3.0))
    assert abs((v.last_return - v.first_return) - 49.9) < 1e-9
    assert not v.passed


# AC: MP-09.2
def test_a_length_rise_below_the_limit_fails() -> None:
    v = verdict(lines(25, 3, 50.0 / 12, 29.0 / 12))
    assert abs((v.last_return - v.first_return) - 50.0) < 1e-9
    assert abs((v.last_length - v.first_length) - 29.0) < 1e-9
    assert not v.passed
