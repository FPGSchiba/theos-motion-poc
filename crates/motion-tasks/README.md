# motion-tasks

The tasks a policy is trained on, built on the environment of `motion-env`. A task is one module
(`standing`) and one line in the bridge's list of tasks; the parts every task shares (ranges, the
random generator, the shove schedule) know nothing of any task.

## The parts

| Part | Job |
|---|---|
| `ranges` | a closed range `[low, high]` with its check against the limits of an AC and its draw from a `ChaCha8Rng` |
| `standing::settings` | the settings of the standing task, read from the factory's JSON or from a whole `config.toml`; unknown keys, missing keys and ranges beyond the limits are refused by key |
| `TaskError` | what a task refuses; its texts name the key, file or part |

## Settings

`Settings::from_json` reads what the factory `motion_bridge:make_task` gets;
`Settings::from_training_config` reads `[env.args.settings]` of a whole config such as
`configs/standing.toml`. A range may be narrower than the limit of its AC (`LIMITS`), never wider.

## Tests

The tests need no motion data. Behaviour tests are in `tests/tasks/`.
