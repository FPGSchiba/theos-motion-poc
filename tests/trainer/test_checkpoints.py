"""Tests of the checkpoints of a run folder (§6.1 of the P06 spec)."""

from __future__ import annotations

import dataclasses
import json
import logging
import os
import shutil
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest
import torch
from learner_tools import make
from motion_trainer import run_folder
from motion_trainer.curriculum import Segment
from motion_trainer.run_folder import Checkpoint, RunFolder, RunFolderError
from trainer_folders import INFO, save, write_policy


# AC: MP-06.1
def test_a_checkpoint_has_every_file(run: RunFolder) -> None:
    checkpoint = save(run, 20)
    assert checkpoint == Checkpoint(run.path / "checkpoints" / "000020", 20)
    files = {path.name for path in checkpoint.path.iterdir()}
    assert files == {"state.pt", "policy.onnx", "layout.json", "physics.json"}
    assert (checkpoint.path / "layout.json").read_bytes() == INFO.layout_json.encode("utf-8")
    assert (checkpoint.path / "physics.json").read_bytes() == b'{"step": 0.016}\r\n'
    assert (checkpoint.path / "policy.onnx").read_bytes() == b"onnx"

    without = save(run, 40, dataclasses.replace(INFO, physics_json=None))
    files = {path.name for path in without.path.iterdir()}
    assert files == {"state.pt", "policy.onnx", "layout.json"}


def test_the_state_of_a_learner_comes_back(run: RunFolder) -> None:
    saved = make(seed=1)
    checkpoint = run.save_checkpoint(20, saved.state(), INFO, write_policy)
    other = make(seed=2)
    other.load(checkpoint.state())
    expected = saved.policy().state_dict()
    actual = other.policy().state_dict()
    assert expected.keys() == actual.keys()
    assert all(torch.equal(actual[name], value) for name, value in expected.items())


def test_a_wrong_state_is_refused(run: RunFolder) -> None:
    checkpoint = save(run, 20)
    renamed = checkpoint.path.rename(checkpoint.path.with_name("000040"))
    with pytest.raises(RunFolderError, match="20"):
        Checkpoint(renamed, 40).state()
    torch.save([1], renamed / "state.pt")
    with pytest.raises(RunFolderError, match=r"state\.pt"):
        Checkpoint(renamed, 40).state()
    for content in (b"", b"broken", b"PK\x03\x04half"):
        (renamed / "state.pt").write_bytes(content)
        with pytest.raises(RunFolderError, match=r"state\.pt"):
            Checkpoint(renamed, 40).state()


def test_a_checkpoint_is_whole_or_absent(run: RunFolder) -> None:
    assert run.newest_checkpoint() is None

    def broken(path: Path) -> None:
        path.write_bytes(b"half")
        raise RuntimeError("export failed")

    with pytest.raises(RuntimeError, match="export failed"):
        run.save_checkpoint(20, {}, INFO, broken)
    folder = run.path / "checkpoints"
    assert not (folder / "000020").exists()
    second = run.save_checkpoint(20, {}, dataclasses.replace(INFO, physics_json=None), write_policy)
    assert {path.name for path in second.path.iterdir()} == {
        "state.pt",
        "policy.onnx",
        "layout.json",
    }
    assert (second.path / "policy.onnx").read_bytes() == b"onnx"
    assert not (folder / "000020.tmp").exists()
    shutil.rmtree(second.path)
    (folder / "000020.tmp").mkdir()
    (folder / "000020.tmp" / "state.pt").write_bytes(b"half")
    assert run.newest_checkpoint() is None

    assert RunFolder.open(run.path).newest_checkpoint() is None
    assert not (folder / "000020.tmp").exists()

    save(run, 1_000_000)
    save(run, 999_999)
    newest = run.newest_checkpoint()
    assert newest is not None
    assert (newest.path.name, newest.iteration) == ("1000000", 1_000_000)


def test_an_existing_checkpoint_is_not_replaced(run: RunFolder) -> None:
    save(run, 20)
    with pytest.raises(RunFolderError, match="000020"):
        save(run, 20)


def busy(
    monkeypatch: pytest.MonkeyPatch, module: Any, name: str, count: int
) -> tuple[list[float], list[int]]:
    """Let `module.name` fail `count` times; return the time of a fake clock and what is left."""
    now, failures = [100.0], [count]
    original = getattr(module, name)

    def sleep(seconds: float) -> None:
        now[0] += seconds

    def fail(*args: Any) -> None:
        if failures[0] > 0:
            failures[0] -= 1
            raise PermissionError("in use")
        original(*args)

    monkeypatch.setattr(run_folder, "time", SimpleNamespace(monotonic=lambda: now[0], sleep=sleep))
    monkeypatch.setattr(module, name, fail)
    return now, failures


def test_removing_is_tried_again(
    run: RunFolder, monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    unfinished = run.path / "checkpoints" / "000020.tmp"
    unfinished.mkdir(parents=True)
    stray = unfinished.with_name("notes.tmp")
    stray.write_bytes(b"a file is no leftover")
    now, failures = busy(monkeypatch, run_folder.shutil, "rmtree", 2)
    RunFolder.open(run.path)
    assert failures == [0]
    assert not unfinished.exists()
    assert stray.is_file()
    assert caplog.records == []

    unfinished.mkdir()
    now[0], failures[0] = 100.0, 1_000_000
    assert RunFolder.open(run.path).newest_checkpoint() is None
    assert 105.0 <= now[0] < 106.0
    [record] = caplog.records
    assert record.levelno == logging.WARNING
    assert "000020.tmp" in record.getMessage()

    failures[0] = 2
    assert save(run, 20).path.is_dir()
    assert failures == [0]


def test_renaming_is_tried_again(run: RunFolder, monkeypatch: pytest.MonkeyPatch) -> None:
    now, failures = busy(monkeypatch, os, "replace", 2)
    assert save(run, 20).path.is_dir()
    assert failures == [0]

    now[0] = 100.0
    failures[0] = 1_000_000
    with pytest.raises(PermissionError, match="in use"):
        save(run, 40)
    assert 105.0 <= now[0] < 106.0


@pytest.mark.parametrize(
    ("stored", "given", "file"),
    [
        ({}, {"layout_json": INFO.layout_json.replace("\r\n", "\n")}, "layout.json"),
        ({}, {"physics_json": '{"step": 0.02}\r\n'}, "physics.json"),
        ({}, {"physics_json": None}, "physics.json"),
        ({"physics_json": None}, {}, "physics.json"),
    ],
    ids=["layout", "physics", "physics only stored", "physics only given"],
)
def test_another_environment_is_refused(
    run: RunFolder, stored: dict[str, str | None], given: dict[str, str | None], file: str
) -> None:
    info = dataclasses.replace(INFO, **stored)
    checkpoint = save(run, 20, info)
    checkpoint.check_environment(info)
    with pytest.raises(RunFolderError, match=file):
        checkpoint.check_environment(dataclasses.replace(INFO, **given))


def test_a_layout_that_cannot_be_read_is_a_run_folder_error(run: RunFolder) -> None:
    checkpoint = save(run, 20)
    (checkpoint.path / "layout.json").unlink()
    (checkpoint.path / "layout.json").mkdir()
    with pytest.raises(RunFolderError, match=r"cannot read .*layout\.json"):
        checkpoint.check_environment(INFO)


# AC: MP-10.2
def test_curriculum_json_holds_the_segment_and_comes_back(run: RunFolder) -> None:
    segment = Segment(level=3, success=0.75, episodes=40, passed=False)
    checkpoint = run.save_checkpoint(20, {"weight": torch.ones(2)}, INFO, write_policy, segment)
    raw = (checkpoint.path / "curriculum.json").read_bytes()
    assert b"\r" not in raw
    assert raw.endswith(b"\n")
    assert json.loads(raw) == {"level": 3, "success": 0.75, "episodes": 40, "passed": False}
    assert checkpoint.curriculum() == segment

    ended_none = Segment(level=1, success=None, episodes=0, passed=False)
    second = run.save_checkpoint(40, {"weight": torch.ones(2)}, INFO, write_policy, ended_none)
    assert json.loads((second.path / "curriculum.json").read_bytes())["success"] is None
    assert second.curriculum() == ended_none


# AC: MP-10.2
def test_a_checkpoint_without_a_curriculum_has_no_curriculum_json(run: RunFolder) -> None:
    checkpoint = save(run, 20)
    assert not (checkpoint.path / "curriculum.json").exists()
    with pytest.raises(RunFolderError, match=r"000020.curriculum\.json"):
        checkpoint.curriculum()


# AC: MP-10.2
@pytest.mark.parametrize(
    "text",
    [
        b"",
        b"[1]",
        b'{"level": 1, "success": 1.0, "episodes": 4}',
        b'{"level": 1, "success": 1.0, "episodes": 4, "passed": true, "extra": 1}',
        b'{"level": "1", "success": 1.0, "episodes": 4, "passed": true}',
        b'{"level": 0, "success": 1.0, "episodes": 4, "passed": true}',
        b'{"level": 1, "success": "x", "episodes": 4, "passed": true}',
        b'{"level": 1, "success": 1.0, "episodes": 4, "passed": 1}',
    ],
)
def test_a_curriculum_json_that_is_not_a_segment_is_refused(run: RunFolder, text: bytes) -> None:
    checkpoint = save(run, 20)
    (checkpoint.path / "curriculum.json").write_bytes(text)
    with pytest.raises(RunFolderError, match=r"curriculum\.json"):
        checkpoint.curriculum()
