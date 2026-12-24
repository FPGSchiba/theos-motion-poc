"""What the stand-in task must give, computed in Python alone and apart from the Rust code."""

from __future__ import annotations

import hashlib
import json
import struct
from typing import Any

import motion_bridge_standin
import numpy as np
from motion_bridge import BridgeVectorEnv

OBSERVATION_SIZE = 7
ACTION_SIZE = 2
LOW = np.array([-2.0, 0.0], dtype=np.float32)
HIGH = np.array([2.0, 10.0], dtype=np.float32)
NO_ACTION = (0.0, 0.0)


def make(num_envs: int, threads: int | None = None, **config: Any) -> BridgeVectorEnv:
    """Return a batch of stand-ins; the keywords are the keys of its config."""
    return motion_bridge_standin.make("standin", num_envs, json.dumps(config), threads)


def episode_seed(base_seed: int, environment: int, episode: int) -> int:
    """Return the seed of an episode: 8 bytes of SHA-256 over the three numbers (spec §5.3)."""
    digest = hashlib.sha256(struct.pack("<3Q", base_seed, environment, episode)).digest()
    return int.from_bytes(digest[:8], "little")


def scaled(output: np.ndarray) -> np.ndarray:
    """Return the action in newtons for a policy's output (spec §5.5)."""
    t = (np.clip(output, -1.0, 1.0) + 1.0) / 2.0
    return (LOW * (1.0 - t) + HIGH * t).astype(np.float32)


def observation(seed: int, step: int, action: Any) -> np.ndarray:
    """Return the observation after `step` steps, the last of which received `action`."""
    parts = [(seed >> shift) & 0xFFFF for shift in (0, 16, 32, 48)]
    return np.array([*parts, step, *action], dtype=np.float32)


def reward(action: Any) -> np.ndarray:
    """Return the reward terms `alive` and `effort` of a step that received `action`."""
    effort = -0.125 * (abs(float(action[0])) + abs(float(action[1])))
    return np.array([1.0, effort], dtype=np.float32)


def outputs(num_envs: int, step: int) -> np.ndarray:
    """Return actions in -1..1 that differ by environment, component and step, in eighths."""
    numbers = np.arange(num_envs * ACTION_SIZE) * 3 + step * 5
    return ((numbers % 17 - 8) / 8).astype(np.float32).reshape(num_envs, ACTION_SIZE)
