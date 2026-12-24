"""Helpers of the tests that look at whole runs."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

import pytest
import torch
from learner_tools import assert_same
from motion_trainer import loop

SECONDS = ("collect_seconds", "learn_seconds")


def log_lines(run: Path) -> list[dict[str, Any]]:
    """The lines of `log.jsonl`."""
    text = (run / "log.jsonl").read_text(encoding="utf-8")
    return [json.loads(line) for line in text.splitlines()]


def assert_same_run(left: Path, right: Path, iteration: int) -> None:
    """Equal bit for bit: the checkpoint of `iteration` and every log value but the seconds."""
    states = [
        torch.load(run / "checkpoints" / f"{iteration:06d}" / "state.pt", weights_only=True)
        for run in (left, right)
    ]
    assert states[0]["iteration"] == iteration
    assert set(states[0]["learner"]) == {
        "actor_state_dict",
        "critic_state_dict",
        "optimizer_state_dict",
    }
    assert_same(*states)
    logs = [
        [{k: v for k, v in line.items() if k not in SECONDS} for line in log_lines(run)]
        for run in (left, right)
    ]
    assert [line["iteration"] for line in logs[0]] == list(range(1, iteration + 1))
    assert logs[0] == logs[1]


def crash_in(monkeypatch: pytest.MonkeyPatch, iteration: int) -> None:
    """Let the environment's first step in `iteration` raise `RuntimeError("power cut")`."""
    step = loop.envs.step

    def broken(env: Any, info: Any, actions: Any, now: int) -> Any:
        if now == iteration:
            raise RuntimeError("power cut")
        return step(env, info, actions, now)

    monkeypatch.setattr(loop.envs, "step", broken)
