"""A stand-in environment for the tests of the bridge."""

from __future__ import annotations

from motion_bridge import BridgeVectorEnv
from motion_bridge.arguments import check_counts

from motion_bridge_standin import _native

__all__ = ["make"]


def make(
    task: str, num_envs: int, config: str = "{}", threads: int | None = None
) -> BridgeVectorEnv:
    """Return a batch of stand-ins; the only task is `standin`.

    `config` is a JSON object, and every key may be absent:

    - `terminate_after`, `truncate_after`: the steps until an episode ends that way; a number for
      all environments, or a list with a number or `null` for each. Both at once is a termination.
    - `work`: iterations of work per step.
    - `physics`: `true` makes the environments report fixed synthetic physics settings
      (`physics_json`); `false`, the default, none.
    - `faults`: a list of `{"env", "step", "kind", "reset"}`. `kind` is `error`, `panic`,
      `nan_observation` or `nan_reward`; step 0 is the reset; `reset` counts the resets since the
      environment was built, from 1, and absent means every one.

    Raises:
        ValueError: The task is unknown, it refuses the config, or a count is not a whole number
            from 1.
    """
    num_envs, threads = check_counts(num_envs, threads)
    return BridgeVectorEnv(_native.make_batch(task, num_envs, config, threads))
