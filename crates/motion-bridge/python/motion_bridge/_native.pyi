"""The compiled module: private, use the names of `motion_bridge`."""

from __future__ import annotations

from typing import final

import numpy as np
from numpy.typing import NDArray

@final
class NativeBatch:
    """A batch of environments; every array it returns is new and belongs to Python."""

    @property
    def num_envs(self) -> int: ...
    @property
    def threads(self) -> int: ...
    @property
    def base_seed(self) -> int | None: ...
    @property
    def layout_json(self) -> str: ...
    @property
    def physics_json(self) -> str | None: ...
    @property
    def reward_terms(self) -> list[str]: ...
    @property
    def observation_size(self) -> int: ...
    @property
    def action_size(self) -> int: ...
    def reset(self, seed: int | None) -> NDArray[np.float32]: ...
    def step(
        self, actions: NDArray[np.float32]
    ) -> tuple[
        NDArray[np.float32],
        NDArray[np.float64],
        NDArray[np.bool_],
        NDArray[np.bool_],
        NDArray[np.float32],
        NDArray[np.float32],
        bool,
    ]:
        """Return obs, rewards, terminations, truncations, reward_terms, final_obs, any_ended."""

    def close(self) -> None: ...

def make_batch(task: str, num_envs: int, config: str, threads: int | None) -> NativeBatch: ...
