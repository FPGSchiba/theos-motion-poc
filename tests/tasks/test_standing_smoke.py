"""The smoke run of the standing task: the return rises in time (§5.8 of the P09 spec)."""

from __future__ import annotations

import json
import logging
import time
import tomllib
from pathlib import Path

from motion_trainer import cli
from smoke_limits import MAX_SECONDS, verdict

SMOKE = Path(__file__).with_name("standing-smoke.toml")

log = logging.getLogger(__name__)  # shown with `--log-cli-level=INFO`


# AC: MP-09.2
def test_the_return_of_the_standing_task_rises_in_time(task_repo: Path) -> None:
    started = time.perf_counter()
    train = tomllib.loads(SMOKE.read_text(encoding="utf-8"))["train"]
    assert train["checkpoint_every"] == train["iterations"]
    assert cli.main([str(SMOKE)]) == 0
    run = task_repo / "runs" / "standing-smoke"
    assert len(list((run / "checkpoints").iterdir())) == 1
    lines = [
        json.loads(line) for line in (run / "log.jsonl").read_text(encoding="utf-8").splitlines()
    ]
    result = verdict(lines)
    seconds = time.perf_counter() - started
    log.info(
        "%d iterations with a return; return %.1f -> %.1f; length %.1f -> %.1f; %.1f s",
        result.iterations_with_return,
        result.first_return,
        result.last_return,
        result.first_length,
        result.last_length,
        seconds,
    )
    assert result.passed, result
    assert seconds <= MAX_SECONDS
