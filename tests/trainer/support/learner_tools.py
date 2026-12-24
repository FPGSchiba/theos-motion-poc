"""Small learners and made-up rollouts for the tests of `motion_trainer.ppo`."""

from __future__ import annotations

import dataclasses
import math
from typing import Any

import numpy as np
import torch
from motion_trainer.config import NetworkConfig, PpoConfig
from motion_trainer.envs import Step
from motion_trainer.ppo import Learner, UpdateStats

PPO = PpoConfig(
    gamma=0.95,
    lam=0.95,
    clip=0.2,
    epochs=2,
    minibatches=2,
    learning_rate=1e-3,
    desired_kl=0.01,
    entropy_coef=0.001,
    value_coef=1.0,
    max_grad_norm=1.0,
)
NETWORK = NetworkConfig(hidden=(16, 16), activation="elu")
OBS = 3
ACTIONS = 2


def make(num_envs: int = 4, steps: int = 6, seed: int = 0, **changes: Any) -> Learner:
    """A small learner on the CPU; `changes` replace settings of `PPO`."""
    torch.manual_seed(seed)
    return Learner(
        dataclasses.replace(PPO, **changes),
        NETWORK,
        num_envs=num_envs,
        steps_per_env=steps,
        observation_size=OBS,
        action_size=ACTIONS,
        device=torch.device("cpu"),
    )


def step_of(observations: np.ndarray, rewards: Any, **changes: Any) -> Step:
    """A step in which no episode ends, unless `changes` say so."""
    n = len(observations)
    quiet = Step(
        observations=observations.astype(np.float32),
        rewards=np.asarray(rewards, dtype=np.float64),
        done=np.zeros(n, bool),
        timed_out=np.zeros(n, bool),
        final_observations=np.zeros((n, OBS), np.float32),
        reward_terms=None,
    )
    return dataclasses.replace(quiet, **changes)


def random_rollout(learner: Learner, observations: np.ndarray, seed: int = 0) -> UpdateStats:
    """Play `observations` `[steps + 1, envs, obs]` with random rewards, then update."""
    rewards = np.random.default_rng(seed).normal(size=observations.shape[:2])
    for now, following, reward in zip(observations, observations[1:], rewards, strict=False):
        learner.act(now)
        learner.record(step_of(following, reward), 1.0)
    return learner.update(observations[-1])


def random_observations(steps: int, num_envs: int, seed: int = 0) -> np.ndarray:
    """Normal numbers, float32 `[steps + 1, envs, obs]`."""
    rng = np.random.default_rng(seed)
    return rng.normal(size=(steps + 1, num_envs, OBS)).astype(np.float32)


def assert_finite(learner: Learner, stats: UpdateStats) -> None:
    """The statistics and every tensor of both networks are finite."""
    assert all(math.isfinite(value) for value in dataclasses.astuple(stats))
    for model in (learner.algorithm.actor, learner.algorithm.critic):
        assert all(torch.isfinite(tensor).all() for tensor in model.state_dict().values())


def assert_same(left: Any, right: Any) -> None:
    """Equal bit for bit, through dicts and lists."""
    assert type(left) is type(right)
    if isinstance(left, dict):
        assert left.keys() == right.keys()
        for key in left:
            assert_same(left[key], right[key])
    elif isinstance(left, list | tuple):
        assert len(left) == len(right)
        for a, b in zip(left, right, strict=True):
            assert_same(a, b)
    elif isinstance(left, torch.Tensor):
        assert torch.equal(left, right)
    else:
        assert left == right
