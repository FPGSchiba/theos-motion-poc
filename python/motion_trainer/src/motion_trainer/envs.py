"""The vector environment: created, checked once, and read as checked numpy arrays (spec §5.3).

Any Gymnasium `VectorEnv` works. Only this module knows how an environment reports its results;
the learner and the loop get `Step` values whose arrays have fixed types and are finite.
"""

from __future__ import annotations

import importlib
import json
from collections.abc import Mapping
from dataclasses import dataclass
from typing import Any

import numpy as np
from gymnasium import spaces
from gymnasium.vector import AutoresetMode, VectorEnv

from motion_trainer.config import EnvConfig


class EnvironmentProblem(RuntimeError):
    """An environment that cannot be used, or a result that cannot be trusted."""


@dataclass(frozen=True)
class EnvInfo:
    """What the checks found out about an environment."""

    layout_json: str
    physics_json: str | None
    observation_size: int
    action_size: int
    observation_names: tuple[str, ...]
    reward_terms: tuple[str, ...]


@dataclass(frozen=True)
class Step:
    """One step of all environments. `final_observations` is zero outside the ended rows."""

    observations: np.ndarray  # float32 [N, obs]; for an ended episode the next one's first
    rewards: np.ndarray  # float64 [N]
    done: np.ndarray  # bool [N]: terminated or cut off
    timed_out: np.ndarray  # bool [N]: cut off and not terminated
    final_observations: np.ndarray  # float32 [N, obs]
    reward_terms: np.ndarray | None  # float32 [N, terms]


def create(config: EnvConfig, extra: Mapping[str, int] | None = None) -> VectorEnv:
    """Call `factory(num_envs=…, **args, **extra)` of `module:function`; check what it returns.

    `extra` holds what the trainer adds to the config's arguments: the level of a curriculum.
    """
    module_name, _, function_name = config.factory.partition(":")
    try:
        factory = getattr(importlib.import_module(module_name), function_name)
    except (ImportError, AttributeError) as error:
        raise EnvironmentProblem(
            f"env.factory {config.factory!r} cannot be loaded: {error}"
        ) from error
    try:
        env = factory(num_envs=config.num_envs, **config.args, **(extra or {}))
    except ValueError as error:
        # The bridge refuses a bad task, setting, clip or `levels` this way; say it in one line.
        raise EnvironmentProblem(f"env.factory {config.factory!r} refused: {error}") from error
    if not isinstance(env, VectorEnv):
        raise EnvironmentProblem(
            f"env.factory {config.factory!r} returned {type(env).__name__}, "
            "not a gymnasium VectorEnv"
        )
    return env


def inspect(env: VectorEnv, num_envs: int) -> EnvInfo:
    """Refuse an environment the trainer cannot use; say what differs."""
    if env.num_envs != num_envs:
        raise EnvironmentProblem(
            f"the environment has num_envs {env.num_envs}, asked for {num_envs}"
        )
    obs_space, action_space = env.single_observation_space, env.single_action_space
    if not isinstance(obs_space, spaces.Box) or len(obs_space.shape) != 1:
        raise EnvironmentProblem(
            f"the observation space must be a Box of one dimension per environment, got {obs_space}"
        )
    if not (
        isinstance(action_space, spaces.Box)
        and len(action_space.shape) == 1
        and np.all(action_space.low == -1)
        and np.all(action_space.high == 1)
    ):
        raise EnvironmentProblem(
            f"the action space must be Box(-1, 1) with one dimension, got {action_space}"
        )
    mode = getattr(env, "metadata", {}).get("autoreset_mode")
    if mode != AutoresetMode.SAME_STEP:
        raise EnvironmentProblem(f"the autoreset mode must be SAME_STEP, got {mode}")
    layout_json = getattr(env, "layout_json", None)
    if not isinstance(layout_json, str):
        raise EnvironmentProblem("the environment has no layout_json text")
    names, action_size = _read_layout(layout_json)
    if len(names) != obs_space.shape[0]:
        raise EnvironmentProblem(
            f"the layout has {len(names)} observation numbers, "
            f"the observation space {obs_space.shape[0]}"
        )
    if action_size != action_space.shape[0]:
        raise EnvironmentProblem(
            f"the layout has {action_size} action numbers, the action space {action_space.shape[0]}"
        )
    physics_json = getattr(env, "physics_json", None)
    if physics_json is not None and not isinstance(physics_json, str):
        raise EnvironmentProblem(
            f"physics_json must be text or None, got {type(physics_json).__name__}"
        )
    return EnvInfo(
        layout_json=layout_json,
        physics_json=physics_json,
        observation_size=obs_space.shape[0],
        action_size=action_space.shape[0],
        observation_names=names,
        reward_terms=tuple(getattr(env, "reward_terms", None) or ()),
    )


def _read_layout(text: str) -> tuple[tuple[str, ...], int]:
    """Return one `term.component` name per observation number and the number of actions."""
    try:
        layout = json.loads(text)
        names = tuple(
            f"{term['name']}.{component}"
            for term in layout["observations"]
            for component in term["components"]
        )
        action_size = sum(len(term["components"]) for term in layout["actions"])
    except (ValueError, KeyError, TypeError) as error:
        raise EnvironmentProblem(f"layout_json cannot be read as a layout: {error!r}") from error
    return names, action_size


def reset(env: VectorEnv, info: EnvInfo, seed: int, iteration: int) -> np.ndarray:
    """Reset every environment and return the observations as finite float32 `[N, obs]`."""
    observations, _ = env.reset(seed=seed)
    return _observations(observations, info, env.num_envs, iteration)


def step(env: VectorEnv, info: EnvInfo, actions: np.ndarray, iteration: int) -> Step:
    """Step every environment and check what comes back."""
    observations, rewards, terminated, truncated, infos = env.step(actions)
    n = env.num_envs
    observations = _observations(observations, info, n, iteration)
    rewards = np.asarray(rewards, dtype=np.float64)
    _check_shape(rewards, (n,), iteration, "rewards")
    _check_rewards(rewards, iteration)
    terminated = np.asarray(terminated, dtype=bool)
    _check_shape(terminated, (n,), iteration, "terminations")
    truncated = np.asarray(truncated, dtype=bool)
    _check_shape(truncated, (n,), iteration, "truncations")
    done = terminated | truncated
    return Step(
        observations=observations,
        rewards=rewards,
        done=done,
        timed_out=truncated & ~terminated,
        final_observations=_final_observations(infos, done, info, iteration),
        reward_terms=_reward_terms(infos, info, n, iteration),
    )


def _check_shape(array: np.ndarray, shape: tuple[int, ...], iteration: int, what: str) -> None:
    if array.shape != shape:
        raise EnvironmentProblem(
            f"{what} at iteration {iteration}: the shape is {array.shape}, expected {shape}"
        )


def _finite(
    array: np.ndarray,
    names: tuple[str, ...],
    iteration: int,
    what: str,
    rows: np.ndarray | None = None,
) -> None:
    """Raise for the first number that is not finite, naming iteration, environment and term.

    With `rows`, only the environments it marks are looked at.
    """
    bad = ~np.isfinite(array)
    if rows is not None:
        bad &= rows[:, None]
    if bad.any():
        env_index, column = (int(i) for i in np.argwhere(bad)[0])
        raise EnvironmentProblem(
            f"{what} is not finite at iteration {iteration}, environment {env_index}, "
            f"term {names[column]}: {array[env_index, column]}"
        )


def _to_float32(values: Any) -> np.ndarray:
    """Convert to float32; a number too large for float32 becomes inf and is caught later."""
    with np.errstate(over="ignore", invalid="ignore"):
        return np.asarray(values).astype(np.float32)


def _observations(values: Any, info: EnvInfo, num_envs: int, iteration: int) -> np.ndarray:
    array = _to_float32(values)
    _check_shape(array, (num_envs, info.observation_size), iteration, "observations")
    _finite(array, info.observation_names, iteration, "observation")
    return array


def _check_rewards(rewards: np.ndarray, iteration: int) -> None:
    _finite(rewards.reshape(-1, 1), ("reward",), iteration, "reward")


def _final_observations(
    infos: dict[str, Any], done: np.ndarray, info: EnvInfo, iteration: int
) -> np.ndarray:
    """Final observations as float32 `[N, obs]`, zero outside the mask, in either form."""
    result = np.zeros((len(done), info.observation_size), dtype=np.float32)
    if "final_obs" not in infos or "_final_obs" not in infos:
        if done.any():
            raise EnvironmentProblem(
                f"an episode ended at iteration {iteration} and infos has no final_obs"
            )
        return result
    mask = np.asarray(infos["_final_obs"], dtype=bool)
    _check_shape(mask, done.shape, iteration, "infos['_final_obs']")
    if (done & ~mask).any():
        row = int(np.argmax(done & ~mask))
        raise EnvironmentProblem(
            f"environment {row} ended at iteration {iteration} but is not in infos['_final_obs']"
        )
    raw = infos["final_obs"]
    if len(raw) != len(done):
        raise EnvironmentProblem(
            f"final_obs has {len(raw)} rows at iteration {iteration}, expected {len(done)}"
        )
    for row in np.flatnonzero(mask):
        final = _to_float32(raw[row])
        what = f"final observation of environment {row}"
        _check_shape(final, (info.observation_size,), iteration, what)
        result[row] = final
    _finite(result, info.observation_names, iteration, "final observation", rows=mask)
    return result


def _reward_terms(
    infos: dict[str, Any], info: EnvInfo, num_envs: int, iteration: int
) -> np.ndarray | None:
    if not info.reward_terms:
        return None
    if "reward_terms" not in infos:
        raise EnvironmentProblem(f"infos has no reward_terms at iteration {iteration}")
    terms = _to_float32(infos["reward_terms"])
    _check_shape(terms, (num_envs, len(info.reward_terms)), iteration, "reward terms")
    _finite(terms, info.reward_terms, iteration, "reward term")
    return terms
