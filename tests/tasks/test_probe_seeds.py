"""TEMPORARY probe of the smoke run over other seeds (plan Task 10); reverted before review."""

from __future__ import annotations

import json
import time
import tomllib
from pathlib import Path

import pytest
from motion_trainer import cli
from smoke_limits import verdict

SMOKE = Path(__file__).with_name("standing-smoke.toml")


@pytest.mark.parametrize("seed", [0, 5, 6, 7])
def test_probe(task_repo: Path, seed: int) -> None:
    text = SMOKE.read_text(encoding="utf-8")
    assert tomllib.loads(text)["seed"] == 0
    config = task_repo / f"probe-{seed}.toml"
    config.write_text(
        text.replace("seed = 0", f"seed = {seed}", 1).replace(
            'name = "standing-smoke"', f'name = "probe-{seed}"', 1
        ),
        encoding="utf-8",
    )
    started = time.perf_counter()
    assert cli.main([str(config)]) == 0
    seconds = time.perf_counter() - started
    log = task_repo / "runs" / f"probe-{seed}" / "log.jsonl"
    lines = [json.loads(line) for line in log.read_text(encoding="utf-8").splitlines()]
    r = verdict(lines)
    pytest.fail(
        f"PROBE seed={seed} passed={r.passed} n={r.iterations_with_return} "
        f"return {r.first_return:.1f}->{r.last_return:.1f} "
        f"length {r.first_length:.1f}->{r.last_length:.1f} seconds={seconds:.0f}"
    )
