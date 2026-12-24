"""A small run folder and its checkpoints, for the tests of `motion_trainer.run_folder`."""

from __future__ import annotations

from pathlib import Path

import torch
from motion_trainer.config import load
from motion_trainer.envs import EnvInfo
from motion_trainer.run_folder import Checkpoint, RunFolder, Start

CONFIG = """\
name = "pendulum"  # a comment with N·m
seed = 7
torch_threads = 1
env = { factory = "trainer_toy:make", num_envs = 2, args = {} }
train = { iterations = 4, steps_per_env = 8, checkpoint_every = 2, reward_scale = 0.1 }
network = { hidden = [8], activation = "elu" }

[ppo]
gamma = 0.9
lam = 0.95
clip = 0.2
epochs = 2
minibatches = 2
learning_rate = 1e-3
desired_kl = 0.01
entropy_coef = 0.0
value_coef = 1.0
max_grad_norm = 1.0
""".replace("\n", "\r\n").encode()

INFO = EnvInfo(
    layout_json='{"unit": "N·m",\n "size": 3,\r\n "names": []}\n',
    physics_json='{"step": 0.016}\r\n',
    observation_size=3,
    action_size=1,
    observation_names=("a", "b", "c"),
    reward_terms=(),
)
START = Start(
    time="2026-01-02T03:04:05+00:00",
    first_iteration=0,
    iterations=4,
    command="motion-train pendulum.toml",
    commit="0" * 40,
    dirty=False,
    versions={"python": "3.14.0"},
)


def write_policy(path: Path) -> None:
    """Stands in for the ONNX export."""
    path.write_bytes(b"onnx")


def save(run: RunFolder, iteration: int, info: EnvInfo = INFO) -> Checkpoint:
    """Save a checkpoint with a tiny state."""
    return run.save_checkpoint(iteration, {"weight": torch.ones(2)}, info, write_policy)


def new_run(folder: Path) -> RunFolder:
    """A new run in a folder with a space and an umlaut."""
    source = folder / "given.toml"
    source.write_bytes(CONFIG)
    return RunFolder.create(folder / "my rüns", CONFIG, load(source), START)
