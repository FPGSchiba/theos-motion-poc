"""A vector environment that plays a script, for the tests of the training loop."""

from __future__ import annotations

from typing import Any

import numpy as np
import trainer_toy
from gymnasium import spaces
from gymnasium.vector import AutoresetMode, VectorEnv
from gymnasium.vector.utils import batch_space


class ScriptedEnv(VectorEnv):
    """Plays rewards `[steps, envs]` one row per step, whatever the actions are.

    The script goes on over a reset. `ends` holds the `(step, environment)` pairs in which an
    episode is cut off. `seeds` and `closed` tell what the trainer did with the environment.
    """

    def __init__(
        self,
        rewards: np.ndarray,
        ends: set[tuple[int, int]] = frozenset(),
        terms: np.ndarray | None = None,
        term_names: tuple[str, ...] = (),
    ) -> None:
        self.num_envs = rewards.shape[1]
        self.single_observation_space = spaces.Box(-np.inf, np.inf, (3,), np.float32)
        self.single_action_space = spaces.Box(-1, 1, (1,), np.float32)
        self.observation_space = batch_space(self.single_observation_space, self.num_envs)
        self.action_space = batch_space(self.single_action_space, self.num_envs)
        self.metadata = {"autoreset_mode": AutoresetMode.SAME_STEP}
        self.layout_json = trainer_toy.LAYOUT_PATH.read_text(encoding="utf-8", newline="")
        self.reward_terms = term_names
        self.seeds: list[Any] = []
        self._rewards = rewards
        self._ends = ends
        self._terms = terms
        self._step = 0

    def _observations(self) -> np.ndarray:
        return np.random.default_rng(self._step).normal(size=(self.num_envs, 3)).astype(np.float32)

    def reset(self, *, seed: Any = None, options: Any = None) -> tuple[Any, dict[str, Any]]:
        self.seeds.append(seed)
        return self._observations(), {}

    def step(self, actions: Any) -> tuple[Any, Any, Any, Any, dict[str, Any]]:
        now = self._step
        self._step += 1
        cut_off = np.array([(now, env) in self._ends for env in range(self.num_envs)])
        infos: dict[str, Any] = {"final_obs": self._observations(), "_final_obs": cut_off}
        if self._terms is not None:
            infos["reward_terms"] = self._terms[now]
        terminated = np.zeros(self.num_envs, bool)
        return self._observations(), self._rewards[now], terminated, cut_off, infos
