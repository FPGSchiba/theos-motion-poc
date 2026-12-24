"""GPU tests of the trainer: a short run on the device, its export, a load on the CPU (§8).

They run on request (`--needs mps`, `--needs cuda`) and prove no AC.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np
import onnxruntime
import pytest
import torch
from motion_trainer import loop
from motion_trainer.config import load
from trainer_configs import small
from trainer_runs import log_lines
from trainer_stored import OBSERVATIONS, learner_from

LIMIT = 1e-4


def check_device(device: str, tmp_path: Path, repo: Path) -> None:
    """Train the small config on `device`; its export and its checkpoint on the CPU agree."""
    config = small(tmp_path / "given.toml", device=device)
    run = loop.start(config, tmp_path / "runs", "x", repo).path
    iterations = load(config).train.iterations
    assert len(log_lines(run)) == iterations
    checkpoint = run / "checkpoints" / f"{iterations:06d}"
    stored = torch.load(checkpoint / "state.pt", map_location="cpu", weights_only=True)
    assert all(
        tensor.device.type == "cpu"
        for tensor in stored["learner"]["actor_state_dict"].values()
        if isinstance(tensor, torch.Tensor)
    )
    observations = np.random.default_rng(0).normal(size=(100, OBSERVATIONS)).astype(np.float32)
    with torch.inference_mode():
        expected = learner_from(checkpoint, config).policy()(torch.as_tensor(observations)).numpy()
    session = onnxruntime.InferenceSession(
        str(checkpoint / "policy.onnx"), providers=["CPUExecutionProvider"]
    )
    actions = session.run(["actions"], {"obs": observations})[0]
    assert np.abs(expected).max() > 0, "the comparison would be empty"
    assert np.abs(actions - expected).max() <= LIMIT


@pytest.mark.needs("mps")
def test_a_run_on_mps_loads_on_the_cpu(tmp_path: Path, repo: Path) -> None:
    check_device("mps", tmp_path, repo)


@pytest.mark.needs("cuda")
def test_a_run_on_cuda_loads_on_the_cpu(tmp_path: Path, repo: Path) -> None:
    check_device("cuda", tmp_path, repo)
