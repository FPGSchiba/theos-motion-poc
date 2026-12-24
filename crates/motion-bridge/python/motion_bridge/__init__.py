"""Steps a batch of Rust environments from Python."""

from __future__ import annotations

from motion_bridge import _native
from motion_bridge.arguments import check_counts
from motion_bridge.errors import EnvironmentFailed
from motion_bridge.vector_env import BridgeVectorEnv

__all__ = ["BridgeVectorEnv", "EnvironmentFailed", "make"]


def make(task: str, num_envs: int, config: str = "", threads: int | None = None) -> BridgeVectorEnv:
    """Return a batch of `num_envs` environments of a shipped task.

    `config` is a text that only the task reads. `threads` is one per logical processor by default.

    Raises:
        ValueError: The task is unknown, it refuses the config, or a count is not a whole number
            from 1.
    """
    num_envs, threads = check_counts(num_envs, threads)
    return BridgeVectorEnv(_native.make_batch(task, num_envs, config, threads))
