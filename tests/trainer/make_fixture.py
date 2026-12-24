"""Writes the stored policy of the toy task: `crates/motion-policy/tests/fixtures/pendulum/`.

Run it from anywhere, without arguments, after a change of the trainer's export or of the toy task:

    uv run --locked python tests/trainer/make_fixture.py

It trains `support/pendulum.toml` in a temporary folder, keeps the last checkpoint folder as
`checkpoint/`, and writes `reference.json`: 100 observations and the actions of the exported module
in PyTorch. The fixture is made by this script and never edited by hand.
Test code, not part of the package.
"""

from __future__ import annotations

import json
import shutil
import sys
import tempfile
from pathlib import Path

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
SUPPORT = HERE / "support"
ROOT = HERE.parents[1]  # the git checkout, whose commit the run notes
FIXTURE = ROOT / "crates" / "motion-policy" / "tests" / "fixtures" / "pendulum"
INPUTS = 100
SEED = 6
RATE_LIMIT = 8.0  # the pendulum's angular velocity lies in -8..8


def reference(policy: torch.nn.Module) -> dict[str, list[list[float]]]:
    """100 observations in the layout's range and the actions of `policy` for them.

    The numbers are float32 values written as float64, which JSON gives back unchanged.
    """
    rng = np.random.default_rng(SEED)
    angle = rng.uniform(-np.pi, np.pi, INPUTS)
    rate = rng.uniform(-RATE_LIMIT, RATE_LIMIT, INPUTS)
    observations = np.stack([np.cos(angle), np.sin(angle), rate], axis=1).astype(np.float32)
    with torch.inference_mode():
        actions = policy(torch.as_tensor(observations)).numpy()
    return {"observations": observations.tolist(), "actions": actions.tolist()}


def main() -> None:
    """Train in a temporary folder, then replace `checkpoint/` and `reference.json`."""
    sys.path.insert(0, str(SUPPORT))  # the toy task and its helpers, as in the tests
    from motion_trainer import loop  # after the line above, which the config's factory needs
    from trainer_stored import PENDULUM, learner_from

    with tempfile.TemporaryDirectory() as work:
        folder = Path(work)
        run = loop.start(PENDULUM, folder / "runs", "make_fixture.py", ROOT)
        last = max((run.path / "checkpoints").iterdir())
        data = reference(learner_from(last).policy())
        checkpoint = FIXTURE / "checkpoint"
        if checkpoint.exists():
            shutil.rmtree(checkpoint)
        shutil.copytree(last, checkpoint)
    (FIXTURE / "reference.json").write_bytes((json.dumps(data, indent=1) + "\n").encode("utf-8"))


if __name__ == "__main__":
    main()
