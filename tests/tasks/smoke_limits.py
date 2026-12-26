"""The verdict of the standing smoke run on its `log.jsonl` lines (§5.8 of the P09 spec)."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

# Limits of the smoke run, §5.8 of the P09 spec, set by Jann. They are not ours to change.
MAX_SECONDS = 12 * 60
MIN_RETURN_RISE = 50.0
MIN_LENGTH_RISE = 30.0
MIN_ITERATIONS = 20
WINDOW = 10


@dataclass(frozen=True)
class Verdict:
    """The numbers of a smoke run and whether they meet the limits."""

    iterations_with_return: int
    first_return: float
    last_return: float
    first_length: float
    last_length: float
    passed: bool


def _mean(values: list[float]) -> float:
    return sum(values) / len(values) if values else 0.0


def verdict(log_lines: list[dict[str, Any]]) -> Verdict:
    """Compare the first and the last `WINDOW` iterations in which some episode ended."""
    done = [
        line
        for line in log_lines
        if line.get("mean_return") is not None and line.get("mean_length") is not None
    ]
    first, last = done[:WINDOW], done[-WINDOW:]
    first_return = _mean([float(line["mean_return"]) for line in first])
    last_return = _mean([float(line["mean_return"]) for line in last])
    first_length = _mean([float(line["mean_length"]) for line in first])
    last_length = _mean([float(line["mean_length"]) for line in last])
    passed = (
        len(done) >= MIN_ITERATIONS
        and last_return - first_return >= MIN_RETURN_RISE
        and last_length - first_length >= MIN_LENGTH_RISE
    )
    return Verdict(len(done), first_return, last_return, first_length, last_length, passed)
