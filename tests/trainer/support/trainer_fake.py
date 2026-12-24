"""A vector environment that replays given results, for the tests of `motion_trainer.envs`."""

from __future__ import annotations

from typing import Any

import numpy as np
import trainer_toy
from gymnasium import spaces
from gymnasium.vector import AutoresetMode, VectorEnv
from gymnasium.vector.utils import batch_space

LAYOUT = trainer_toy.LAYOUT_PATH.read_text(encoding="utf-8", newline="")
N = 3


class FakeEnv(VectorEnv):
    """A vector environment that replays the results it is given."""

    def __init__(
        self,
        *,
        num_envs: int = N,
        obs_space: spaces.Space | None = None,
        action_space: spaces.Space | None = None,
        autoreset: Any = AutoresetMode.SAME_STEP,
        layout_json: Any = LAYOUT,
        physics_json: Any = "unset",
        reward_terms: Any = "unset",
        resets: list[Any] | None = None,
        steps: list[tuple[Any, Any, Any, Any, dict[str, Any]]] | None = None,
    ) -> None:
        self.num_envs = num_envs
        self.single_observation_space = obs_space or spaces.Box(-np.inf, np.inf, (3,), np.float32)
        self.single_action_space = action_space or spaces.Box(-1, 1, (1,), np.float32)
        self.observation_space = batch_space(self.single_observation_space, num_envs)
        self.action_space = batch_space(self.single_action_space, num_envs)
        self.metadata = {} if autoreset is None else {"autoreset_mode": autoreset}
        if layout_json is not None:
            self.layout_json = layout_json
        if physics_json != "unset":
            self.physics_json = physics_json
        if reward_terms != "unset":
            self.reward_terms = reward_terms
        self._resets = list(resets or [])
        self._steps = list(steps or [])

    def reset(self, *, seed: Any = None, options: Any = None) -> tuple[Any, dict[str, Any]]:
        return self._resets.pop(0), {}

    def step(self, actions: Any) -> tuple[Any, Any, Any, Any, dict[str, Any]]:
        return self._steps.pop(0)


def obs(value: float = 0.5) -> np.ndarray:
    """The same number for every observation."""
    return np.full((N, 3), value, dtype=np.float32)


def result(
    observations: Any = None,
    rewards: Any = None,
    terminated: Any = None,
    truncated: Any = None,
    infos: dict[str, Any] | None = None,
) -> tuple[Any, Any, Any, Any, dict[str, Any]]:
    """One step result; every default is a quiet step."""
    return (
        obs() if observations is None else observations,
        np.ones(N) if rewards is None else rewards,
        np.zeros(N, bool) if terminated is None else terminated,
        np.zeros(N, bool) if truncated is None else truncated,
        infos or {},
    )
