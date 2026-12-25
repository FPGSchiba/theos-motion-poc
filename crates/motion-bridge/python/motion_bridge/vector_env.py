"""The Gymnasium vector environment around a native batch."""

from __future__ import annotations

import secrets
from typing import TYPE_CHECKING, Any, ClassVar

import numpy as np
from gymnasium.error import ClosedEnvironmentError
from gymnasium.spaces import Box
from gymnasium.vector import AutoresetMode, VectorEnv
from gymnasium.vector.utils import batch_space

from motion_bridge.arguments import check_actions, check_options, check_seed

if TYPE_CHECKING:
    from numpy.typing import NDArray

    from motion_bridge._native import NativeBatch


class BridgeVectorEnv(VectorEnv):
    """Steps a batch of Rust environments with one call per step.

    An episode that ends restarts in the same step: `obs` then holds the first observation of the
    next episode and `infos["final_obs"]` the last one of the ended episode. Every array returned
    is new and never written again.

    Attributes:
        layout_json: The observation and action layout, as the text of its file.
        physics_json: The physics settings as JSON text, or `None` without a Rapier world.
        reward_terms: The names of the columns of `infos["reward_terms"]`.
        threads: The number of threads that step the batch.
    """

    metadata: ClassVar[dict[str, Any]] = {"autoreset_mode": AutoresetMode.SAME_STEP}

    def __init__(self, native: NativeBatch) -> None:
        """Take over a native batch, which may come from any module built on the bridge."""
        self._native = native
        self.num_envs = native.num_envs
        self.threads = native.threads
        self.layout_json = native.layout_json
        self.physics_json = native.physics_json
        self._action_size = native.action_size
        self.reward_terms: tuple[str, ...] = tuple(native.reward_terms)
        self.single_observation_space = Box(-np.inf, np.inf, (native.observation_size,), np.float32)
        self.single_action_space = Box(-1.0, 1.0, (self._action_size,), np.float32)
        self.observation_space = batch_space(self.single_observation_space, self.num_envs)
        self.action_space = batch_space(self.single_action_space, self.num_envs)

    @property
    def base_seed(self) -> int | None:
        """The seed every episode seed follows from; `None` before the first reset.

        It stays readable after `close`.
        """
        return self._native.base_seed

    def reset(
        self, *, seed: int | None = None, options: dict[str, Any] | None = None
    ) -> tuple[NDArray[np.float32], dict[str, Any]]:
        """Start an episode in every environment.

        A seed becomes the base seed and starts at episode 0; without one, every environment goes
        on with its next episode, and a first reset draws a base seed from the operating system.

        Raises:
            ClosedEnvironmentError: The batch is closed.
            TypeError: `seed` is a list; one seed serves the whole batch.
            ValueError: `seed` is not a whole number from 0 to 2^64 - 1, or there are `options`.
            EnvironmentFailed: An environment failed; the next reset builds all of them anew.
        """
        self._require_open()
        check_options(options)
        if seed is not None:
            seed = check_seed(seed)
        elif self.base_seed is None:
            seed = secrets.randbits(64)
        return self._native.reset(seed), {}

    def step(
        self, actions: NDArray[np.float32]
    ) -> tuple[
        NDArray[np.float32],
        NDArray[np.float64],
        NDArray[np.bool_],
        NDArray[np.bool_],
        dict[str, Any],
    ]:
        """Step every environment once with float32 actions `[num_envs, action]` in -1..1.

        Numbers beyond -1..1 are clipped. `infos` has the reward terms of the step, and the last
        observations when an episode ended.

        Raises:
            ClosedEnvironmentError: The batch is closed.
            ResetNeeded: There was no reset yet.
            TypeError: `actions` is not a NumPy array of float32.
            ValueError: `actions` has another shape or a number that is not finite.
            EnvironmentFailed: An environment failed, now or in an earlier step since the last
                reset.
        """
        self._require_open()
        ordered = check_actions(actions, self.num_envs, self._action_size)
        obs, rewards, terminations, truncations, reward_terms, final_obs, any_ended = (
            self._native.step(ordered)
        )
        infos: dict[str, Any] = {
            "reward_terms": reward_terms,
            "_reward_terms": np.ones(self.num_envs, dtype=np.bool_),
        }
        if any_ended:
            infos["final_obs"] = final_obs
            infos["_final_obs"] = terminations | truncations
        return obs, rewards, terminations, truncations, infos

    def close_extras(self, **kwargs: Any) -> None:
        """Drop the environments and their threads; `close` calls this once."""
        self._native.close()

    def _require_open(self) -> None:
        """Refuse a call after `close` before its arguments are looked at.

        `close` can still come between this check and the native call, which raises the same.
        """
        if self.closed:
            raise ClosedEnvironmentError("the batch is closed")
