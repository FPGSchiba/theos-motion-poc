# Synthetic run folder of the standing task

**Synthetic.** This is not a trained policy and no result: it is the run folder of four tiny PPO
iterations of `tests/tasks/tiny.toml` (with `iterations = 4`, so it has checkpoints `000002` and
`000004`), made for the tests of `motion eval` in `crates/motion-cli/tests/eval.rs` and the unit
tests of `crates/motion-cli/src/commands/eval/run_folder.rs`. `tensorboard/` is left out.

It is made by a script and never edited by hand. To remake it, from anywhere:

    uv run --locked python tests/tasks/make_eval_fixture.py

Remake it after a change of the trainer's run folder or export, or of the standing task's layout
or physics settings.
