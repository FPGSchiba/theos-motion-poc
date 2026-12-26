"""The imitation task trains through the bridge (P05) and the trainer (P06), and rises a level.

Every clip is the synthetic walk of `crates/motion-cli/tests/fixtures/imitation-data`.
"""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from motion_bridge import make_task
from motion_trainer import cli
from tasks_support import IMITATION_TINY, imitation_settings, tiny_settings


# AC: MP-10.1
def test_make_task_gives_the_imitation_environments(imitation_repo: Path) -> None:
    env = make_task(4, "imitation", imitation_settings(), level=1, levels=2)
    try:
        assert env.num_envs == 4
        assert env.single_observation_space.shape == (183,)
        assert env.single_action_space.shape == (32,)
        assert len(env.reward_terms) == 14
    finally:
        env.close()


# AC: MP-10.1
def test_imitation_needs_a_level(imitation_repo: Path) -> None:
    with pytest.raises(ValueError, match="curriculum"):
        make_task(4, "imitation", imitation_settings())


# AC: MP-10.1
def test_standing_refuses_a_level(task_repo: Path) -> None:
    with pytest.raises(ValueError, match="curriculum"):
        make_task(4, "standing", tiny_settings(), level=1, levels=2)


# AC: MP-10.1
@pytest.mark.parametrize("given", [{"level": 1}, {"levels": 2}])
def test_level_and_levels_come_together(given: dict[str, int]) -> None:
    with pytest.raises(ValueError, match="level"):
        make_task(4, "imitation", imitation_settings(), **given)


# AC: MP-10.1
def test_settings_with_a_curriculum_are_refused() -> None:
    settings = {**imitation_settings(), "curriculum": {"level": 1, "levels": 2}}
    with pytest.raises(ValueError, match="curriculum"):
        make_task(4, "imitation", settings, level=1, levels=2)


# AC: MP-10.2
def test_the_imitation_task_rises_a_level(imitation_repo: Path) -> None:
    assert cli.main([str(IMITATION_TINY)]) == 0
    run = imitation_repo / "runs" / "imitation"
    checkpoints = run / "checkpoints"
    first = json.loads((checkpoints / "000002" / "curriculum.json").read_text(encoding="utf-8"))
    last = json.loads((checkpoints / "000004" / "curriculum.json").read_text(encoding="utf-8"))
    assert (first["level"], first["passed"]) == (1, True)
    assert (last["level"], last["passed"]) == (2, True)
    lines = [
        json.loads(line) for line in (run / "log.jsonl").read_text(encoding="utf-8").splitlines()
    ]
    assert [line["level"] for line in lines] == [1, 1, 2, 2]
