"""Tests of the command `motion-train` (§5.5 of the P06 spec)."""

from __future__ import annotations

import logging
from pathlib import Path

import pytest
from motion_trainer import cli, loop
from motion_trainer.config import ConfigError
from motion_trainer.envs import EnvironmentProblem
from motion_trainer.run_folder import RunFolder, RunFolderError
from trainer_configs import small
from trainer_runs import log_lines


@pytest.fixture(autouse=True)
def working_folder(repo: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """Run every command in a git checkout of its own."""
    monkeypatch.chdir(repo)
    return repo


def errors(caplog: pytest.LogCaptureFixture) -> list[logging.LogRecord]:
    """The logged errors."""
    return [record for record in caplog.records if record.levelno >= logging.ERROR]


def test_a_new_run_and_its_continuation(working_folder: Path, tmp_path: Path) -> None:
    config = small(tmp_path / "my config.toml", iterations=2)
    run = working_folder / "runs" / "pendulum"
    assert cli.main([str(config)]) == 0
    assert len(log_lines(run)) == 2
    assert cli.main(["--resume", str(run), "--iterations", "4"]) == 0
    assert len(log_lines(run)) == 4
    first, second = (start.command for start in RunFolder.open(run).starts())
    assert first.startswith("motion-train ")
    assert "my config.toml" in first
    assert second.endswith("--iterations 4")


def test_a_wrong_config_gives_one_line(
    working_folder: Path, tmp_path: Path, caplog: pytest.LogCaptureFixture
) -> None:
    assert cli.main([str(small(tmp_path / "wrong.toml", gamma=2.0))]) == 2
    [record] = errors(caplog)
    assert "ppo.gamma" in record.getMessage()
    assert "\n" not in record.getMessage()
    assert record.exc_info is None
    assert not (working_folder / "runs").exists()


@pytest.mark.parametrize(
    "error",
    [
        ConfigError("the\nreason"),
        RunFolderError("the\nreason"),
        EnvironmentProblem("the\nreason"),
        loop.TrainingProblem("the\nreason"),
        PermissionError(13, "the reason", "state.pt"),
    ],
    ids=lambda error: type(error).__name__,
)
def test_expected_errors_give_one_line(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture, error: Exception
) -> None:
    def fail(*_: object) -> None:
        raise error

    monkeypatch.setattr(loop, "start", fail)
    assert cli.main(["x.toml"]) == 2
    [record] = errors(caplog)
    assert "the reason" in record.getMessage()
    assert record.exc_info is None
    if isinstance(error, OSError):
        assert "state.pt" in record.getMessage()


def test_a_factory_that_refuses_gives_one_line(
    working_folder: Path, tmp_path: Path, caplog: pytest.LogCaptureFixture
) -> None:
    config = small(tmp_path / "refused.toml", factory="trainer_toy:refuse")
    assert cli.main([str(config)]) == 2
    [record] = errors(caplog)
    assert "unknown task for 2 environments" in record.getMessage()
    assert record.exc_info is None
    assert not (working_folder / "runs").exists()


def test_a_bug_keeps_its_traceback(monkeypatch: pytest.MonkeyPatch) -> None:
    def fail(*_: object) -> None:
        raise ZeroDivisionError

    monkeypatch.setattr(loop, "start", fail)
    with pytest.raises(ZeroDivisionError):
        cli.main(["x.toml"])


@pytest.mark.parametrize(
    "arguments",
    [
        [],
        ["x.toml", "--iterations", "4"],
        ["--iterations", "4"],
        ["x.toml", "--resume", "runs/x"],
        ["--resume", "runs/x", "--iterations", "many"],
    ],
    ids=" ".join,
)
def test_usage_errors(arguments: list[str], capsys: pytest.CaptureFixture[str]) -> None:
    with pytest.raises(SystemExit) as stopped:
        cli.main(arguments)
    assert stopped.value.code == 2
    assert "usage: motion-train" in capsys.readouterr().err
