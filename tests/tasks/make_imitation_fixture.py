"""Writes the run folder of the tests of `motion eval imitation`: `imitation-run/` of the CLI.

Run it from anywhere, without arguments, after a change of the trainer's run folder, of its export
or of the imitation task's layout, settings or physics:

    uv run --locked python tests/tasks/make_imitation_fixture.py

It trains `imitation-tiny.toml` as it is (four iterations, checkpoints after 2 and 4, a level for
each, both passed) in a temporary git checkout that holds the human body and, as its `data` folder,
the synthetic clips of `tests/fixtures/imitation-data` of the CLI. The policy is trained for four
tiny iterations only: the fixture is synthetic, and its `README.md`, written here too, says so. Test
code, not part of the package.
"""

from __future__ import annotations

from pathlib import Path

from run_fixture import FIXTURES, Fixture, make

CONFIG = Path(__file__).resolve().with_name("imitation-tiny.toml")
README = """\
# Synthetic run folder of the imitation task

**Synthetic.** This is not a trained policy and no result: it is the run folder of four tiny PPO
iterations of `tests/tasks/imitation-tiny.toml` on the synthetic walk of `../imitation-data`, made
for the tests of `motion eval imitation` in `crates/motion-cli/tests/eval_imitation.rs`. It has the
checkpoints `000002` (level 1) and `000004` (level 2), both passed since the run asks for no
success. `tensorboard/` is left out.

It is made by a script and never edited by hand. To remake it, from anywhere:

    uv run --locked python tests/tasks/make_imitation_fixture.py

Remake it after a change of the trainer's run folder or export, or of the imitation task's layout,
settings or physics settings.
"""


def main() -> None:
    """Train the tiny imitation run and replace its fixture folder."""
    config = CONFIG.read_text(encoding="utf-8")
    data = {"data": FIXTURES / "imitation-data"}
    make(Fixture(name="imitation", config=config, readme=README, folders=data))


if __name__ == "__main__":
    main()
