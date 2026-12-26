"""Steps a batch of Rust environments from Python."""

from __future__ import annotations

import json
from collections.abc import Mapping
from typing import Any

from motion_bridge import _native
from motion_bridge.arguments import check_counts
from motion_bridge.errors import EnvironmentFailed
from motion_bridge.vector_env import BridgeVectorEnv

__all__ = ["BridgeVectorEnv", "EnvironmentFailed", "make", "make_task"]


def make(task: str, num_envs: int, config: str = "", threads: int | None = None) -> BridgeVectorEnv:
    """Return a batch of `num_envs` environments of a shipped task.

    `config` is a text that only the task reads. `threads` is one per logical processor by default.

    Raises:
        ValueError: The task is unknown, it refuses the config, or a count is not a whole number
            from 1.
    """
    num_envs, threads = check_counts(num_envs, threads)
    return BridgeVectorEnv(_native.make_batch(task, num_envs, config, threads))


def make_task(
    num_envs: int,
    task: str,
    settings: Mapping[str, Any],
    threads: int | None = None,
    level: int | None = None,
    levels: int | None = None,
) -> BridgeVectorEnv:
    """Return a batch of `num_envs` environments of a task with its settings as a mapping.

    The trainer calls this with the `[env.args]` of its config. `settings` is written as JSON,
    which is the config text of `make`; a relative path in it is read from the working folder.

    A task with a curriculum gets `level` (from 1) and `levels` (how many there are) as the one
    key `curriculum = {"level": level, "levels": levels}` of its settings. Give both or neither;
    `settings` must not hold `curriculum` itself. A task without a curriculum refuses it. Without
    them, the config text is the settings alone.

    Raises:
        ValueError: As `make`, or `settings` has a value that JSON cannot hold, such as NaN, or
            only one of `level` and `levels` is given, or `settings` has a key `curriculum`.
    """
    if (level is None) != (levels is None):
        raise ValueError("give `level` and `levels` together or neither of them")
    values = dict(settings)
    if level is not None:
        if "curriculum" in values:
            raise ValueError(
                "the settings have a key `curriculum`; it is added from `level` and `levels`"
            )
        values["curriculum"] = {"level": level, "levels": levels}
    return make(task, num_envs, json.dumps(values, allow_nan=False), threads)
