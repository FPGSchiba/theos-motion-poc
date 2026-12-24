"""Seeds given from Python make episodes reproducible, bit for bit."""

from __future__ import annotations

from typing import Any

import numpy as np
import pytest
import standin_model as model
from motion_bridge import BridgeVectorEnv

SEED = 7
STEPS = 60


def _trace(env: BridgeVectorEnv, seed: int | None) -> list[dict[str, np.ndarray]]:
    """Return every array of a reset and `STEPS` steps, by name."""
    obs, _ = env.reset(seed=seed)
    trace = [{"obs": obs}]
    for step in range(STEPS):
        obs, rewards, terminations, truncations, infos = env.step(model.outputs(env.num_envs, step))
        named = {"obs": obs, "rewards": rewards, "term": terminations, "trunc": truncations}
        trace.append(named | infos)
    return trace


def _bits(trace: list[dict[str, np.ndarray]], rows: int | None = None) -> list[dict[str, bytes]]:
    """Return the bytes of every array, of all environments or of the first `rows`."""
    return [{name: array[:rows].tobytes() for name, array in step.items()} for step in trace]


def _first(base_seed: int, episodes: list[int]) -> list[np.ndarray]:
    """Return the first observations when environment i starts `episodes[i]`."""
    return [
        model.observation(model.episode_seed(base_seed, index, episode), 0, model.NO_ACTION)
        for index, episode in enumerate(episodes)
    ]


# AC: MP-05.4
@pytest.mark.parametrize("threads", [1, 8])
def test_the_same_seed_gives_the_same_bits(threads: int) -> None:
    """Every array is equal over several episodes, whatever the number of threads."""
    config = {"terminate_after": [1, 7, None, 20, None], "truncate_after": [None, 5, 9, None, None]}
    reference = _trace(model.make(5, threads=1, **config), SEED)
    assert sum(int(step["term"].sum() + step["trunc"].sum()) for step in reference[1:]) > 10
    env = model.make(5, threads=threads, **config)
    assert _bits(_trace(env, SEED)) == _bits(reference)
    # The same batch again, after other episodes.
    assert _bits(_trace(env, SEED)) == _bits(reference)


# AC: MP-05.4
def test_an_environment_has_the_same_episodes_in_a_larger_batch() -> None:
    """The first three of ten environments give what three alone give."""
    small = _trace(model.make(3, terminate_after=7), SEED)
    large = _trace(model.make(10, terminate_after=7), SEED)
    assert _bits(large, rows=3) == _bits(small)


# AC: MP-05.4
def test_another_seed_gives_other_episodes() -> None:
    """No environment starts any of its episodes with the numbers of the other seed."""
    one, other = (_trace(model.make(3, terminate_after=7), seed) for seed in (1, 2))
    for a, b in zip(one, other, strict=True):
        assert (a["obs"][:, :4] != b["obs"][:, :4]).any(axis=1).all()


# AC: MP-05.4
def test_reset_without_a_seed_goes_on() -> None:
    """Every environment starts its own next episode of the same base seed."""
    env = model.make(2, terminate_after=[1, None])
    env.reset(seed=SEED)
    env.step(model.outputs(2, 1))
    obs, _ = env.reset()
    np.testing.assert_array_equal(obs, _first(SEED, [2, 1]))
    obs, _ = env.reset()
    np.testing.assert_array_equal(obs, _first(SEED, [3, 2]))
    assert env.base_seed == SEED


# AC: MP-05.4
def test_a_first_reset_without_a_seed_draws_one() -> None:
    """The seed that was drawn can be read, differs by batch and repeats the episodes."""
    env, other = model.make(2), model.make(2)
    drawn, _ = env.reset()
    other.reset()
    seed = env.base_seed
    assert isinstance(seed, int)
    assert 0 <= seed < 2**64
    assert other.base_seed != seed
    np.testing.assert_array_equal(drawn, _first(seed, [0, 0]))
    obs, _ = env.reset(seed=seed)
    np.testing.assert_array_equal(obs, drawn)


# AC: MP-05.4
@pytest.mark.parametrize(
    "seed", [0, 2**64 - 1, np.uint64(2**64 - 1), np.uint64(3), np.int32(3)], ids=repr
)
def test_seeds_at_the_ends(seed: Any) -> None:
    """The whole range is accepted, and so are the integers of NumPy."""
    env = model.make(2)
    obs, _ = env.reset(seed=seed)
    np.testing.assert_array_equal(obs, _first(int(seed), [0, 0]))
    assert env.base_seed == int(seed)


# AC: MP-05.4
@pytest.mark.parametrize(
    ("seed", "error"),
    [
        (-1, ValueError),
        (2**64, ValueError),
        (True, ValueError),
        (np.True_, ValueError),
        (1.0, ValueError),
        ("1", ValueError),
        ([1, 2], TypeError),
        ((1,), TypeError),
        (np.array([1]), TypeError),
    ],
    ids=repr,
)
def test_seeds_that_are_refused(seed: Any, error: type[Exception]) -> None:
    """The message names the seed, and the batch goes on as if it had not been asked."""
    env = model.make(2)
    with pytest.raises(error, match=r"^seed must be"):
        env.reset(seed=seed)
    assert env.base_seed is None
    env.reset(seed=SEED)
    with pytest.raises(error, match=r"^seed must be"):
        env.reset(seed=seed)
    assert env.base_seed == SEED
    outputs = model.outputs(2, 1)
    obs, *_ = env.step(outputs)
    untouched = model.make(2)
    untouched.reset(seed=SEED)
    np.testing.assert_array_equal(obs, untouched.step(outputs)[0])
