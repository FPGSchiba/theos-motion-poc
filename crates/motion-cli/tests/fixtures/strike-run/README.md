# Synthetic run folder of the strike task

**Synthetic.** This is not a trained policy and no result: it is the run folder of four tiny PPO
iterations of `tests/tasks/strike-tiny.toml` on the synthetic walk and punch of
`../imitation-data`, made for the tests of `motion eval strike` in
`crates/motion-cli/tests/eval_strike.rs`. It has the checkpoints `000002` (level 1) and `000004`
(level 2), both passed since the run asks for no success. `tensorboard/` is left out.

It is made by a script and never edited by hand. To remake it, from anywhere:

    uv run --locked python tests/tasks/make_strike_fixture.py

Remake it after a change of the trainer's run folder or export, or of the strike task's layout,
settings or physics settings.
