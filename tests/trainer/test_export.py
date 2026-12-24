"""Tests of the ONNX export (§6.2 and §6.3 of the P06 spec), run with ONNX Runtime."""

from __future__ import annotations

from pathlib import Path

import numpy as np
import onnx
import onnxruntime
import torch
from learner_tools import ACTIONS, OBS, PPO, make, random_observations, random_rollout
from motion_trainer.config import NetworkConfig
from motion_trainer.export import export_onnx
from motion_trainer.ppo import Learner

OPSET = 18


def _trained_learner() -> Learner:
    """A learner whose normaliser has seen observations with mean 5 and spread 3."""
    learner = make(num_envs=8, steps=40)
    random_rollout(learner, random_observations(40, 8) * 3.0 + 5.0)
    return learner


def _session(path: Path) -> onnxruntime.InferenceSession:
    return onnxruntime.InferenceSession(str(path), providers=["CPUExecutionProvider"])


# AC: MP-06.3
def test_onnx_matches_torch(tmp_path: Path) -> None:
    learner = _trained_learner()
    inputs = (random_observations(0, 100, seed=7)[0] * 3.0 + 5.0).astype(np.float32)
    path = tmp_path / "policy.onnx"
    export_onnx(learner.policy(), OBS, path)
    with torch.inference_mode():
        expected = learner.policy()(torch.as_tensor(inputs)).numpy()
    session = _session(path)
    batch = session.run(["actions"], {"obs": inputs})[0]
    single = np.concatenate([session.run(["actions"], {"obs": row[None]})[0] for row in inputs])
    assert batch.shape == single.shape == (100, ACTIONS)
    assert np.abs(batch - expected).max() <= 1e-4
    assert np.abs(single - expected).max() <= 1e-4
    assert np.abs(expected).max() > 0, "the comparison would be empty"


def test_the_file_has_the_promised_form(tmp_path: Path) -> None:
    path = tmp_path / "policy.onnx"
    export_onnx(make().policy(), OBS, path)
    model = onnx.load(str(path))
    for value, name, width in (
        (model.graph.input[0], "obs", OBS),
        (model.graph.output[0], "actions", ACTIONS),
    ):
        assert value.name == name
        tensor = value.type.tensor_type
        assert tensor.elem_type == onnx.TensorProto.FLOAT
        dims = tensor.shape.dim
        assert len(dims) == 2
        assert dims[0].dim_param, "the first dimension is symbolic"
        assert dims[1].dim_value == width
    assert len(model.graph.input) == len(model.graph.output) == 1
    assert [o.version for o in model.opset_import if o.domain in ("", "ai.onnx")] == [OPSET]
    assert len(model.graph.value_info) == 0
    assert not any(t.data_location == onnx.TensorProto.EXTERNAL for t in model.graph.initializer)
    assert [p.name for p in tmp_path.iterdir()] == ["policy.onnx"]


def test_a_policy_with_one_action_and_one_observation_exports(tmp_path: Path) -> None:
    torch.manual_seed(0)
    small = Learner(
        PPO,
        NetworkConfig(hidden=(4,), activation="elu"),
        num_envs=2,
        steps_per_env=2,
        observation_size=1,
        action_size=1,
        device=torch.device("cpu"),
    )
    path = tmp_path / "one.onnx"
    export_onnx(small.policy(), 1, path)
    inputs = np.array([[0.5], [-2.0]], np.float32)
    out = _session(path).run(["actions"], {"obs": inputs})[0]
    with torch.inference_mode():
        expected = small.policy()(torch.as_tensor(inputs)).numpy()
    assert out.shape == (2, 1)
    assert np.abs(out - expected).max() <= 1e-4
