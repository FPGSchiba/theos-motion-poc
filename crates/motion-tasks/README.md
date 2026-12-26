# motion-tasks

The tasks a policy is trained on, built on the environment of `motion-env`. A task is one module and
one line in the bridge's list of tasks; the parts every task shares know nothing of any task.

| Task | What the policy learns | Config |
|---|---|---|
| `standing` | to keep the doll upright under shoves, without a helper | `configs/standing.toml` |
| `imitation` | corrections to the walk clip's joint angles, so that the doll follows it on bumps and under shoves while its helper is taken away | `configs/imitation.toml` |

## The shared parts

| Part | Job |
|---|---|
| `ranges`, `limits` | a closed range `[low, high]` with its check and its draw from a `ChaCha8Rng`; the limits of MP-09.1 |
| `config` | settings from the factory's JSON or from `[env.args.settings]` of a whole `config.toml`; errors name the full key |
| `randomise`, `shoves`, `delay` | the randomised body, the shove schedule, the control delay |
| `observe`, `layout_terms` | observation terms of a body, and the terms of a layout |
| `parts`, `numbers`, `broken` | parts by role and the body file; lengths and finite numbers; when a state is broken |
| `TaskError` | what a task refuses; its texts name the key, file or part |

## `imitation`

`Imitation` drives the doll with `motion_drive::Driver`, as P08 does, and adds the policy's correction
to the clip's targets: a correction of 0 is P08's doll, bit for bit.

| Part | Job |
|---|---|
| `settings`, `levels`, `files` | the settings; the levels of the curriculum and their rules; the body and the clip, held to the hashes of the settings |
| `episode`, `generated` | an episode from a seed and a level; the 40 generated shove scenes of R3 |
| `reference`, `layout`, `observe`, `correction` | the clip at a time; the layout `imitation`; what the policy sees; the corrected target |
| `reward`, `lost` | the reward terms; when the doll is too far from the clip |

- A **reward term** is one function and one line in `reward::TERMS`, with its weight (and σ) under
  `[env.args.settings.reward.<name>]`.
- The **level** comes from the trainer: `make_task(…, level=k, levels=n)` adds
  `curriculum = {"level": k, "levels": n}` to the settings. `reset(seed)` alone decides the episode of a
  level.
- `reset_to(stage)` plays a given scene as it is, for `motion eval imitation`: no randomised body, no
  delay, and no end because the doll is lost.

## Settings

Every key is required and an unknown one is refused by name. A range may be narrower than the limit of
MP-09.1, never wider.

## Tests

The tests need no motion data: they use a synthetic walk. Behaviour tests are in `tests/tasks/`. Those
with the real clip run with `cargo nextest run -p motion-tasks --run-ignored only` after
`motion fetch-clips`.
