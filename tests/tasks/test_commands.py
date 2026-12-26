"""The built `motion` commands end to end: `motion train standing`, then `motion eval standing`."""

from __future__ import annotations

import contextlib
import json
import os
import shutil
import signal
import subprocess
from pathlib import Path

ROOT = Path(__file__).parent.parent.parent
BUILD_SECONDS = 1500
TRAIN_SECONDS = 600
EVAL_SECONDS = 300
FORMAT = "json-render-diagnostics"


def run_motion(
    args: list[str], cwd: Path, env: dict[str, str], timeout: int
) -> subprocess.CompletedProcess[str]:
    """Run `motion`; on a timeout the whole process tree dies, not only `motion`.

    On POSIX `motion` gets its own session and `motion train` puts uv into a further process group,
    so SIGINT goes to `motion` first: its ctrl-c handler kills the uv group and exits; SIGKILL of
    the `motion` group is the fallback. On Windows killing `motion` closes its job object, whose
    kill-on-close ends the tree.
    """
    posix = os.name == "posix"
    with subprocess.Popen(
        args, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        start_new_session=posix,
    ) as process:  # fmt: skip
        try:
            stdout, stderr = process.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            if not posix:
                process.kill()
                process.communicate()
                raise
            os.killpg(process.pid, signal.SIGINT)
            try:
                process.communicate(timeout=30)
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                # Orphans may keep the pipes open: then raise the first timeout without waiting.
                with contextlib.suppress(subprocess.TimeoutExpired):
                    process.communicate(timeout=30)
            raise
        return subprocess.CompletedProcess(args, process.returncode, stdout, stderr)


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


# AC: MP-09.3
def test_train_then_eval_on_the_run_folder(task_repo: Path) -> None:
    motion = build_motion()
    shutil.copyfile(Path(__file__).parent / "tiny.toml", task_repo / "tiny.toml")
    # `motion train` runs `uv run --locked motion-train` in the current folder; UV_PROJECT makes uv
    # read the project and its uv.lock from the repository; the checkout stays the working folder.
    env = {**os.environ, "UV_PROJECT": str(ROOT)}

    train = run_motion(
        [str(motion), "train", "standing", "--config", "tiny.toml"],
        task_repo,
        env,
        TRAIN_SECONDS,
    )
    assert train.returncode == 0, train.stdout + train.stderr
    runs = [path for path in (task_repo / "runs").iterdir() if path.is_dir()]
    assert len(runs) == 1, runs
    assert (runs[0] / "checkpoints" / "000002").exists()

    evaluated = run_motion(
        [str(motion), "eval", "standing", "--run", str(runs[0].relative_to(task_repo)),
         "--episodes", "2", "--seconds", "1", "--out", "r2.json"],
        task_repo, env, EVAL_SECONDS,
    )  # fmt: skip
    assert evaluated.returncode == 0, evaluated.stdout + evaluated.stderr
    result = json.loads((task_repo / "r2.json").read_text(encoding="utf-8"))
    assert result["question"] == "R2"
    assert len(result["seeds"]) == 2  # one seed per episode
    episodes = [value for value in result["values"] if value["name"] == "episodes"]
    assert [value["value"] for value in episodes] == [2]
