"""Tests of the learner on rsl_rl (§4.2, §5.2 and §6.2 of the P06 spec)."""

from __future__ import annotations

import ast
import copy
import io
import itertools
from pathlib import Path
from typing import Any

import motion_trainer
import numpy as np
import pytest
import torch
from learner_tools import (
    ACTIONS,
    OBS,
    PPO,
    assert_finite,
    assert_same,
    make,
    random_observations,
    random_rollout,
    step_of,
)
from motion_trainer.config import ConfigError
from motion_trainer.ppo import resolve_device


# AC: MP-06.1
def test_advantages_match_values_worked_out_by_hand() -> None:
    learner = make(num_envs=2, steps=3, gamma=0.5, lam=0.25)
    # V(s) is the first observation, so every value below can be read off `first`.
    learner.algorithm.critic.forward = lambda obs, **_: obs["policy"][:, :1]

    def rows(*first: float) -> np.ndarray:
        return np.array([[value, 0, 0] for value in first], np.float32)

    learner.act(rows(1, 2))
    learner.record(step_of(rows(2, 4), [1, 1]), 1.0)
    learner.act(rows(2, 4))
    learner.record(
        step_of(
            rows(4, 6),
            [3, 1],
            done=np.array([True, True]),
            timed_out=np.array([False, True]),
            final_observations=rows(1e6, 20),
        ),
        1.0,
    )
    learner.act(rows(4, 6))
    learner.record(step_of(rows(8, 10), [3, 2]), 1.0)
    learner.update(rows(8, 10))

    # delta = r + 0.5 * V(next) - V(s);  A = delta + 0.5 * 0.25 * A(next);  return = A + V(s)
    #
    # Environment 0, values 1, 2 | 4, 8, terminates in step 1 (no value after it):
    #   step 2: delta = 3 + 0.5 * 8 - 4 = 3    A = 3                      return 7
    #   step 1: delta = 3 - 2 = 1              A = 1                      return 3
    #   step 0: delta = 1 + 0.5 * 2 - 1 = 1    A = 1 + 0.125 * 1 = 1.125  return 2.125
    # Environment 1, values 2, 4 | 6, 10, cut off in step 1 where V(final_obs) = 20:
    #   step 2: delta = 2 + 0.5 * 10 - 6 = 1   A = 1                      return 7
    #   step 1: delta = 1 + 0.5 * 20 - 4 = 7   A = 7                      return 11
    #   step 0: delta = 1 + 0.5 * 4 - 2 = 1    A = 1 + 0.125 * 7 = 1.875  return 3.875
    expected = torch.tensor([[2.125, 3.875], [3.0, 11.0], [7.0, 7.0]])
    torch.testing.assert_close(learner.algorithm.storage.returns.squeeze(-1), expected)


# AC: MP-06.1
@pytest.mark.parametrize("beyond_the_range", [True, False])
def test_the_clipped_loss_is_flat_outside_the_range(
    beyond_the_range: bool, monkeypatch: pytest.MonkeyPatch
) -> None:
    learner = make(epochs=1, minibatches=1, value_coef=0.0, entropy_coef=0.0)
    algorithm = learner.algorithm
    compute_returns = algorithm.compute_returns

    def compute_and_shift(obs: Any) -> None:
        compute_returns(obs)
        assert (algorithm.storage.advantages != 0).all()
        # The ratio becomes e where the advantage is positive and 1/e where it is negative: the
        # policy has already moved further than the clip range in the rewarded direction.
        algorithm.storage.actions_log_prob -= algorithm.storage.advantages.sign()

    if beyond_the_range:
        monkeypatch.setattr(algorithm, "compute_returns", compute_and_shift)
    before = [p.detach().clone() for p in algorithm.actor.parameters()]
    random_rollout(learner, random_observations(6, 4))
    unchanged = all(
        torch.equal(old, new) for old, new in zip(before, algorithm.actor.parameters(), strict=True)
    )
    assert unchanged is beyond_the_range


# AC: MP-06.1
def test_the_normaliser_matches_known_data() -> None:
    learner = make()
    spread, offset = np.array([0.1, 1, 50], np.float32), np.array([5, -2, 300], np.float32)
    rollouts = [random_observations(6, 4, seed) * spread + offset * (seed + 1) for seed in (0, 1)]
    for observations in rollouts:
        random_rollout(learner, observations)
    # The last observation of a rollout belongs to the next one, so it is not counted.
    seen = np.concatenate([o[:-1].reshape(-1, OBS) for o in rollouts]).astype(np.float64)
    for model in (learner.algorithm.actor, learner.algorithm.critic):
        np.testing.assert_allclose(model.obs_normalizer.mean.numpy(), seen.mean(0), rtol=1e-4)
        np.testing.assert_allclose(model.obs_normalizer.std.numpy(), seen.std(0), rtol=1e-4)


EXTREMES = (-1e6, -1e4, 1e4, 1e6)


# AC: MP-06.1
@pytest.mark.parametrize(("alpha", "beta"), list(itertools.product(EXTREMES, EXTREMES)))
def test_actions_stay_inside_for_extreme_outputs(alpha: float, beta: float) -> None:
    learner = make(num_envs=1000)
    with torch.no_grad():
        bias = learner.algorithm.actor.mlp.output_layer.bias
        bias[:ACTIONS] = alpha
        bias[ACTIONS:] = beta
    observations = random_observations(0, 1000)[0]
    with torch.inference_mode():
        mean = learner.policy()(torch.as_tensor(observations)).numpy()
    for actions in (learner.act(observations), mean):
        assert actions.shape == (1000, ACTIONS)
        assert np.isfinite(actions).all()
        assert (np.abs(actions) <= 1).all()


def test_reward_scale_reaches_the_learner_only() -> None:
    learner = make(num_envs=2, steps=1, minibatches=1)
    observations = random_observations(1, 2)
    step = step_of(observations[1], [10.0, -4.0])
    learner.act(observations[0])
    learner.record(step, 0.1)
    torch.testing.assert_close(
        learner.algorithm.storage.rewards.flatten(), torch.tensor([1.0, -0.4])
    )
    np.testing.assert_array_equal(step.rewards, [10.0, -4.0])


def test_the_environment_may_reuse_its_arrays() -> None:
    learner = make(num_envs=2, steps=1, minibatches=1)
    observations = random_observations(1, 2)
    now = observations[0].copy()
    actions = learner.act(now)
    played = actions.copy()
    now[:] = 0
    actions[:] = 0
    learner.record(step_of(observations[1], [1.0, 1.0]), 1.0)
    storage = learner.algorithm.storage
    np.testing.assert_array_equal(storage.observations["policy"][0].numpy(), observations[0])
    np.testing.assert_array_equal(storage.actions[0].numpy(), played)


def test_an_observation_that_never_changes_gives_finite_numbers() -> None:
    learner = make()
    observations = random_observations(6, 4)
    observations[..., 1] = 3.0
    for seed in range(3):
        assert_finite(learner, random_rollout(learner, observations, seed))
    assert np.isfinite(learner.act(observations[0])).all()


def test_one_environment_learns() -> None:
    learner = make(num_envs=1, steps=32, gamma=0.0, learning_rate=3e-3)
    observations = np.ones((1, OBS), np.float32)
    first = learner.policy()(torch.as_tensor(observations))[0, 0].item()
    for _ in range(30):
        for _ in range(32):
            actions = learner.act(observations)
            learner.record(step_of(observations, actions[:, 0]), 1.0)
        assert_finite(learner, learner.update(observations))
    last = learner.policy()(torch.as_tensor(observations))[0, 0].item()
    assert last > first + 0.3, "the reward is the first action, so it has to grow"


def test_uneven_minibatches_use_every_sample(monkeypatch: pytest.MonkeyPatch) -> None:
    learner = make(num_envs=3, steps=5, epochs=2, minibatches=4)
    storage = learner.algorithm.storage
    batches: list[list[float]] = []
    generator = storage.mini_batch_generator

    def watched(*args: Any) -> Any:
        for batch in generator(*args):
            batches.append(batch.observations["policy"][:, 0].tolist())
            yield batch

    monkeypatch.setattr(storage, "mini_batch_generator", watched)
    observations = random_observations(5, 3)
    observations[..., 0] = np.arange(18).reshape(6, 3)
    assert_finite(learner, random_rollout(learner, observations))
    assert len(batches) == 8
    for epoch in (batches[:4], batches[4:]):
        assert sorted(itertools.chain(*epoch)) == list(range(15))


def test_state_survives_a_round_trip() -> None:
    learner = make(seed=1)
    for seed in range(3):
        random_rollout(learner, random_observations(6, 4, seed), seed)
    assert learner.algorithm.learning_rate != PPO.learning_rate, "the rate has to have adapted"
    file = io.BytesIO()
    torch.save(learner.state(), file)
    file.seek(0)
    restored = make(seed=2)
    restored.load(torch.load(file, weights_only=True))
    assert_same(restored.state(), learner.state())
    assert restored.algorithm.learning_rate == learner.algorithm.learning_rate

    results = []
    for each in (learner, restored):
        torch.manual_seed(7)
        results.append(random_rollout(each, random_observations(6, 4, 9), 9))
    assert results[0] == results[1]
    assert_same(restored.state(), learner.state())


def test_loading_shares_nothing_with_the_given_state() -> None:
    learner = make(seed=1)
    random_rollout(learner, random_observations(6, 4))
    state = copy.deepcopy(learner.state())
    before = copy.deepcopy(state)
    restored = make(seed=2)
    restored.load(state)
    random_rollout(restored, random_observations(6, 4, 1), 1)
    assert_same(state, before)


@pytest.mark.parametrize("played", [0, 5])
def test_an_update_needs_a_full_rollout(played: int) -> None:
    learner = make(steps=6)
    observations = random_observations(6, 4)
    random_rollout(learner, observations)  # leaves rows that rsl_rl would learn from again
    for now, following in itertools.pairwise(observations[: played + 1]):
        learner.act(now)
        learner.record(step_of(following, np.zeros(4)), 1.0)
    with pytest.raises(RuntimeError, match=f"{played} of 6 steps"):
        learner.update(observations[-1])


def test_the_policy_is_a_copy_that_gives_the_mean_action() -> None:
    learner = make()
    observations = random_observations(6, 4)
    random_rollout(learner, observations)
    policy = learner.policy()
    assert not policy.training
    batch = torch.as_tensor(observations[0])
    before = policy(batch).detach()
    learner.act(observations[0])
    torch.testing.assert_close(before, learner.algorithm.actor.output_mean, rtol=0, atol=1e-6)
    random_rollout(learner, observations, seed=1)
    assert torch.equal(policy(batch), before)


def test_a_missing_device_is_an_error(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(torch.cuda, "is_available", lambda: False)
    with pytest.raises(ConfigError, match="cuda"):
        resolve_device("cuda")
    assert resolve_device("cpu") == torch.device("cpu")


def test_only_ppo_imports_rsl_rl() -> None:
    package = Path(motion_trainer.__file__).parent
    importers = set()
    for path in package.rglob("*.py"):
        for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
            if isinstance(node, ast.Import):
                names = [alias.name for alias in node.names]
            elif isinstance(node, ast.ImportFrom):
                names = [node.module or ""]
            else:
                continue
            if {name.partition(".")[0] for name in names} & {"rsl_rl", "tensordict"}:
                importers.add(path.relative_to(package).as_posix())
    assert importers == {"ppo.py"}
