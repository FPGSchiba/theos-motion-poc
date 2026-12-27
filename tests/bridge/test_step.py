"""One call steps the whole batch: every number, the spaces, and who owns the arrays."""

from __future__ import annotations

import itertools
import json
from collections.abc import Callable

import motion_bridge
import motion_bridge_standin
import numpy as np
import pytest
import standin_model as model
from gymnasium.spaces import Box
from gymnasium.vector import VectorEnv


# AC: MP-05.1
def test_one_call_steps_every_environment() -> None:
    """Every number of three steps of five environments is the expected one."""
    env = model.make(5)
    seeds = [model.episode_seed(7, index, 0) for index in range(5)]
    obs, infos = env.reset(seed=7)
    np.testing.assert_array_equal(
        obs, [model.observation(seed, 0, model.NO_ACTION) for seed in seeds]
    )
    assert infos == {}
    for step in range(1, 4):
        outputs = model.outputs(5, step)
        obs, rewards, terminations, truncations, infos = env.step(outputs)
        actions = model.scaled(outputs)
        terms = np.array([model.reward(action) for action in actions])
        expected = [
            model.observation(seed, step, action)
            for seed, action in zip(seeds, actions, strict=True)
        ]
        np.testing.assert_array_equal(obs, expected)
        np.testing.assert_array_equal(infos["reward_terms"], terms)
        np.testing.assert_array_equal(rewards, terms.astype(np.float64).sum(axis=1))
        assert not terminations.any()
        assert not truncations.any()


# AC: MP-05.1
def test_actions_are_clipped_and_scaled() -> None:
    """-1, 0 and 1 arrive as low, middle and high, and numbers beyond as the ends."""
    env = model.make(5)
    env.reset(seed=0)
    outputs = np.repeat(np.array([[-1], [0], [1], [-7], [7]], dtype=np.float32), 2, axis=1)
    obs, *_ = env.step(outputs)
    np.testing.assert_array_equal(obs[:, 5:], [[-2, 0], [0, 5], [2, 10], [-2, 0], [2, 10]])


# AC: MP-05.1
def test_spaces_and_attributes_follow_the_layout() -> None:
    """Sizes, spaces, types and attributes are those of the layout text."""
    env = model.make(3, threads=2)
    layout = json.loads(env.layout_json)
    assert (layout["name"], layout["layout_version"]) == ("standin", 1)
    terms = layout["observations"] + layout["actions"]
    assert [(term["name"], term["size"], term["unit"]) for term in terms] == [
        ("seed", 4, "1"),
        ("step", 1, "1"),
        ("action", 2, "N"),
        ("push", 2, "N"),
    ]
    assert all(term["description"].startswith("Synthetic") for term in terms)
    observation_size = sum(term["size"] for term in layout["observations"])
    action_size = sum(term["size"] for term in layout["actions"])

    assert isinstance(env, VectorEnv)
    assert env.single_observation_space == Box(-np.inf, np.inf, (observation_size,), np.float32)
    assert env.single_action_space == Box(-1.0, 1.0, (action_size,), np.float32)
    assert env.observation_space == Box(-np.inf, np.inf, (3, observation_size), np.float32)
    assert env.action_space == Box(-1.0, 1.0, (3, action_size), np.float32)
    assert (env.num_envs, env.threads) == (3, 2)
    assert env.physics_json is None
    assert env.reward_terms == ("alive", "effort")
    assert env.base_seed is None

    obs, _ = env.reset(seed=11)
    assert env.base_seed == 11
    assert obs in env.observation_space
    obs, rewards, terminations, truncations, infos = env.step(env.action_space.sample())
    assert obs in env.observation_space
    assert (rewards.shape, rewards.dtype) == ((3,), np.float64)
    assert (terminations.shape, terminations.dtype) == ((3,), np.bool_)
    assert (truncations.shape, truncations.dtype) == ((3,), np.bool_)
    assert (infos["reward_terms"].shape, infos["reward_terms"].dtype) == ((3, 2), np.float32)


# AC: MP-05.1
def test_the_physics_settings_come_through_as_json() -> None:
    """With `"physics": true` the stand-in reports fixed synthetic settings, key by key."""
    env = model.make(2, physics=True)
    assert env.physics_json is not None
    assert json.loads(env.physics_json) == {
        "rapier_version": "0.0.0-synthetic",
        "features": ["dim3", "f32", "std"],
        "steps_per_second": 60,
        "gravity": [0.0, -9.5, 0.0],
        "joints": "Impulse",
        "solver_iterations": 8,
        "internal_pgs_iterations": 1,
        "stabilization_iterations": 2,
        "warmstart_joints": True,
        "max_ccd_substeps": 3,
    }
    assert model.make(2, physics=False).physics_json is None


# AC: MP-05.1
def test_rewards_are_summed_in_float64() -> None:
    """The reward is the float64 sum of the float32 terms, which a float32 sum would not give."""
    env = model.make(1)
    env.reset(seed=1)
    _, rewards, _, _, infos = env.step(np.array([[0.01, -0.99]], dtype=np.float32))
    terms = infos["reward_terms"][0]
    assert terms.dtype == np.float32
    assert rewards[0] == sum(float(term) for term in terms)
    assert float(np.sum(terms, dtype=np.float32)) != rewards[0]


# AC: MP-05.1
def test_arrays_of_earlier_steps_never_change() -> None:
    """What a step returned stays as it was, and no two arrays share memory."""
    env = model.make(4, terminate_after=[1, 2, 3, None])
    obs, _ = env.reset(seed=3)
    kept = [obs]
    copies = [obs.copy()]
    for step in range(10):
        *arrays, infos = env.step(model.outputs(4, step))
        arrays += [value for value in infos.values() if isinstance(value, np.ndarray)]
        kept += arrays
        copies += [array.copy() for array in arrays]
    for array, copy in zip(kept, copies, strict=True):
        np.testing.assert_array_equal(array, copy)
    assert not any(np.shares_memory(a, b) for a, b in itertools.combinations(kept, 2))


def _fortran(actions: np.ndarray) -> np.ndarray:
    return np.asfortranarray(actions)


def _strided(actions: np.ndarray) -> np.ndarray:
    wide = np.full((actions.shape[0] * 2, actions.shape[1] * 3), np.nan, dtype=np.float32)
    wide[::2, ::3] = actions
    return wide[::2, ::3]


def _backwards(actions: np.ndarray) -> np.ndarray:
    return actions[::-1, ::-1].copy()[::-1, ::-1]


def _unaligned(actions: np.ndarray) -> np.ndarray:
    raw = np.zeros(actions.nbytes + 1, dtype=np.uint8)
    view = raw[1:].view(np.float32).reshape(actions.shape)
    view[...] = actions
    return view


def _read_only(actions: np.ndarray) -> np.ndarray:
    copy = actions.copy()
    copy.flags.writeable = False
    return copy


# AC: MP-05.1
@pytest.mark.parametrize("num_envs", [1, 4])
@pytest.mark.parametrize("arrange", [_fortran, _strided, _backwards, _unaligned, _read_only])
def test_any_memory_layout_of_actions_is_accepted(
    arrange: Callable[[np.ndarray], np.ndarray], num_envs: int
) -> None:
    """The order of the numbers in memory makes no difference, and they are not changed."""
    env = model.make(num_envs)
    env.reset(seed=0)
    outputs = model.outputs(num_envs, 1)
    arranged = arrange(outputs)
    obs, *_ = env.step(arranged)
    np.testing.assert_array_equal(obs[:, 5:], model.scaled(outputs))
    np.testing.assert_array_equal(arranged, outputs)


# AC: MP-05.1
def test_actions_of_the_wrong_shape_step_nothing() -> None:
    """Two rows of three are not three rows of two, although the numbers are as many."""
    env = model.make(3)
    env.reset(seed=0)
    with pytest.raises(ValueError, match=r"\[2, 3\].*\[3, 2\]"):
        env.step(np.zeros((2, 3), dtype=np.float32))
    obs, *_ = env.step(np.zeros((3, 2), dtype=np.float32))
    np.testing.assert_array_equal(obs[:, 4], [1, 1, 1])


# AC: MP-05.1
def test_the_shipped_module_has_only_its_own_tasks() -> None:
    """The stand-in is not in the shipped module, and the message lists what is."""
    known = r"`standin`.*known tasks are `standing`, `imitation`, `strike`$"
    with pytest.raises(ValueError, match=known):
        motion_bridge.make("standin", 1)


# AC: MP-05.1
def test_an_unknown_task_lists_the_known_ones() -> None:
    """The message names the task that was asked for and those there are."""
    with pytest.raises(ValueError, match=r"`standing`.*`standin`"):
        motion_bridge_standin.make("standing", 1)


# AC: MP-05.5
def test_the_bridge_builds_resets_and_steps_here() -> None:
    """On whatever system this runs, the default number of threads steps a batch."""
    env = model.make(64)
    assert env.threads >= 1
    obs, _ = env.reset(seed=1)
    assert obs.shape == (64, model.OBSERVATION_SIZE)
    obs, *_ = env.step(np.zeros((64, model.ACTION_SIZE), dtype=np.float32))
    np.testing.assert_array_equal(obs[:, 4], np.ones(64))
    env.close()
