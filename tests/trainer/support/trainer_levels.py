"""A stand-in task with levels, for the tests of the curriculum (spec §5.7).

Test code, not part of the package. What it does depends on the seed of a reset and on the level
alone, like a real task. Every episode lasts `LENGTH` steps and then ends. It ends with a time-out
when the seed is one of `good_seeds` and `shares[level - 1]` allows it; otherwise it ends with a
termination. A test therefore says in which segment a level is passed by naming the seed of that
segment. All its settings come through `[env.args]`, so no test shares anything with another.
"""

from __future__ import annotations

import json
from collections.abc import Sequence
from pathlib import Path
from typing import Any

import numpy as np
import trainer_toy
from gymnasium import spaces
from gymnasium.vector import AutoresetMode, VectorEnv
from gymnasium.vector.utils import batch_space
from motion_trainer import loop
from trainer_configs import small

LENGTH = 3
LAYOUT = trainer_toy.LAYOUT_PATH.read_text(encoding="utf-8", newline="")


class LevelEnv(VectorEnv):
    """Vector environment of the stand-in task."""

    def __init__(
        self,
        num_envs: int,
        level: int,
        shares: Sequence[float],
        good_seeds: Sequence[int],
        events: str,
        change_at: int,
        change: str,
    ) -> None:
        self.num_envs = num_envs
        self.level = level
        self._shares = list(shares)
        self._good_seeds = set(good_seeds)
        self._events = events
        self.single_observation_space = spaces.Box(-np.inf, np.inf, (3,), np.float32)
        self.single_action_space = spaces.Box(-1, 1, (1,), np.float32)
        self.observation_space = batch_space(self.single_observation_space, num_envs)
        self.action_space = batch_space(self.single_action_space, num_envs)
        self.metadata = {"autoreset_mode": AutoresetMode.SAME_STEP}
        # From `change_at` on, one thing differs from the first level: the run has to stop.
        changed = change_at != 0 and level >= change_at
        self.layout_json = LAYOUT + " " if changed and change == "layout" else LAYOUT
        if changed and change == "physics":
            self.physics_json = '{"step": 0.02}'
        if changed and change == "reward_terms":
            self.reward_terms = ("height",)
        self._rng = np.random.default_rng(0)
        self._age = np.zeros(num_envs, dtype=np.int64)
        self._good = False
        self._note("make")

    def _note(self, what: str) -> None:
        if self._events:
            with Path(self._events).open("a", encoding="utf-8", newline="") as file:
                file.write(f"{what} {self.level}\n")

    def _observations(self) -> np.ndarray:
        return self._rng.random((self.num_envs, 3)).astype(np.float32)

    def reset(self, *, seed: Any = None, options: Any = None) -> tuple[Any, dict[str, Any]]:
        """Restart every environment; the state follows from the seed and the level."""
        self._rng = np.random.default_rng([seed, self.level])
        self._good = seed in self._good_seeds
        self._age[:] = 0
        return self._observations(), {}

    def step(self, actions: Any) -> tuple[Any, Any, Any, Any, dict[str, Any]]:
        """Play one step; episodes end after `LENGTH` steps."""
        self._age += 1
        ended = self._age >= LENGTH
        share = self._shares[self.level - 1] if self._good else 0.0
        timed_out = ended & (self._rng.random(self.num_envs) < share)
        rewards = 0.1 * self.level - np.square(np.asarray(actions)[:, 0])
        self._age[ended] = 0
        infos = {"final_obs": self._observations(), "_final_obs": ended}
        return self._observations(), rewards, ended & ~timed_out, timed_out, infos

    def close_extras(self, **kwargs: Any) -> None:
        """Note the close, so a test sees when an environment is replaced."""
        self._note("close")


def make(
    num_envs: int,
    level: int,
    levels: int,
    shares: list[float],
    good_seeds: Sequence[int] = (),
    events: str = "",
    change_at: int = 0,
    change: str = "",
) -> VectorEnv:
    """The factory of the stand-in task: `levels` is checked like a real task would."""
    if levels != len(shares):
        raise ValueError(f"levels is {levels}, shares has {len(shares)}")
    return LevelEnv(num_envs, level, shares, good_seeds, events, change_at, change)


def seeds(*segments: int, seed: int = 0) -> list[int]:
    """The reset seeds of the segments that start after the given numbers of iterations."""
    return [loop.segment_seed(seed, finished) for finished in segments]


def config(
    path: Path, *, shares: list[float], good: list[int], events: Path, **changes: Any
) -> Path:
    """Write a small config with a `[curriculum]` table and the stand-in task; return `path`.

    `good` names the segments (by the iterations before them) that play with time-outs. `changes`
    are the keys of `small` and, for `change_at` and `change`, of the factory; `levels` and
    `success` are those of the table.
    """
    extra = {key: changes.pop(key) for key in ("change_at", "change") if key in changes}
    levels, success = changes.pop("levels", len(shares)), changes.pop("success", 0.9)
    small(path, factory="trainer_levels:make", **changes)
    args = {"shares": shares, "good_seeds": seeds(*good), "events": str(events), **extra}
    lines = "".join(f"{key} = {json.dumps(value)}\n" for key, value in args.items())
    text = path.read_text(encoding="utf-8")
    text = text.replace("[env.args]\n", f"[env.args]\n{lines}", 1)
    text += f"\n[curriculum]\nlevels = {levels}\nsuccess = {success}\n"
    path.write_text(text, encoding="utf-8", newline="")
    return path


def events_of(path: Path) -> list[str]:
    """What the environments noted, in order."""
    return path.read_text(encoding="utf-8").splitlines() if path.exists() else []
