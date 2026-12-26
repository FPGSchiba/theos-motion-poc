"""Tests of the log of a run: `log.jsonl` and TensorBoard (§6.1 and §6.4 of the P06 spec)."""

from __future__ import annotations

import dataclasses
import json
import math
from pathlib import Path
from typing import Any

import pytest
from motion_trainer.log import Iteration, RunLog
from motion_trainer.ppo import UpdateStats
from motion_trainer.run_folder import RunFolderError
from tensorboard.backend.event_processing.event_accumulator import EventAccumulator

STATS = UpdateStats(
    value_loss=0.5,
    surrogate_loss=-0.25,
    entropy_loss=1.5,
    learning_rate=1e-3,
    policy_std=0.75,
)
KEYS = [
    "iteration",
    "env_steps",
    "mean_return",
    "mean_length",
    "value_loss",
    "surrogate_loss",
    "entropy_loss",
    "learning_rate",
    "policy_std",
    "collect_seconds",
    "learn_seconds",
]


def entry(iteration: int, **changes: Any) -> Iteration:
    """The numbers of one iteration; `changes` replace some."""
    values = Iteration(
        iteration=iteration,
        env_steps=iteration * 16,
        mean_return=-100.0 + iteration,
        mean_length=200.0,
        stats=STATS,
        collect_seconds=0.125,
        learn_seconds=0.0625,
        reward_terms=None,
    )
    return dataclasses.replace(values, **changes)


def write(folder: Path, first: int, last: int, **changes: Any) -> None:
    """Open the log after iteration `first` and write up to `last`."""
    with RunLog(folder, first) as log:
        for iteration in range(first + 1, last + 1):
            log.write(entry(iteration, **changes))


def scalars(folder: Path) -> dict[str, list[tuple[int, float]]]:
    """Every scalar TensorBoard shows for the run, as (step, value)."""
    events = EventAccumulator(str(folder / "tensorboard"))
    events.Reload()
    return {
        tag: [(event.step, event.value) for event in events.Scalars(tag)]
        for tag in events.Tags()["scalars"]
    }


def test_the_log_has_one_line_per_iteration(tmp_path: Path) -> None:
    path = tmp_path / "log.jsonl"
    with RunLog(tmp_path, 0) as log:
        log.write(entry(1, mean_return=None, mean_length=None))
        assert path.read_bytes().endswith(b"}\n"), "flushed while the log is open"
        log.write(entry(2, reward_terms={"höhe": 0.5}))
    content = path.read_bytes()
    assert b"\r" not in content
    first, second = [json.loads(line) for line in content.decode("utf-8").splitlines()]
    assert list(first) == KEYS
    assert (first["iteration"], first["env_steps"]) == (1, 16)
    assert first["mean_return"] is None
    assert first["mean_length"] is None
    assert first["surrogate_loss"] == -0.25
    assert list(second) == [*KEYS, "reward_terms"]
    assert second["mean_return"] == -98.0
    assert second["reward_terms"] == {"höhe": 0.5}


@pytest.mark.parametrize(
    ("changes", "name"),
    [
        ({"mean_return": math.nan}, "mean_return"),
        ({"stats": dataclasses.replace(STATS, value_loss=math.inf)}, "value_loss"),
        ({"reward_terms": {"height": -math.inf}}, "reward_terms/height"),
    ],
)
def test_a_value_that_is_not_finite_is_refused(
    tmp_path: Path, changes: dict[str, Any], name: str
) -> None:
    with RunLog(tmp_path, 0) as log, pytest.raises(ValueError, match=name):
        log.write(entry(1, **changes))
    assert (tmp_path / "log.jsonl").read_bytes() == b""
    assert scalars(tmp_path) == {}


def test_opening_the_log_drops_later_lines(tmp_path: Path) -> None:
    path = tmp_path / "log.jsonl"
    write(tmp_path, 0, 5)
    lines = path.read_bytes().splitlines(keepends=True)
    path.write_bytes(b"".join(lines) + lines[0][:20])
    write(tmp_path, 3, 3)
    assert path.read_bytes() == b"".join(lines[:3])
    write(tmp_path, 3, 4)
    assert path.read_bytes() == b"".join(lines[:4])
    write(tmp_path, 0, 0)
    assert path.read_bytes() == b""


@pytest.mark.parametrize(
    "broken",
    [b'{"iteration": 2', b'{"iteration": 7}\n', b"[2]\n", b"\xff\n", b""],
    ids=["half", "other iteration", "no object", "no UTF-8", "missing"],
)
def test_a_broken_line_that_is_kept_is_refused(tmp_path: Path, broken: bytes) -> None:
    path = tmp_path / "log.jsonl"
    write(tmp_path, 0, 1)
    content = path.read_bytes() + broken
    path.write_bytes(content)
    with pytest.raises(RunFolderError, match="line 2"):
        RunLog(tmp_path, 3)
    assert path.read_bytes() == content


def test_tensorboard_has_the_same_numbers(tmp_path: Path) -> None:
    with RunLog(tmp_path, 0) as log:
        log.write(entry(1, mean_return=None, mean_length=None, reward_terms={"height": 0.5}))
        log.write(entry(2, reward_terms={"height": 0.25}))
        assert scalars(tmp_path)["env_steps"] == [(1, 16.0), (2, 32.0)], "flushed while open"
    shown = scalars(tmp_path)
    assert set(shown) == {*KEYS[1:], "reward_terms/height"}
    assert shown["mean_return"] == [(2, -98.0)]
    assert shown["reward_terms/height"] == [(1, 0.5), (2, 0.25)]
    assert shown["learning_rate"] == [(1, pytest.approx(1e-3)), (2, pytest.approx(1e-3))]


def test_tensorboard_drops_later_steps_on_resume(tmp_path: Path) -> None:
    write(tmp_path, 0, 5)
    write(tmp_path, 3, 4, mean_return=7.0)
    assert scalars(tmp_path)["mean_return"] == [(1, -99.0), (2, -98.0), (3, -97.0), (4, 7.0)]


def test_the_log_is_closed_after_an_error(tmp_path: Path) -> None:
    with pytest.raises(RuntimeError, match="stop"), RunLog(tmp_path, 0) as log:
        log.write(entry(1))
        raise RuntimeError("stop")
    with pytest.raises(ValueError, match="closed"):
        log.write(entry(2))
    assert scalars(tmp_path)["env_steps"] == [(1, 16.0)]


# AC: MP-10.2
def test_a_line_has_the_level_only_with_a_curriculum(tmp_path: Path) -> None:
    with RunLog(tmp_path, 0) as log:
        log.write(entry(1))
        log.write(entry(2, level=3))
    text = (tmp_path / "log.jsonl").read_text(encoding="utf-8")
    without, with_level = [json.loads(line) for line in text.splitlines()]
    assert list(without) == KEYS
    assert list(with_level) == [*KEYS[:4], "level", *KEYS[4:]]
    assert with_level["level"] == 3
    assert scalars(tmp_path)["level"] == [(2, 3.0)]
