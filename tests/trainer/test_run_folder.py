"""Tests of the run folder without its checkpoints (§6.1 of the P06 spec)."""

from __future__ import annotations

import dataclasses
import json
from datetime import UTC, datetime
from pathlib import Path

import pytest
from motion_trainer import run_folder
from motion_trainer.config import load
from motion_trainer.run_folder import RunFolder, RunFolderError, describe_start
from trainer_folders import CONFIG, START
from trainer_git import git


def test_a_new_run_keeps_the_config_byte_for_byte(run: RunFolder) -> None:
    assert run.path.name == "pendulum"
    assert (run.path / "config.toml").read_bytes() == CONFIG
    with pytest.raises(RunFolderError, match="exists"):
        RunFolder.create(run.path.parent, b"other", run.config(), START)
    assert (run.path / "config.toml").read_bytes() == CONFIG
    assert RunFolder.open(run.path).config().seed == 7


def test_an_interrupted_creation_leaves_room_for_a_new_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source = tmp_path / "given.toml"
    source.write_bytes(CONFIG)
    config = load(source)
    with monkeypatch.context() as patch:
        patch.setattr(run_folder.json, "dumps", lambda *_, **__: 1 / 0)
        with pytest.raises(ZeroDivisionError):
            RunFolder.create(tmp_path, CONFIG, config, START)
    assert not (tmp_path / "pendulum").exists()
    leftover = tmp_path / "pendulum.tmp"
    assert leftover.is_dir()
    (leftover / "stray").write_bytes(b"")

    run = RunFolder.create(tmp_path, CONFIG, config, START)
    assert run.path == tmp_path / "pendulum"
    assert {path.name for path in run.path.iterdir()} == {"config.toml", "run.json"}
    assert run.starts() == [START]
    assert not leftover.exists()


# AC: MP-06.1
def test_run_json_has_seed_device_and_one_entry_per_start(run: RunFolder, repo: Path) -> None:
    first = describe_start(0, 4, "motion-train a.toml", repo)
    (repo / "untracked.txt").write_bytes(b"new\n")
    untracked = describe_start(2, 4, "again", repo)
    (repo / "tracked.txt").write_bytes(b"two!\n")
    second = describe_start(2, 6, "motion-train --resume", repo)
    run.add_start(first)
    run.add_start(second)

    data = json.loads((run.path / "run.json").read_text(encoding="utf-8"))
    assert (data["name"], data["seed"], data["device"]) == ("pendulum", 7, "cpu")
    assert data["starts"] == [dataclasses.asdict(start) for start in (START, first, second)]
    assert RunFolder.open(run.path).starts() == [START, first, second]
    assert first.commit == git(repo, "rev-parse", "HEAD")
    assert (first.dirty, untracked.dirty, second.dirty) == (False, False, True)
    assert (second.first_iteration, second.iterations) == (2, 6)
    assert set(first.versions) == {"python", "torch", "rsl_rl", "gymnasium"}
    assert first.versions["rsl_rl"] == "6.1.0"
    assert datetime.fromisoformat(first.time).tzinfo == UTC


def test_a_start_without_a_commit_is_refused(repo: Path, tmp_path: Path) -> None:
    outside = tmp_path / "outside"
    outside.mkdir()
    with pytest.raises(RunFolderError, match="commit"):
        describe_start(0, 4, "x", outside)
    git(outside, "init", "--quiet")
    with pytest.raises(RunFolderError, match="commit"):
        describe_start(0, 4, "x", outside)


def test_a_folder_that_is_no_run_is_refused(run: RunFolder, tmp_path: Path) -> None:
    with pytest.raises(RunFolderError, match=r"config\.toml"):
        RunFolder.open(tmp_path)
    for damaged in (b'{"starts": [{"time": 1}]}', b'{"starts": []}'):
        (run.path / "run.json").write_bytes(damaged)
        with pytest.raises(RunFolderError, match=r"run\.json"):
            run.starts()
    (run.path / "run.json").write_bytes(b"{")
    with pytest.raises(RunFolderError, match=r"run\.json"):
        run.add_start(START)
