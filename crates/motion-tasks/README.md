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
| `tracking` | what the tasks share whose doll follows a clip, see below |
| `TaskError` | what a task refuses; its texts name the key, file or part |

## `tracking`

`Tracker<R>` is the environment of every task that follows clips. It drives the doll with
`motion_drive::Driver`, as P08 does, and adds the policy's correction to the clip's targets: a
correction of 0 is P08's doll, bit for bit. It writes the 183 shared numbers of the observation and the
14 shared reward terms; `R: Rules` draws an episode and writes what the task has besides them.

| Part | Job |
|---|---|
| `Tracker`, `Rules`, `Shared` | the environment; what a task gives it: the draw of an episode, its plan and goal, its own numbers and reward terms |
| `reference`, `layout`, `observe`, `corrected` | the clip at a time; the shared terms of a layout; what the policy sees; the corrected target |
| `reward`, `lost` | the reward terms; when the doll is too far from the clip |
| `settings`, `files` | the checks and types of the settings, the level a factory gets; the body and the clips, held to the hashes of the settings |

- A **shared reward term** is one function and one line in `reward::TERMS`, with its weight (and σ) under
  `[env.args.settings.reward.<name>]`.
- `reset(seed)` alone decides the episode of a level. `reset_to_plan(stage, plan)`, or `reset_to(stage)`
  for a task without a plan, plays a given scene as it is, for an evaluation: no randomised body, no
  delay, and no end because the doll is lost.

## `imitation`

`Imitation` is `Tracker` with rules that add nothing: the doll follows the walk clip. Every part of
`tracking` it uses has a path in `imitation` too.

| Part | Job |
|---|---|
| `settings`, `levels`, `files` | the settings; the levels of the curriculum and their rules; the body and the clip, held to the hashes of the settings |
| `layout` | the layout `imitation` |
| `episode`, `generated` | an episode from a seed and a level; the 40 generated shove scenes of R3 |

- The **level** comes from the trainer: `make_task(…, level=k, levels=n)` adds
  `curriculum = {"level": k, "levels": n}` to the settings.

## Settings

Every key is required and an unknown one is refused by name. A range may be narrower than the limit of
MP-09.1, never wider.

## Tests

The tests need no motion data: they use a synthetic walk. Behaviour tests are in `tests/tasks/`. Those
with the real clip run with `cargo nextest run -p motion-tasks --run-ignored only` after
`motion fetch-clips`.
