"""`make_task`: the standing task through the bridge."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from motion_bridge import make_task
from tasks_support import TERMS, tiny_settings


# AC: MP-09.1
def test_make_task_gives_the_standing_environments(task_repo: Path) -> None:
    env = make_task(4, "standing", tiny_settings())
    try:
        assert env.num_envs == 4
        assert env.single_observation_space.shape == (106,)
        assert env.single_action_space.shape == (32,)
        assert env.reward_terms == TERMS
        physics = json.loads(env.physics_json or "")
        assert physics["rapier_version"] == "0.36.1"
        assert physics["steps_per_second"] == 60
        assert physics["solver_iterations"] == 8
        assert physics["internal_pgs_iterations"] == 2
    finally:
        env.close()


# AC: MP-09.1
def test_an_unknown_settings_key_is_named(task_repo: Path) -> None:
    with pytest.raises(ValueError, match="frictoin"):
        make_task(4, "standing", {**tiny_settings(), "frictoin": [0.4, 1.2]})


# AC: MP-09.1
def test_an_unknown_task_lists_standing() -> None:
    with pytest.raises(ValueError, match="`standing`"):
        make_task(4, "nope", {})
