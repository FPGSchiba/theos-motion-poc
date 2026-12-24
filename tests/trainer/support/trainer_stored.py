"""Loads a checkpoint folder of the toy task into a learner (test code)."""

from __future__ import annotations

from pathlib import Path

import torch
from motion_trainer.config import load
from motion_trainer.ppo import Learner

PENDULUM = Path(__file__).with_name("pendulum.toml")
OBSERVATIONS = 3
ACTIONS = 1


def learner_from(checkpoint: Path, device: str = "cpu") -> Learner:
    """A learner with the networks, normaliser and optimiser of `checkpoint/state.pt`.

    Built with the settings of `pendulum.toml`, the config the checkpoints of the toy task use.
    """
    config = load(PENDULUM)
    learner = Learner(
        config.ppo,
        config.network,
        num_envs=config.env.num_envs,
        steps_per_env=config.train.steps_per_env,
        observation_size=OBSERVATIONS,
        action_size=ACTIONS,
        device=torch.device(device),
    )
    stored = torch.load(checkpoint / "state.pt", map_location="cpu", weights_only=True)
    learner.load(stored["learner"])
    return learner
