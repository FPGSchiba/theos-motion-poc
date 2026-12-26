"""Tests of the curriculum: the judgement of a segment and the levels of a run (spec §5.7)."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

import pytest
from motion_trainer import loop
from motion_trainer.curriculum import Segment, judge, next_level
from motion_trainer.envs import EnvironmentProblem
from motion_trainer.run_folder import RunFolder, RunFolderError
from trainer_configs import small
from trainer_levels import config, events_of
from trainer_runs import assert_same_run, crash_in, log_lines

SHARES = [1.0, 1.0, 1.0]
CHECKPOINTS = (2, 4, 6, 8, 10)


# AC: MP-10.2
@pytest.mark.parametrize(
    ("timed_out", "episodes", "limit", "expected"),
    [
        (9, 10, 0.9, Segment(1, 0.9, 10, True)),
        (8, 10, 0.9, Segment(1, 0.8, 10, False)),
        (9, 9, 0.9, Segment(1, 1.0, 9, False)),
        (0, 0, 0.9, Segment(1, None, 0, False)),
        (0, 0, 0.0, Segment(1, None, 0, False)),
        (0, 10, 0.0, Segment(1, 0.0, 10, True)),
    ],
    ids=[
        "at the limit",
        "below it",
        "too few episodes",
        "no episode",
        "none at limit 0",
        "limit 0",
    ],
)
def test_a_segment_is_judged_by_its_success_and_episodes(
    timed_out: int, episodes: int, limit: float, expected: Segment
) -> None:
    assert judge(1, timed_out, episodes, 10, limit) == expected


# AC: MP-10.2
def test_the_next_level_rises_by_one_only_when_passed() -> None:
    assert next_level(None, 5) == 1
    assert next_level(Segment(2, 1.0, 10, True), 5) == 3
    assert next_level(Segment(2, 0.5, 10, False), 5) == 2
    assert next_level(Segment(5, 1.0, 10, True), 5) == 5
    assert next_level(Segment(5, 0.5, 10, False), 5) == 5


def train(folder: Path, repo: Path, good: list[int] | None = None, **changes: Any) -> Path:
    """Start a run of the stand-in task in `folder`; the events go to `folder/events.txt`."""
    folder.mkdir(exist_ok=True)
    settings = {"shares": SHARES, "good": [2, 4] if good is None else good, "iterations": 10}
    path = config(folder / "given.toml", events=folder / "events.txt", **{**settings, **changes})
    return loop.start(path, folder, "x", repo).path


def segments(run: Path) -> list[dict[str, Any]]:
    """The `curriculum.json` of every checkpoint of `run`, the oldest first."""
    files = sorted((run / "checkpoints").glob("*/curriculum.json"))
    return [json.loads(file.read_bytes()) for file in files]


# AC: MP-10.2
def test_the_level_rises_at_a_checkpoint_after_a_passed_segment(tmp_path: Path, repo: Path) -> None:
    run = train(tmp_path, repo)
    assert [segment["level"] for segment in segments(run)] == [1, 1, 2, 3, 3]
    assert [segment["passed"] for segment in segments(run)] == [False, True, True, False, False]
    assert [segment["success"] for segment in segments(run)] == [0.0, 1.0, 1.0, 0.0, 0.0]
    assert {segment["episodes"] for segment in segments(run)} == {10}
    levels = [line["level"] for line in log_lines(run)]
    assert levels == [1, 1, 1, 1, 2, 2, 3, 3, 3, 3]


# AC: MP-10.2
def test_environments_are_rebuilt_only_when_the_level_changes(tmp_path: Path, repo: Path) -> None:
    train(tmp_path, repo)
    expected = ["make 1", "close 1", "make 2", "close 2", "make 3", "close 3"]
    assert events_of(tmp_path / "events.txt") == expected


# AC: MP-10.2
@pytest.mark.parametrize("change", ["layout", "reward_terms", "physics"])
def test_a_level_with_another_environment_stops_the_run(
    tmp_path: Path, repo: Path, change: str
) -> None:
    with pytest.raises(EnvironmentProblem, match=change):
        train(tmp_path, repo, good=[0], iterations=4, change_at=2, change=change)
    assert events_of(tmp_path / "events.txt") == ["make 1", "close 1", "make 2", "close 2"]


def assert_same_curriculum(left: Path, right: Path) -> None:
    """Every `curriculum.json` equal byte for byte."""
    names = [f"{iteration:06d}" for iteration in CHECKPOINTS]
    for name in names:
        files = [run / "checkpoints" / name / "curriculum.json" for run in (left, right)]
        assert files[0].read_bytes() == files[1].read_bytes()


# AC: MP-10.2
def test_a_run_cut_after_a_passed_level_resumes_exactly(tmp_path: Path, repo: Path) -> None:
    whole = train(tmp_path / "whole", repo)
    parts = train(tmp_path / "parts", repo, iterations=4)
    assert [segment["level"] for segment in segments(parts)] == [1, 1]
    loop.resume(parts, 10, "x", repo)
    assert_same_run(whole, parts, 10)
    assert_same_curriculum(whole, parts)


# AC: MP-10.2
def test_a_run_that_crashed_in_the_middle_of_a_level_resumes_exactly(
    tmp_path: Path, repo: Path
) -> None:
    whole = train(tmp_path / "whole", repo)
    (tmp_path / "crashed").mkdir()
    with pytest.MonkeyPatch.context() as patch:
        crash_in(patch, 6)
        with pytest.raises(RuntimeError, match="power cut"):
            train(tmp_path / "crashed", repo)
    crashed = tmp_path / "crashed" / "pendulum"
    assert [segment["level"] for segment in segments(crashed)] == [1, 1]
    loop.resume(crashed, None, "x", repo)
    assert_same_run(whole, crashed, 10)
    assert_same_curriculum(whole, crashed)


# AC: MP-10.2
def test_more_iterations_go_on_from_the_level_that_was_reached(tmp_path: Path, repo: Path) -> None:
    whole = train(tmp_path / "whole", repo)
    longer = train(tmp_path / "longer", repo, iterations=6)
    assert [segment["level"] for segment in segments(longer)] == [1, 1, 2]
    loop.resume(longer, 10, "x", repo)
    assert_same_run(whole, longer, 10)
    assert_same_curriculum(whole, longer)


def refuse_resume(tmp_path: Path, repo: Path, damage: Any) -> str:
    """Train two iterations, apply `damage` to the checkpoint's `curriculum.json`, try to resume."""
    run = train(tmp_path, repo, iterations=2)
    file = run / "checkpoints" / "000002" / "curriculum.json"
    damage(file)
    before = events_of(tmp_path / "events.txt")
    with pytest.raises(RunFolderError) as refused:
        loop.resume(run, 4, "x", repo)
    assert events_of(tmp_path / "events.txt") == before, "no environment was built"
    return str(refused.value)


# AC: MP-10.2
def test_a_checkpoint_without_curriculum_json_is_refused(tmp_path: Path, repo: Path) -> None:
    message = refuse_resume(tmp_path, repo, lambda file: file.unlink())
    assert "000002" in message
    assert "curriculum.json" in message


# AC: MP-10.2
def test_a_curriculum_json_that_cannot_be_read_is_refused(tmp_path: Path, repo: Path) -> None:
    message = refuse_resume(tmp_path, repo, lambda file: file.write_bytes(b'{"level": 1'))
    assert "curriculum.json" in message


# AC: MP-10.2
def test_a_level_above_the_levels_is_refused(tmp_path: Path, repo: Path) -> None:
    def raise_level(file: Path) -> None:
        data = json.loads(file.read_bytes())
        file.write_bytes(json.dumps({**data, "level": 4}).encode("utf-8"))

    message = refuse_resume(tmp_path, repo, raise_level)
    assert "curriculum.json" in message
    assert "level 4" in message


# AC: MP-10.2
def test_a_run_without_the_table_writes_the_same_files_and_keys_as_before(
    tmp_path: Path, repo: Path
) -> None:
    path = small(tmp_path / "given.toml")
    run = loop.start(path, tmp_path, "x", repo).path
    files = sorted(file.name for file in (run / "checkpoints" / "000004").iterdir())
    assert files == ["layout.json", "policy.onnx", "state.pt"]
    assert sorted(file.name for file in run.iterdir()) == [
        "checkpoints",
        "config.toml",
        "log.jsonl",
        "run.json",
        "tensorboard",
    ]
    keys = [
        "iteration",
        "env_steps",
        "mean_return",
        "mean_length",
        "value_loss",
        "surrogate_loss",
        "entropy_loss",
        "learning_rate",
        "policy_std",
        "collect_seconds",
        "learn_seconds",
    ]
    assert list(log_lines(run)[0]) == keys
    assert RunFolder.open(run).newest_checkpoint() is not None
