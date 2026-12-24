"""Tests of the training loop (§5.3, §5.4, §6.1 and §6.4 of the P06 spec)."""

from __future__ import annotations

import json
import sys
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import numpy as np
import pytest
import torch
from motion_trainer import loop
from motion_trainer.config import ConfigError
from motion_trainer.envs import EnvironmentProblem
from motion_trainer.run_folder import RunFolderError
from trainer_configs import small
from trainer_git import git
from trainer_runs import crash_in, log_lines
from trainer_scripted import ScriptedEnv

STEPS = 4 * 8  # of one environment in a whole small run


def play(
    env: ScriptedEnv, monkeypatch: pytest.MonkeyPatch, repo: Path, **changes: Any
) -> list[dict[str, Any]]:
    """Train the small config on `env` and return the log."""
    monkeypatch.setitem(sys.modules, "scripted", SimpleNamespace(make=lambda num_envs: env))
    config = small(repo.parent / "scripted.toml", factory="scripted:make", **changes)
    return log_lines(loop.start(config, repo / "runs", "x", repo).path)


# AC: MP-06.1
def test_a_run_leaves_the_folder_of_the_spec(tmp_path: Path, repo: Path) -> None:
    config = small(tmp_path / "given.toml", seed=11)
    torch.set_num_threads(2)
    run = loop.start(config, tmp_path / "runs", "motion-train given.toml", repo)

    assert run.path == tmp_path / "runs" / "pendulum"
    files = {path.relative_to(run.path).as_posix() for path in run.path.rglob("*")}
    events = {name for name in files if name.startswith("tensorboard/")}
    checkpoint = ("state.pt", "policy.onnx", "layout.json")
    assert len(events) == 1
    assert files - events == {
        "config.toml",
        "run.json",
        "log.jsonl",
        "tensorboard",
        "checkpoints",
        *(f"checkpoints/{name}" for name in ("000002", "000004")),
        *(f"checkpoints/{name}/{file}" for name in ("000002", "000004") for file in checkpoint),
    }
    assert (run.path / "config.toml").read_bytes() == config.read_bytes()
    data = json.loads((run.path / "run.json").read_text(encoding="utf-8"))
    assert data["seed"] == 11
    [start] = data["starts"]
    assert start["commit"] == git(repo, "rev-parse", "HEAD")
    assert (start["first_iteration"], start["iterations"]) == (0, 4)
    assert start["command"] == "motion-train given.toml"
    lines = log_lines(run.path)
    assert [line["iteration"] for line in lines] == [1, 2, 3, 4]
    assert [line["env_steps"] for line in lines] == [16, 32, 48, 64]
    assert all(line["collect_seconds"] > 0 and line["learn_seconds"] > 0 for line in lines)
    assert torch.get_num_threads() == 1


def test_every_segment_starts_with_its_own_seed(repo: Path, monkeypatch: Any) -> None:
    seeded: list[int] = []
    manual_seed = torch.manual_seed

    def record(seed: int) -> Any:
        seeded.append(seed)
        return manual_seed(seed)

    monkeypatch.setattr(torch, "manual_seed", record)
    env = ScriptedEnv(np.ones((STEPS, 2)), ends={(3, 0)})
    play(env, monkeypatch, repo, seed=5)
    segments = [loop.segment_seed(5, 0), loop.segment_seed(5, 2)]
    assert env.seeds == segments
    assert seeded == [5, *segments]
    assert segments[0] != segments[1]
    assert segments[1] == int(np.random.SeedSequence([5, 2]).generate_state(1)[0])


def test_returns_and_lengths(repo: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    rewards = np.stack([np.arange(STEPS), 100.0 + np.arange(STEPS)], axis=1)
    # Iteration 1: one ends early, both end in the last step. 2: none, and the segment's end cuts
    # both off. 3: one ends. 4: one that began in iteration 3 ends.
    ends = {(2, 0), (7, 0), (7, 1), (20, 1), (26, 0)}
    lines = play(ScriptedEnv(rewards, ends), monkeypatch, repo, reward_scale=0.001)

    first = [rewards[0:3, 0].sum(), rewards[3:8, 0].sum(), rewards[0:8, 1].sum()]
    assert [line["mean_return"] for line in lines] == [
        pytest.approx(sum(first) / 3),
        None,
        rewards[16:21, 1].sum(),
        rewards[16:27, 0].sum(),
    ]
    assert [line["mean_length"] for line in lines] == [pytest.approx(16 / 3), None, 5, 11]


def test_reward_terms_are_averaged(repo: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    terms = np.random.default_rng(0).normal(size=(STEPS, 2, 2)).astype(np.float32)
    env = ScriptedEnv(np.ones((STEPS, 2)), terms=terms, term_names=("upright", "effort"))
    lines = play(env, monkeypatch, repo)
    means = terms.reshape(4, 16, 2).astype(np.float64).mean(axis=1)
    for line, (upright, effort) in zip(lines, means, strict=True):
        assert line["reward_terms"] == pytest.approx({"upright": upright, "effort": effort})


@pytest.mark.parametrize(
    ("changes", "error"),
    [
        ({"iterations": 5}, ConfigError),
        ({"device": "cuda"}, ConfigError),
        ({"factory": "trainer_toy:missing"}, EnvironmentProblem),
        ({"factory": "trainer_toy:_single"}, TypeError),
    ],
    ids=["iterations", "device", "factory", "arguments"],
)
def test_a_wrong_config_leaves_no_folder(
    tmp_path: Path,
    repo: Path,
    monkeypatch: pytest.MonkeyPatch,
    changes: dict[str, Any],
    error: type[Exception],
) -> None:
    monkeypatch.setattr(torch.cuda, "is_available", lambda: False)
    with pytest.raises(error):
        loop.start(small(tmp_path / "wrong.toml", **changes), tmp_path / "runs", "x", repo)
    assert not (tmp_path / "runs").exists()


def test_a_run_without_a_commit_leaves_no_folder(tmp_path: Path, repo: Path) -> None:
    config = small(tmp_path / "given.toml")
    with pytest.raises(RunFolderError, match="commit"):
        loop.start(config, tmp_path / "runs", "x", tmp_path)
    assert not (tmp_path / "runs").exists()


def test_a_loss_that_is_not_finite_stops_the_run(
    repo: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    rewards = np.ones((STEPS, 2))
    rewards[17] = 1e30  # finite, but its square is not in float32
    env = ScriptedEnv(rewards)
    with pytest.raises(loop.TrainingProblem, match=r"value_loss .*iteration 3"):
        play(env, monkeypatch, repo)
    run = repo / "runs" / "pendulum"
    assert [line["iteration"] for line in log_lines(run)] == [1, 2]
    assert [path.name for path in (run / "checkpoints").iterdir()] == ["000002"]
    assert env.closed


def test_broken_weights_are_not_saved(repo: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    update = loop.Learner.update
    updates: list[int] = []

    def broken(learner: loop.Learner, observations: np.ndarray) -> Any:
        stats = update(learner, observations)
        updates.append(1)
        if len(updates) == 4:  # the last step of the optimiser, after every loss was computed
            with torch.no_grad():
                learner.algorithm.critic.mlp[0].bias[0] = torch.nan
        return stats

    monkeypatch.setattr(loop.Learner, "update", broken)
    with pytest.raises(loop.TrainingProblem, match=r"critic.*bias.*iteration 4"):
        play(ScriptedEnv(np.ones((STEPS, 2))), monkeypatch, repo)
    checkpoints = repo / "runs" / "pendulum" / "checkpoints"
    assert [path.name for path in checkpoints.iterdir()] == ["000002"]


def test_the_copy_of_the_config_is_what_the_run_used(
    tmp_path: Path, repo: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    config = small(tmp_path / "given.toml", factory="scripted:make")
    given = config.read_bytes()

    def make(num_envs: int) -> ScriptedEnv:
        config.write_bytes(b"edited meanwhile")
        return ScriptedEnv(np.ones((STEPS, num_envs)))

    monkeypatch.setitem(sys.modules, "scripted", SimpleNamespace(make=make))
    run = loop.start(config, tmp_path / "runs", "x", repo)
    assert (run.path / "config.toml").read_bytes() == given


def test_the_environment_is_closed_after_an_error(
    repo: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    refused = ScriptedEnv(np.ones((STEPS, 3)))
    with pytest.raises(EnvironmentProblem, match="num_envs"):
        play(refused, monkeypatch, repo)
    assert refused.closed

    crash_in(monkeypatch, 1)
    crashed = ScriptedEnv(np.ones((STEPS, 2)))
    with pytest.raises(RuntimeError, match="power cut"):
        play(crashed, monkeypatch, repo)
    assert crashed.closed
