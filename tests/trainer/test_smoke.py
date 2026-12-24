"""The smoke test of the trainer: the toy task is learned in time (§8 of the P06 spec)."""

from __future__ import annotations

import time
from pathlib import Path

import pytest
from motion_trainer import cli
from trainer_configs import PENDULUM
from trainer_play import mean_return

# Limits of the smoke test, §8 of the P06 spec, set by Jann. They are not ours to change.
MIN_MEAN_RETURN = -400.0
MAX_SECONDS = 120.0
EPISODES = 100
PLAY_SEED = 10_000  # other than the training seed 0


# AC: MP-06.2
def test_the_toy_task_is_learned_in_time(
    repo: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.chdir(repo)
    started = time.perf_counter()
    code = cli.main([str(PENDULUM)])
    seconds = time.perf_counter() - started
    assert code == 0
    last = max((repo / "runs" / "pendulum" / "checkpoints").iterdir())
    assert last.name == "000100"
    score = mean_return(last / "policy.onnx", EPISODES, PLAY_SEED)
    with capsys.disabled():
        print(f"\nsmoke: mean return {score:.1f} over {EPISODES} episodes, {seconds:.1f} s")
    assert seconds <= MAX_SECONDS
    assert score >= MIN_MEAN_RETURN
