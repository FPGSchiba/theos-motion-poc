"""Loads a checkpoint folder of the toy task into a learner (test code)."""

from __future__ import annotations

from pathlib import Path

import torch
from motion_trainer.config import load
from motion_trainer.ppo import Learner

PENDULUM = Path(__file__).with_name("pendulum.toml")
OBSERVATIONS = 3
ACTIONS = 1


def learner_from(checkpoint: Path, config_path: Path = PENDULUM) -> Learner:
    """A learner with the networks, normaliser and optimiser of `checkpoint/state.pt`.

    `config_path` is the config it was trained with. The learner is on the CPU.
    """
    config = load(config_path)
    learner = Learner(
        config.ppo,
        config.network,
        num_envs=config.env.num_envs,
        steps_per_env=config.train.steps_per_env,
        observation_size=OBSERVATIONS,
        action_size=ACTIONS,
        device=torch.device("cpu"),
    )
    stored = torch.load(checkpoint / "state.pt", map_location="cpu", weights_only=True)
    learner.load(stored["learner"])
    return learner
