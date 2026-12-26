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

from pathlib import Path

from run_fixture import Fixture, make

HERE = Path(__file__).resolve().parent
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


def main() -> None:
    """Train the standing run of four iterations and replace its fixture folder."""
    text = (HERE / "tiny.toml").read_text(encoding="utf-8")
    if text.count(ITERATIONS) != 1:
        raise SystemExit(f"tiny.toml has no single line {ITERATIONS.strip()!r}")
    config = text.replace(ITERATIONS, "iterations = 4\n")
    make(Fixture(name="standing", config=config, readme=README))


if __name__ == "__main__":
    main()
