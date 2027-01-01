"""What the scripts share that write a synthetic run folder for the tests of `motion eval`.

`make_eval_fixture.py` (standing), `make_imitation_fixture.py` and `make_strike_fixture.py` each
name what their run needs; here it is trained in a temporary git checkout and copied. Test code, not
part of the package.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "crates" / "motion-cli" / "tests" / "fixtures"
RUN_FILES = ("config.toml", "run.json", "log.jsonl")


@dataclass(frozen=True)
class Fixture:
    """A run folder to make: the run's name, the text of its config and of the README."""

    name: str
    config: str
    readme: str
    folders: Mapping[str, Path] = field(default_factory=dict)
    """What the checkout holds besides the body: folders to copy, by their name in it."""

    @property
    def folder(self) -> Path:
        """The folder the run is copied to."""
        return FIXTURES / f"{self.name}-run"


def git(repo: Path, *args: str) -> None:
    """Run git in `repo` with an identity of its own, without signing or the machine's settings."""
    settings = ("user.name=Fixture", "user.email=fixture@example.invalid", "commit.gpgsign=false")
    options = [part for setting in settings for part in ("-c", setting)]
    subprocess.run(["git", *options, *args], cwd=repo, check=True, capture_output=True)


def checkout(work: Path, fixture: Fixture) -> Path:
    """A git repository with one commit: the human body, the folders and the config of the run."""
    repo = work / "repo"
    (repo / "bodies").mkdir(parents=True)
    shutil.copyfile(ROOT / "bodies" / "human.body.ron", repo / "bodies" / "human.body.ron")
    for name, source in fixture.folders.items():
        shutil.copytree(source, repo / name)
    (repo / f"{fixture.name}.toml").write_bytes(fixture.config.encode("utf-8"))
    git(repo, "init", "--quiet")
    git(repo, "add", ".")
    git(repo, "commit", "--quiet", "--message", "fixture")
    return repo


def make(fixture: Fixture) -> None:
    """Train in a temporary checkout, then replace the fixture folder; no `tensorboard/`."""
    from motion_trainer import cli  # the trainer, as `motion train` starts it

    for name in [name for name in os.environ if name.startswith("GIT_")]:
        del os.environ[name]
    os.environ["GIT_CONFIG_GLOBAL"] = os.devnull
    os.environ["GIT_CONFIG_NOSYSTEM"] = "1"
    folder = fixture.folder
    with tempfile.TemporaryDirectory() as work:
        repo = checkout(Path(work), fixture)
        os.chdir(repo)
        try:
            if cli.main([f"{fixture.name}.toml"]) != 0:
                raise SystemExit("the training of the fixture failed")
        finally:
            os.chdir(ROOT)
        run = repo / "runs" / fixture.name
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)
        for name in RUN_FILES:
            shutil.copyfile(run / name, folder / name)
        shutil.copytree(run / "checkpoints", folder / "checkpoints")
    (folder / "README.md").write_bytes(fixture.readme.encode("utf-8"))
    sys.stdout.write(f"wrote {folder}\n")
