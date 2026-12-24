"""Pytest setup of the trainer's tests: puts the support folder on `sys.path`; a git checkout."""

from __future__ import annotations

import os
import sys
from pathlib import Path
from typing import TYPE_CHECKING

import pytest

if TYPE_CHECKING:
    from motion_trainer.run_folder import RunFolder

SUPPORT = str(Path(__file__).parent / "support")

if SUPPORT not in sys.path:
    sys.path.insert(0, SUPPORT)


@pytest.fixture
def repo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A repository with one commit, independent of the machine's git settings."""
    from trainer_git import git  # found only after the lines above

    for name in [name for name in os.environ if name.startswith("GIT_")]:
        monkeypatch.delenv(name)
    monkeypatch.setenv("GIT_CONFIG_GLOBAL", os.devnull)
    monkeypatch.setenv("GIT_CONFIG_NOSYSTEM", "1")
    monkeypatch.setenv("GIT_CEILING_DIRECTORIES", str(tmp_path))
    path = tmp_path / "repo"
    path.mkdir()
    (path / "tracked.txt").write_bytes(b"one\n")
    git(path, "init", "--quiet")
    git(path, "add", "tracked.txt")
    git(path, "commit", "--quiet", "--message", "first")
    return path


@pytest.fixture
def run(tmp_path: Path) -> RunFolder:
    """A new run folder without checkpoints."""
    from trainer_folders import new_run

    return new_run(tmp_path)
