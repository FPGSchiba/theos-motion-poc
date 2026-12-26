"""The built `motion` commands end to end: `motion train standing`, then `motion eval standing`."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).parent.parent.parent
BUILD_SECONDS = 1800
TRAIN_SECONDS = 600
EVAL_SECONDS = 300
FORMAT = "json-render-diagnostics"


def build_motion() -> Path:
    """Build the `motion` binary and take its path from cargo's JSON messages."""
    built = subprocess.run(
        ["cargo", "build", "--locked", "-p", "motion-cli", f"--message-format={FORMAT}"],
        cwd=ROOT, capture_output=True, text=True, check=True, timeout=BUILD_SECONDS,
    )  # fmt: skip
    for line in built.stdout.splitlines():
        message = json.loads(line)
        is_binary = message.get("reason") == "compiler-artifact" and message.get("executable")
        if is_binary and message["target"]["name"] == "motion":
            return Path(message["executable"])
    raise AssertionError("cargo reported no executable of the target `motion`")


def test_train_then_eval_on_the_run_folder(task_repo: Path) -> None:
    # AC: MP-09.3
    motion = build_motion()
    shutil.copyfile(Path(__file__).parent / "tiny.toml", task_repo / "tiny.toml")
    # `motion train` runs `uv run --locked motion-train` in the current folder; UV_PROJECT makes uv
    # read the project and its uv.lock from the repository; the checkout stays the working folder.
    env = {**os.environ, "UV_PROJECT": str(ROOT)}

    train = subprocess.run(
        [str(motion), "train", "standing", "--config", "tiny.toml"],
        cwd=task_repo, env=env, capture_output=True, text=True, timeout=TRAIN_SECONDS,
    )  # fmt: skip
    assert train.returncode == 0, train.stdout + train.stderr
    runs = [path for path in (task_repo / "runs").iterdir() if path.is_dir()]
    assert len(runs) == 1, runs
    assert (runs[0] / "checkpoints" / "000002").exists()

    evaluated = subprocess.run(
        [str(motion), "eval", "standing", "--run", str(runs[0].relative_to(task_repo)),
         "--episodes", "2", "--seconds", "1", "--out", "r2.json"],
        cwd=task_repo, env=env, capture_output=True, text=True, timeout=EVAL_SECONDS,
    )  # fmt: skip
    assert evaluated.returncode == 0, evaluated.stdout + evaluated.stderr
    result = json.loads((task_repo / "r2.json").read_text(encoding="utf-8"))
    assert result["question"] == "R2"
    assert len(result["seeds"]) == 2  # one seed per episode
    episodes = [value for value in result["values"] if value["name"] == "episodes"]
    assert [value["value"] for value in episodes] == [2]
