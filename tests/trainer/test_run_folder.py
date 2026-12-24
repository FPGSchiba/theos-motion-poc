"""Tests of the run folder and its checkpoints (§6.1 of the P06 spec)."""

from __future__ import annotations

import dataclasses
import json
import os
import subprocess
from datetime import UTC, datetime
from pathlib import Path
from types import SimpleNamespace

import pytest
import torch
from learner_tools import make
from motion_trainer import run_folder
from motion_trainer.config import load
from motion_trainer.envs import EnvInfo
from motion_trainer.run_folder import Checkpoint, RunFolder, RunFolderError, Start, describe_start

CONFIG = """\
name = "pendulum"  # a comment with N·m
seed = 7
torch_threads = 1
env = { factory = "trainer_toy:make", num_envs = 2, args = {} }
train = { iterations = 4, steps_per_env = 8, checkpoint_every = 2, reward_scale = 0.1 }
network = { hidden = [8], activation = "elu" }

[ppo]
gamma = 0.9
lam = 0.95
clip = 0.2
epochs = 2
minibatches = 2
learning_rate = 1e-3
desired_kl = 0.01
entropy_coef = 0.0
value_coef = 1.0
max_grad_norm = 1.0
""".replace("\n", "\r\n").encode()

INFO = EnvInfo(
    layout_json='{"unit": "N·m",\n "size": 3,\r\n "names": []}\n',
    physics_json='{"step": 0.016}\r\n',
    observation_size=3,
    action_size=1,
    observation_names=("a", "b", "c"),
    reward_terms=(),
)
START = Start(
    time="2026-01-02T03:04:05+00:00",
    first_iteration=0,
    iterations=4,
    command="motion-train pendulum.toml",
    commit="0" * 40,
    dirty=False,
    versions={"python": "3.14.0"},
)


def write_policy(path: Path) -> None:
    """Stands in for the ONNX export."""
    path.write_bytes(b"onnx")


def save(run: RunFolder, iteration: int, info: EnvInfo = INFO) -> Checkpoint:
    """Save a checkpoint with a tiny state."""
    return run.save_checkpoint(iteration, {"weight": torch.ones(2)}, info, write_policy)


@pytest.fixture
def run(tmp_path: Path) -> RunFolder:
    """A new run in a folder with a space and an umlaut."""
    source = tmp_path / "given.toml"
    source.write_bytes(CONFIG)
    return RunFolder.create(tmp_path / "my rüns", CONFIG, load(source))


@pytest.fixture
def repo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A repository with one commit, independent of the machine's git settings."""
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


def git(repo: Path, *args: str) -> str:
    """Run git with an identity of its own and without signing."""
    settings = ("user.name=Test", "user.email=test@example.com", "commit.gpgsign=false")
    options = [part for setting in settings for part in ("-c", setting)]
    done = subprocess.run(
        ["git", *options, *args], cwd=repo, check=True, capture_output=True, encoding="utf-8"
    )
    return done.stdout.strip()


def test_a_new_run_keeps_the_config_byte_for_byte(run: RunFolder) -> None:
    assert run.path.name == "pendulum"
    assert (run.path / "config.toml").read_bytes() == CONFIG
    with pytest.raises(RunFolderError, match="exists"):
        RunFolder.create(run.path.parent, b"other", run.config())
    assert (run.path / "config.toml").read_bytes() == CONFIG
    assert RunFolder.open(run.path).config().seed == 7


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
    assert data["starts"] == [dataclasses.asdict(first), dataclasses.asdict(second)]
    assert RunFolder.open(run.path).starts() == [first, second]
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
    (run.path / "run.json").write_bytes(b'{"starts": [{"time": 1}]}')
    with pytest.raises(RunFolderError, match=r"run\.json"):
        run.starts()
    (run.path / "run.json").write_bytes(b"{")
    with pytest.raises(RunFolderError, match=r"run\.json"):
        run.add_start(START)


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
    (folder / "000020.tmp").mkdir(exist_ok=True)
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


def test_renaming_is_tried_again(run: RunFolder, monkeypatch: pytest.MonkeyPatch) -> None:
    now = [100.0]
    failures = [2]
    replace = os.replace

    def sleep(seconds: float) -> None:
        now[0] += seconds

    def busy(source: Path, target: Path) -> None:
        if failures[0] > 0:
            failures[0] -= 1
            raise PermissionError("in use")
        replace(source, target)

    monkeypatch.setattr(run_folder, "time", SimpleNamespace(monotonic=lambda: now[0], sleep=sleep))
    monkeypatch.setattr(run_folder.os, "replace", busy)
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
