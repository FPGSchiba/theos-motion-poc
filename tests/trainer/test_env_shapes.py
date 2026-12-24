"""Tests of the shapes an environment must return (§5.3 of the P06 spec)."""

from __future__ import annotations

from typing import Any

import numpy as np
import pytest
from motion_trainer.envs import EnvironmentProblem, inspect, reset, step
from trainer_fake import FakeEnv, N, result


def test_a_reset_of_the_wrong_shape_is_a_problem() -> None:
    env = FakeEnv(resets=[np.zeros((N, 4))])
    with pytest.raises(EnvironmentProblem, match=r"observation.*\(3, 4\).*\(3, 3\)"):
        reset(env, inspect(env, N), 0, 1)


ALL = np.ones(N, bool)
ROWS_OF_TWO = np.empty(N, dtype=object)
ROWS_OF_TWO[:] = [np.zeros(2)] * N
WRONG_SHAPES = {
    "observations": ({"observations": np.zeros((1, 3))}, r"observation.*\(1, 3\).*\(3, 3\)"),
    "rewards": ({"rewards": np.zeros((N, 1))}, r"rewards.*\(3, 1\).*\(3,\)"),
    "terminations": ({"terminated": np.zeros(1, bool)}, r"terminations.*\(1,\).*\(3,\)"),
    "truncations": ({"truncated": np.zeros((N, 1), bool)}, r"truncations.*\(3, 1\).*\(3,\)"),
    "mask": (
        {"infos": {"final_obs": np.zeros((N, 3)), "_final_obs": ALL[:2]}},
        r"_final_obs.*\(2,\).*\(3,\)",
    ),
    "final_obs, too few rows": (
        {"infos": {"final_obs": np.zeros((2, 3)), "_final_obs": ALL}},
        r"final_obs has 2 rows.*3",
    ),
    "final_obs, array": (
        {"infos": {"final_obs": np.zeros((N, 1)), "_final_obs": ALL}},
        r"final observation.*\(1,\).*\(3,\)",
    ),
    "final_obs, objects": (
        {"infos": {"final_obs": ROWS_OF_TWO, "_final_obs": ALL}},
        r"final observation.*\(2,\).*\(3,\)",
    ),
    "reward_terms": (
        {"infos": {"reward_terms": np.zeros((N, 1))}},
        r"reward terms.*\(3, 1\).*\(3, 2\)",
    ),
}


@pytest.mark.parametrize(("changes", "message"), WRONG_SHAPES.values(), ids=WRONG_SHAPES.keys())
def test_a_wrong_shape_is_named(changes: dict[str, Any], message: str) -> None:
    quiet = {"infos": {"reward_terms": np.zeros((N, 2))}}
    infos = {**quiet["infos"], **changes.get("infos", {})}
    env = FakeEnv(
        reward_terms=("alive", "effort"), steps=[result(**{**quiet, **changes, "infos": infos})]
    )
    with pytest.raises(EnvironmentProblem, match=message) as problem:
        step(env, inspect(env, N), np.zeros((N, 1)), 5)
    assert "iteration 5" in str(problem.value)
