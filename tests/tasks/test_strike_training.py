"""The strike task trains through the bridge (P05) and the trainer (P06), and rises a level.

Every clip is a synthetic one of `crates/motion-cli/tests/fixtures/imitation-data`.
"""

from __future__ import annotations

import json
from pathlib import Path

from motion_bridge import make_task
from motion_trainer import cli
from tasks_support import STRIKE_TINY, strike_settings


# AC: MP-12.1
def test_make_task_gives_the_strike_environments(imitation_repo: Path) -> None:
    env = make_task(4, "strike", strike_settings(), level=1, levels=2)
    try:
        assert env.num_envs == 4
        assert env.single_observation_space.shape == (188,)
        assert env.single_action_space.shape == (32,)
        assert len(env.reward_terms) == 16
        assert env.reward_terms[-2:] == ("strike_position", "strike_speed")
    finally:
        env.close()


# AC: MP-12.1
def test_the_strike_task_trains_and_rises_a_level(imitation_repo: Path) -> None:
    assert cli.main([str(STRIKE_TINY)]) == 0
    run = imitation_repo / "runs" / "strike"
    for iteration, level in ((2, 1), (4, 2)):
        file = run / "checkpoints" / f"{iteration:06}" / "curriculum.json"
        segment = json.loads(file.read_text(encoding="utf-8"))
        assert (segment["level"], segment["passed"]) == (level, True)
    lines = [
        json.loads(line) for line in (run / "log.jsonl").read_text(encoding="utf-8").splitlines()
    ]
    assert [line["level"] for line in lines] == [1, 1, 2, 2]
    assert max(line["reward_terms"]["strike_position"] for line in lines) > 0.0
