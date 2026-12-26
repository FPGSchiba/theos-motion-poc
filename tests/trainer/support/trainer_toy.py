"""The toy task of the trainer's tests (spec §8): Gymnasium's Pendulum with actions in -1..1.

Test code, not part of the package. `make` is the environment factory of the test configs.
"""

from __future__ import annotations

from pathlib import Path

import gymnasium as gym
import numpy as np
from gymnasium.vector import AutoresetMode, SyncVectorEnv, VectorEnv

LAYOUT_PATH = Path(__file__).with_name("pendulum.layout.json")


def _single() -> gym.Env:
    """One pendulum whose action space is Box(-1, 1)."""
    return gym.wrappers.RescaleAction(gym.make("Pendulum-v1"), np.float32(-1), np.float32(1))


def make(num_envs: int) -> VectorEnv:
    """Create `num_envs` pendulums that restart in the same step, with their layout attached."""
    env = SyncVectorEnv([_single for _ in range(num_envs)], autoreset_mode=AutoresetMode.SAME_STEP)
    env.layout_json = LAYOUT_PATH.read_text(encoding="utf-8", newline="")
    return env


def refuse(num_envs: int) -> VectorEnv:
    """A factory that refuses its arguments the way the bridge does: with a `ValueError`."""
    raise ValueError(f"unknown task for {num_envs} environments")


def crash(num_envs: int) -> VectorEnv:
    """A factory with a bug: any other exception must keep its traceback."""
    raise ZeroDivisionError(num_envs)
