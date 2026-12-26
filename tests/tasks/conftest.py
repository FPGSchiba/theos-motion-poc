"""Pytest setup of the tasks' tests: helper folders on `sys.path`; a git checkout with a body."""

from __future__ import annotations

import os
import shutil
import sys
from pathlib import Path

import pytest

HERE = Path(__file__).parent
ROOT = HERE.parent.parent
IMITATION_DATA = ROOT / "crates" / "motion-cli" / "tests" / "fixtures" / "imitation-data"
for folder in (HERE, ROOT / "tests" / "trainer" / "support"):
    if str(folder) not in sys.path:
        sys.path.insert(0, str(folder))


@pytest.fixture
def task_repo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A repository with one commit, independent of the machine's git settings, and a body file."""
    from trainer_git import git  # found only after the lines above

    for name in [name for name in os.environ if name.startswith("GIT_")]:
        monkeypatch.delenv(name)
    monkeypatch.setenv("GIT_CONFIG_GLOBAL", os.devnull)
    monkeypatch.setenv("GIT_CONFIG_NOSYSTEM", "1")
    monkeypatch.setenv("GIT_CEILING_DIRECTORIES", str(tmp_path))
    path = tmp_path / "repo"
    (path / "bodies").mkdir(parents=True)
    shutil.copyfile(ROOT / "bodies" / "human.body.ron", path / "bodies" / "human.body.ron")
    git(path, "init", "--quiet")
    git(path, "add", "bodies")
    git(path, "commit", "--quiet", "--message", "first")
    monkeypatch.chdir(path)
    return path


@pytest.fixture
def imitation_repo(task_repo: Path) -> Path:
    """`task_repo` with a `data/` folder that holds the synthetic clips of the fixtures."""
    from trainer_git import git

    shutil.copytree(IMITATION_DATA, task_repo / "data")
    git(task_repo, "add", "data")
    git(task_repo, "commit", "--quiet", "--message", "clips")
    return task_repo
