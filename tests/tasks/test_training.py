"""The standing task trains through the bridge (P05) and the trainer (P06) without a helper."""

from __future__ import annotations

import json
from pathlib import Path

from motion_bridge import make_task
from motion_trainer import cli
from tasks_support import TERMS, TINY, tiny_settings


# AC: MP-09.1
def test_the_standing_task_trains(task_repo: Path) -> None:
    assert cli.main([str(TINY)]) == 0
    run = task_repo / "runs" / "standing"
    checkpoint = run / "checkpoints" / "000002"
    layout = json.loads((checkpoint / "layout.json").read_text(encoding="utf-8"))
    assert layout["name"] == "standing"
    assert layout["layout_version"] == 1
    env = make_task(1, "standing", tiny_settings())
    try:
        assert (checkpoint / "physics.json").read_text(encoding="utf-8") == env.physics_json
    finally:
        env.close()
    lines = [
        json.loads(line) for line in (run / "log.jsonl").read_text(encoding="utf-8").splitlines()
    ]
    assert len(lines) == 2
    for line in lines:
        assert list(line["reward_terms"]) == list(TERMS)
