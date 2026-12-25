"""Ends of episodes and restarts in the same step, as Gymnasium defines them."""

from __future__ import annotations

import numpy as np
import pytest
import standin_model as model
from gymnasium.error import ResetNeeded
from gymnasium.vector import AutoresetMode
from gymnasium.wrappers.vector import RecordEpisodeStatistics

SEED = 7


def _first(environment: int, episode: int) -> np.ndarray:
    """Return the first observation of an episode."""
    return model.observation(model.episode_seed(SEED, environment, episode), 0, model.NO_ACTION)


# AC: MP-05.2
def test_an_ended_episode_restarts_in_the_same_step() -> None:
    """The step that ends an episode gives its last observation and the next one's first."""
    env = model.make(2, terminate_after=[2, None])
    env.reset(seed=SEED)
    env.step(model.outputs(2, 1))
    outputs = model.outputs(2, 2)
    obs, rewards, terminations, truncations, infos = env.step(outputs)
    actions = model.scaled(outputs)
    last = [
        model.observation(model.episode_seed(SEED, index, 0), 2, actions[index])
        for index in range(2)
    ]
    np.testing.assert_array_equal(obs, [_first(0, 1), last[1]])
    np.testing.assert_array_equal(infos["final_obs"][0], last[0])
    assert (infos["final_obs"].shape, infos["final_obs"].dtype) == ((2, 7), np.float32)
    assert infos["_final_obs"].dtype == np.bool_
    np.testing.assert_array_equal(infos["_final_obs"], [True, False])
    np.testing.assert_array_equal(terminations, [True, False])
    np.testing.assert_array_equal(truncations, [False, False])
    # The rewards are those of the step that ended the episode.
    terms = np.array([model.reward(action) for action in actions])
    np.testing.assert_array_equal(infos["reward_terms"], terms)
    np.testing.assert_array_equal(rewards, terms.astype(np.float64).sum(axis=1))

    outputs = model.outputs(2, 3)
    obs, _, terminations, _, _ = env.step(outputs)
    expected = model.observation(model.episode_seed(SEED, 0, 1), 1, model.scaled(outputs)[0])
    np.testing.assert_array_equal(obs[0], expected)
    assert not terminations.any()


# AC: MP-05.2
def test_termination_and_truncation_in_different_environments() -> None:
    """Each end sets its own flag, both restart, and a step with both ends is a termination."""
    env = model.make(4, terminate_after=[2, None, 2, None], truncate_after=[None, 2, 2, None])
    env.reset(seed=SEED)
    env.step(model.outputs(4, 1))
    outputs = model.outputs(4, 2)
    obs, _, terminations, truncations, infos = env.step(outputs)
    np.testing.assert_array_equal(terminations, [True, False, True, False])
    np.testing.assert_array_equal(truncations, [False, True, False, False])
    np.testing.assert_array_equal(infos["_final_obs"], [True, True, True, False])
    for index in range(3):
        np.testing.assert_array_equal(obs[index], _first(index, 1))
        seed = model.episode_seed(SEED, index, 0)
        np.testing.assert_array_equal(
            infos["final_obs"][index], model.observation(seed, 2, model.scaled(outputs)[index])
        )


# AC: MP-05.2
def test_a_step_without_an_end_has_no_final_obs() -> None:
    """Neither key of the last observation is there; the reward terms and their mask are."""
    env = model.make(2, truncate_after=2)
    env.reset(seed=SEED)
    *_, infos = env.step(model.outputs(2, 1))
    assert set(infos) == {"reward_terms", "_reward_terms"}
    assert infos["_reward_terms"].dtype == np.bool_
    np.testing.assert_array_equal(infos["_reward_terms"], [True, True])
    *_, infos = env.step(model.outputs(2, 2))
    assert set(infos) == {"reward_terms", "_reward_terms", "final_obs", "_final_obs"}
    np.testing.assert_array_equal(infos["_reward_terms"], [True, True])


# AC: MP-05.2
def test_reset_has_no_reward_terms() -> None:
    """A reset has no infos, also when it interrupts episodes."""
    env = model.make(2)
    assert env.reset(seed=SEED)[1] == {}
    env.step(model.outputs(2, 1))
    assert env.reset(seed=SEED)[1] == {}


# AC: MP-05.2
def test_an_episode_that_ends_in_its_first_step_every_time() -> None:
    """Every step ends an episode, and every one has its own seed."""
    env = model.make(1, terminate_after=1)
    env.reset(seed=SEED)
    for episode in range(4):
        outputs = model.outputs(1, episode)
        obs, _, terminations, _, infos = env.step(outputs)
        assert terminations.all()
        np.testing.assert_array_equal(obs[0], _first(0, episode + 1))
        seed = model.episode_seed(SEED, 0, episode)
        np.testing.assert_array_equal(
            infos["final_obs"][0], model.observation(seed, 1, model.scaled(outputs)[0])
        )


# AC: MP-05.2
def test_step_before_reset_raises_reset_needed() -> None:
    """The first call must be a reset, and the batch is usable afterwards."""
    env = model.make(1)
    with pytest.raises(ResetNeeded):
        env.step(model.outputs(1, 1))
    env.reset(seed=SEED)
    obs, *_ = env.step(model.outputs(1, 1))
    assert obs[0, 4] == 1


# AC: MP-05.2
def test_the_autoreset_mode_is_same_step() -> None:
    """Wrappers and trainers read the mode from the metadata."""
    assert model.make(1).metadata["autoreset_mode"] is AutoresetMode.SAME_STEP


# AC: MP-05.2
def test_record_episode_statistics_counts_returns_and_lengths() -> None:
    """Gymnasium's own wrapper gives the return and the length of three episodes."""
    env = RecordEpisodeStatistics(model.make(1, truncate_after=3))
    env.reset(seed=SEED)
    returns = []
    for episode in range(3):
        total = 0.0
        for step in range(3):
            outputs = model.outputs(1, 3 * episode + step)
            total += float(model.reward(model.scaled(outputs)[0]).astype(np.float64).sum())
            *_, infos = env.step(outputs)
            assert ("episode" in infos) == (step == 2)
        assert infos["episode"]["r"][0] == total
        assert infos["episode"]["l"][0] == 3
        returns.append(total)
    assert list(env.return_queue) == returns
    assert len(set(returns)) == 3
    assert list(env.length_queue) == [3, 3, 3]
    assert env.episode_count == 3
