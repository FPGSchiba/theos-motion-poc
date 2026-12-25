"""What Python sees when arguments are refused and environments fail."""

from __future__ import annotations

from collections.abc import Callable
from typing import Any

import motion_bridge
import motion_bridge_standin
import numpy as np
import pytest
import standin_model as model

SEED = 7
N = 3


class _LikeATensor:
    """Not an array, but NumPy can make one of it, as of a PyTorch tensor."""

    def __array__(self, dtype: Any = None, copy: bool | None = None) -> np.ndarray:
        return np.zeros((N, 2), dtype=np.float32)


def _started(**config: Any) -> motion_bridge.BridgeVectorEnv:
    """Return a batch that has made one step."""
    env = model.make(N, **config)
    env.reset(seed=SEED)
    env.step(model.outputs(N, 1))
    return env


def _assert_untouched(env: motion_bridge.BridgeVectorEnv) -> None:
    """Assert that a batch of `_started` goes on as if nothing had happened since."""
    assert env.base_seed == SEED
    outputs = model.outputs(N, 2)
    obs, *_ = env.step(outputs)
    expected, *_ = _started().step(outputs)
    np.testing.assert_array_equal(obs, expected)


def _caught(call: Callable[[], object]) -> Exception:
    """Return what `except Exception` catches; a `PanicException` would pass through it."""
    try:
        call()
    except Exception as error:
        return error
    pytest.fail("nothing was raised")


# AC: MP-05.1
@pytest.mark.parametrize(
    ("actions", "error", "text"),
    [
        ([[np.float32(0)] * 2] * N, TypeError, "NumPy array, not list"),
        (None, TypeError, "NumPy array, not NoneType"),
        (_LikeATensor(), TypeError, "NumPy array, not _LikeATensor"),
        (np.zeros((N, 2), dtype=np.float64), TypeError, "float32, not float64"),
        (np.zeros((N, 2), dtype=np.int32), TypeError, "float32, not int32"),
        (np.zeros((N, 2), dtype=">f4"), TypeError, "float32, not >f4"),
        (np.zeros(N, dtype=np.float32), ValueError, r"\[3\].*\[3, 2\]"),
        (np.zeros((N, 3), dtype=np.float32), ValueError, r"\[3, 3\].*\[3, 2\]"),
        (np.zeros((0, 2), dtype=np.float32), ValueError, r"\[0, 2\].*\[3, 2\]"),
    ],
    ids=["list", "None", "tensor", "float64", "int32", ">f4", "[N]", "[N, 3]", "[0, 2]"],
)
def test_actions_that_are_refused(actions: Any, error: type[Exception], text: str) -> None:
    """Nothing is converted, the message says what came, and nothing is stepped."""
    env = _started()
    with pytest.raises(error, match=text):
        env.step(actions)
    _assert_untouched(env)


# AC: MP-05.1
@pytest.mark.parametrize("value", [np.nan, np.inf, -np.inf])
def test_a_non_finite_action_names_environment_and_component(value: float) -> None:
    """The first one is named, and no environment is stepped, also not those before it."""
    env = _started()
    outputs = model.outputs(N, 2)
    outputs[1, 1] = value
    outputs[2, 0] = value
    with pytest.raises(ValueError, match=r"environment 1 .*`push`.*`y`"):
        env.step(outputs)
    _assert_untouched(env)


# AC: MP-05.2
@pytest.mark.parametrize("kind", ["error", "panic", "nan_observation", "nan_reward"])
def test_a_failed_environment_names_itself(kind: str) -> None:
    """Environment, episode seed, step and the cause or the term are in the text."""
    causes = {
        "error": "a fault of the stand-in",
        "panic": "panicked: a panic of the stand-in",
        "nan_observation": "the observation is not finite in term `step`, component `count`",
        "nan_reward": "the reward is not finite in term `effort`",
    }
    env = _started(faults=[{"env": 1, "step": 2, "kind": kind}])
    error = _caught(lambda: env.step(model.outputs(N, 2)))
    assert isinstance(error, motion_bridge.EnvironmentFailed)
    seed = model.episode_seed(SEED, 1, 0)
    assert str(error) == f"environment 1, episode seed {seed}, step 2: {causes[kind]}"


# AC: MP-05.2
def test_two_failures_in_one_step_report_the_lowest_environment() -> None:
    """Neither the order of the faults nor the threads decide which one is reported."""
    faults = [{"env": 2, "step": 2, "kind": "panic"}, {"env": 1, "step": 2, "kind": "error"}]
    env = _started(threads=3, faults=faults)
    with pytest.raises(motion_bridge.EnvironmentFailed, match=r"^environment 1, .*a fault"):
        env.step(model.outputs(N, 2))


# AC: MP-05.2
def test_a_failure_in_the_automatic_reset() -> None:
    """The failed episode is the next one, in its step 0."""
    faults = [{"env": 1, "step": 0, "kind": "error", "reset": 2}]
    env = _started(terminate_after=2, faults=faults)
    seed = model.episode_seed(SEED, 1, 1)
    with pytest.raises(
        motion_bridge.EnvironmentFailed, match=f"^environment 1, episode seed {seed}, step 0: "
    ):
        env.step(model.outputs(N, 2))


# AC: MP-05.2
def test_step_fails_until_the_next_reset() -> None:
    """Every step repeats the first failure, and a reset ends that."""
    env = _started(faults=[{"env": 1, "step": 2, "kind": "error"}])
    first = _caught(lambda: env.step(model.outputs(N, 2)))
    for _ in range(2):
        with pytest.raises(motion_bridge.EnvironmentFailed, match="needs a reset") as caught:
            env.step(model.outputs(N, 2))
        assert str(caught.value).endswith(str(first))
    env.reset()
    obs, *_ = env.step(model.outputs(N, 1))
    np.testing.assert_array_equal(obs[:, 4], np.ones(N))


# AC: MP-05.2
@pytest.mark.parametrize("seed", [None, 5])
def test_reset_after_a_failure(seed: int | None) -> None:
    """Without a seed the next episodes start, with one the first ones of that seed."""
    env = _started(faults=[{"env": 1, "step": 2, "kind": "panic"}])
    with pytest.raises(motion_bridge.EnvironmentFailed):
        env.step(model.outputs(N, 2))
    obs, infos = env.reset(seed=seed)
    base, episode = (SEED, 1) if seed is None else (seed, 0)
    expected = [
        model.observation(model.episode_seed(base, index, episode), 0, model.NO_ACTION)
        for index in range(N)
    ]
    np.testing.assert_array_equal(obs, expected)
    assert infos == {}
    assert env.base_seed == base


# AC: MP-05.2
@pytest.mark.parametrize(
    ("config", "text"),
    [
        ("no JSON", "the config is not valid"),
        ('{"unknown": 1}', "unknown field `unknown`"),
        ('{"terminate_after": [1, 2]}', "none for environment 2"),
    ],
    ids=["no JSON", "unknown key", "short list"],
)
def test_a_bad_config_is_a_value_error(config: str, text: str) -> None:
    """The message is that of the task."""
    with pytest.raises(ValueError, match=text):
        motion_bridge_standin.make("standin", N, config)


# AC: MP-05.2
@pytest.mark.parametrize("make", [motion_bridge.make, motion_bridge_standin.make])
@pytest.mark.parametrize("name", ["num_envs", "threads"])
@pytest.mark.parametrize("count", [0, -1, True, 1.5, "1", 2**64], ids=repr)
def test_counts_that_are_refused(
    make: Callable[..., motion_bridge.BridgeVectorEnv], name: str, count: Any
) -> None:
    """A count is a whole number from 1, and the message names the argument."""
    with pytest.raises(ValueError, match=f"^{name} must be a whole number"):
        make("standin", **({"num_envs": 1} | {name: count}))


# AC: MP-05.2
def test_counts_may_be_numpy_integers() -> None:
    """A count that was computed with NumPy needs no conversion."""
    env = motion_bridge_standin.make("standin", np.int64(2), threads=np.uint8(1))
    assert (env.num_envs, env.threads) == (2, 1)


# AC: MP-05.2
def test_options_are_refused() -> None:
    """Same-step restarts need no `reset_mask`; no options and empty ones are fine."""
    env = _started()
    with pytest.raises(ValueError, match="reset_mask"):
        env.reset(seed=1, options={"reset_mask": np.ones(N, dtype=np.bool_)})
    _assert_untouched(env)
    for options in (None, {}):
        env.reset(seed=1, options=options)
        assert env.base_seed == 1


# AC: MP-05.2
def test_both_modules_raise_the_same_class() -> None:
    """The stand-in has its own copy of the native class, but not of the exception."""
    env = _started(faults=[{"env": 0, "step": 2, "kind": "error"}])
    assert type(env._native) is not motion_bridge._native.NativeBatch
    error = _caught(lambda: env.step(model.outputs(N, 2)))
    assert type(error) is motion_bridge.EnvironmentFailed
