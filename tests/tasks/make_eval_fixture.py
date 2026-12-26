"""Writes the run folder of the tests of `motion eval`: `tests/fixtures/standing-run/` of the CLI.

Run it from anywhere, without arguments, after a change of the trainer's run folder, of its export
or of the standing task's layout or physics:

    uv run --locked python tests/tasks/make_eval_fixture.py

It trains a copy of `tiny.toml` with `iterations = 4` (checkpoints after iterations 2 and 4) in a
temporary git checkout that holds the human body, and copies `config.toml`, `run.json`, `log.jsonl`
and every checkpoint folder of the run into the fixture folder, which it replaces; `tensorboard/`
is left out. The policy is trained for four tiny iterations only: the fixture is synthetic, and its
`README.md`, written here too, says so. Test code, not part of the package.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FIXTURE = ROOT / "crates" / "motion-cli" / "tests" / "fixtures" / "standing-run"
RUN_FILES = ("config.toml", "run.json", "log.jsonl")
ITERATIONS = "iterations = 2\n"
README = """\
# Synthetic run folder of the standing task

**Synthetic.** This is not a trained policy and no result: it is the run folder of four tiny PPO
iterations of `tests/tasks/tiny.toml` (with `iterations = 4`, so it has checkpoints `000002` and
`000004`), made for the tests of `motion eval` in `crates/motion-cli/tests/eval.rs` and the unit
tests of `crates/motion-cli/src/commands/eval/run_folder.rs`. `tensorboard/` is left out.

It is made by a script and never edited by hand. To remake it, from anywhere:

    uv run --locked python tests/tasks/make_eval_fixture.py

Remake it after a change of the trainer's run folder or export, or of the standing task's layout
or physics settings.
"""


def git(repo: Path, *args: str) -> None:
    """Run git in `repo` with an identity of its own, without signing or the machine's settings."""
    settings = ("user.name=Fixture", "user.email=fixture@example.invalid", "commit.gpgsign=false")
    options = [part for setting in settings for part in ("-c", setting)]
    subprocess.run(["git", *options, *args], cwd=repo, check=True, capture_output=True)


def checkout(work: Path) -> Path:
    """A git repository with one commit that holds the human body and the config of the run."""
    repo = work / "repo"
    (repo / "bodies").mkdir(parents=True)
    shutil.copyfile(ROOT / "bodies" / "human.body.ron", repo / "bodies" / "human.body.ron")
    text = (HERE / "tiny.toml").read_text(encoding="utf-8")
    if text.count(ITERATIONS) != 1:
        raise SystemExit(f"tiny.toml has no single line {ITERATIONS.strip()!r}")
    config = text.replace(ITERATIONS, "iterations = 4\n")
    (repo / "standing.toml").write_bytes(config.encode("utf-8"))
    git(repo, "init", "--quiet")
    git(repo, "add", ".")
    git(repo, "commit", "--quiet", "--message", "fixture")
    return repo


def main() -> None:
    """Train in a temporary checkout, then replace the fixture folder."""
    from motion_trainer import cli  # the trainer, as `motion train` starts it

    for name in [name for name in os.environ if name.startswith("GIT_")]:
        del os.environ[name]
    os.environ["GIT_CONFIG_GLOBAL"] = os.devnull
    os.environ["GIT_CONFIG_NOSYSTEM"] = "1"
    with tempfile.TemporaryDirectory() as work:
        repo = checkout(Path(work))
        os.chdir(repo)
        try:
            if cli.main(["standing.toml"]) != 0:
                raise SystemExit("the training of the fixture failed")
        finally:
            os.chdir(ROOT)
        run = repo / "runs" / "standing"
        if FIXTURE.exists():
            shutil.rmtree(FIXTURE)
        FIXTURE.mkdir(parents=True)
        for name in RUN_FILES:
            shutil.copyfile(run / name, FIXTURE / name)
        shutil.copytree(run / "checkpoints", FIXTURE / "checkpoints")
    (FIXTURE / "README.md").write_bytes(README.encode("utf-8"))
    sys.stdout.write(f"wrote {FIXTURE}\n")


if __name__ == "__main__":
    main()
