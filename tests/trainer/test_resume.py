"""Tests of resuming a run (§6.4 of the P06 spec)."""

from __future__ import annotations

import dataclasses
import json
import logging
import os
import subprocess
import sys
from pathlib import Path
from typing import Any

import pytest
import torch
import trainer_toy
from motion_trainer import loop
from motion_trainer.config import ConfigError
from motion_trainer.run_folder import RunFolder, RunFolderError
from trainer_configs import small
from trainer_git import git
from trainer_runs import assert_same_run, crash_in, log_lines


def train(folder: Path, repo: Path, **changes: Any) -> Path:
    """Start the small run in `folder` and return its run folder."""
    folder.mkdir(exist_ok=True)
    return loop.start(small(folder / "given.toml", **changes), folder, "x", repo).path


def crashed(folder: Path, repo: Path, iteration: int, **changes: Any) -> Path:
    """The same, stopped by an exception in `iteration`."""
    with pytest.MonkeyPatch.context() as patch:
        crash_in(patch, iteration)
        with pytest.raises(RuntimeError, match="power cut"):
            train(folder, repo, **changes)
    return folder / "pendulum"


# AC: MP-06.4
def test_a_resumed_run_equals_the_uninterrupted_one(tmp_path: Path, repo: Path) -> None:
    whole = train(tmp_path / "whole", repo)
    parts = train(tmp_path / "parts", repo, iterations=2)
    assert len(log_lines(parts)) == 2
    support = str(Path(trainer_toy.__file__).parent)
    command = ["-m", "motion_trainer.cli", "--resume", str(parts), "--iterations", "4"]
    done = subprocess.run(
        [sys.executable, *command],
        cwd=repo,
        env={**os.environ, "PYTHONPATH": support},
        capture_output=True,
        encoding="utf-8",
        errors="replace",
    )
    assert done.returncode == 0, done.stderr
    assert done.stderr.count(" INFO ") == 2, "only the trainer's own lines, not the exporter's"
    assert_same_run(whole, parts, 4)
    starts = RunFolder.open(parts).starts()
    assert [(start.first_iteration, start.iterations) for start in starts] == [(0, 2), (2, 4)]


# AC: MP-06.4
def test_resume_after_a_crash(tmp_path: Path, repo: Path) -> None:
    whole = train(tmp_path / "whole", repo)
    run = crashed(tmp_path / "crashed", repo, 4)
    assert len(log_lines(run)) == 3
    with (run / "log.jsonl").open("ab") as log:
        log.write(b'{"iteration": 4, "env_st')
    unfinished = run / "checkpoints" / "000004.tmp"
    unfinished.mkdir()
    (unfinished / "state.pt").write_bytes(b"half")

    assert loop.resume(run, None, "x", repo).path == run
    assert_same_run(whole, run, 4)
    assert not unfinished.exists()


def test_resume_without_a_checkpoint_starts_from_the_beginning(tmp_path: Path, repo: Path) -> None:
    whole = train(tmp_path / "whole", repo)
    run = crashed(tmp_path / "crashed", repo, 2)
    assert len(log_lines(run)) == 1
    torch.set_num_threads(2)
    loop.resume(run, None, "x", repo)
    assert torch.get_num_threads() == 1
    assert_same_run(whole, run, 4)
    assert [start.first_iteration for start in RunFolder.open(run).starts()] == [0, 0]


def test_resume_of_a_run_without_starts_uses_the_config(tmp_path: Path, repo: Path) -> None:
    config = small(tmp_path / "given.toml")
    run = RunFolder.create(tmp_path / "runs", config.read_bytes(), loop.load(config))
    loop.resume(run.path, None, "x", repo)
    assert len(log_lines(run.path)) == 4


def test_a_finished_run_has_nothing_to_do(
    tmp_path: Path, repo: Path, caplog: pytest.LogCaptureFixture
) -> None:
    run = train(tmp_path / "runs", repo)
    before = [(run / name).read_bytes() for name in ("log.jsonl", "run.json")]
    caplog.set_level(logging.INFO)
    caplog.clear()
    for iterations in (None, 4):
        assert loop.resume(run, iterations, "x", repo).path == run
    assert [(run / name).read_bytes() for name in ("log.jsonl", "run.json")] == before
    assert ["nothing to do" in record.getMessage() for record in caplog.records] == [True, True]


def test_resume_keeps_the_target_of_the_last_start(tmp_path: Path, repo: Path) -> None:
    run = train(tmp_path / "runs", repo, iterations=2)
    with pytest.MonkeyPatch.context() as patch:
        crash_in(patch, 3)
        with pytest.raises(RuntimeError, match="power cut"):
            loop.resume(run, 6, "x", repo)
    loop.resume(run, None, "x", repo)
    assert [line["iteration"] for line in log_lines(run)] == [1, 2, 3, 4, 5, 6]


@pytest.mark.parametrize(
    ("iterations", "error", "message"),
    [
        (5, ConfigError, r"5.*multiple"),
        (2, RunFolderError, r"2.*4"),
        (0, RunFolderError, r"0.*4"),
        (6, RunFolderError, r"layout\.json"),
        (8, RunFolderError, r"physics\.json"),
    ],
    ids=["no multiple", "below the checkpoint", "zero", "another layout", "other physics"],
)
def test_refused_resumes(
    tmp_path: Path,
    repo: Path,
    monkeypatch: pytest.MonkeyPatch,
    iterations: int,
    error: type[Exception],
    message: str,
) -> None:
    run = train(tmp_path / "runs", repo)
    before = [(run / name).read_bytes() for name in ("log.jsonl", "run.json")]
    inspect = loop.envs.inspect

    def changed(env: Any, num_envs: int) -> Any:
        info = inspect(env, num_envs)
        if "layout" in message:
            return dataclasses.replace(info, layout_json=info.layout_json + "\n")
        if "physics" in message:
            return dataclasses.replace(info, physics_json="{}")
        return info

    monkeypatch.setattr(loop.envs, "inspect", changed)
    with pytest.raises(error, match=message):
        loop.resume(run, iterations, "x", repo)
    assert [(run / name).read_bytes() for name in ("log.jsonl", "run.json")] == before


def test_a_folder_that_is_no_run_is_refused(tmp_path: Path, repo: Path) -> None:
    with pytest.raises(RunFolderError, match="not a run folder"):
        loop.resume(tmp_path / "nothing", None, "x", repo)


def test_another_version_or_commit_is_a_warning(
    tmp_path: Path, repo: Path, caplog: pytest.LogCaptureFixture
) -> None:
    run = train(tmp_path / "runs", repo, iterations=2)
    caplog.clear()
    loop.resume(run, 4, "x", repo)
    assert [r for r in caplog.records if r.levelno >= logging.WARNING] == []

    old = git(repo, "rev-parse", "HEAD")
    git(repo, "commit", "--quiet", "--allow-empty", "--message", "second")
    path = run / "run.json"
    data = json.loads(path.read_bytes())
    data["starts"][-1]["versions"]["torch"] = "1.0"
    path.write_text(json.dumps(data), encoding="utf-8")
    loop.resume(run, 6, "x", repo)
    warnings = [r.getMessage() for r in caplog.records if r.levelno == logging.WARNING]
    assert len(warnings) == 2
    assert old in warnings[0]
    assert git(repo, "rev-parse", "HEAD") in warnings[0]
    assert "torch" in warnings[1]
    assert "1.0" in warnings[1]
    assert len(log_lines(run)) == 6
