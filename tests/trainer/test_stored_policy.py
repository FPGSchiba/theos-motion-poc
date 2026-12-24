"""Tests of the stored policy of the toy task (§8 of the P06 spec).

The fixture is made by `make_fixture.py`; Rust plays the same files in `crates/motion-policy`.
"""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np
import onnxruntime
import pytest
import torch
from motion_trainer.export import export_onnx
from trainer_stored import OBSERVATIONS, learner_from

FIXTURE = Path(__file__).parents[2] / "crates" / "motion-policy" / "tests" / "fixtures" / "pendulum"
CHECKPOINT = FIXTURE / "checkpoint"
LIMIT = 1e-4


@pytest.fixture(scope="module")
def reference() -> tuple[np.ndarray, np.ndarray]:
    """The stored observations and PyTorch's actions, as float32."""
    data = json.loads((FIXTURE / "reference.json").read_text(encoding="utf-8"))
    return (
        np.array(data["observations"], dtype=np.float32),
        np.array(data["actions"], dtype=np.float32),
    )


def run_onnx(path: Path, observations: np.ndarray) -> np.ndarray:
    """The actions of the file at `path` in ONNX Runtime."""
    session = onnxruntime.InferenceSession(str(path), providers=["CPUExecutionProvider"])
    return session.run(["actions"], {"obs": observations})[0]


# AC: MP-06.3
def test_the_stored_state_exports_to_the_stored_reference(
    tmp_path: Path, reference: tuple[np.ndarray, np.ndarray]
) -> None:
    observations, expected = reference
    assert observations.shape == (100, OBSERVATIONS)
    assert np.abs(expected).max() > 0, "the comparison would be empty"
    export_onnx(learner_from(CHECKPOINT).policy(), OBSERVATIONS, tmp_path / "policy.onnx")
    assert np.abs(run_onnx(tmp_path / "policy.onnx", observations) - expected).max() <= LIMIT
    assert np.abs(run_onnx(CHECKPOINT / "policy.onnx", observations) - expected).max() <= LIMIT


def test_the_normaliser_matters(reference: tuple[np.ndarray, np.ndarray]) -> None:
    observations, expected = reference
    policy = learner_from(CHECKPOINT).policy()
    stored = torch.load(CHECKPOINT / "state.pt", map_location="cpu", weights_only=True)
    normaliser = {k: v for k, v in stored["learner"]["actor_state_dict"].items() if "obs_norm" in k}
    assert normaliser, "the state holds the normaliser"
    # The same network with a fresh normaliser (mean 0, spread 1): what a player would get
    # if it left the normaliser out.
    with torch.no_grad():
        for name, tensor in policy.state_dict().items():
            if "mean" in name:
                tensor.zero_()
            elif "var" in name or "std" in name:
                tensor.fill_(1.0)
    with torch.inference_mode():
        without = policy(torch.as_tensor(observations)).numpy()
    assert np.abs(without - expected).max() > 0.01
