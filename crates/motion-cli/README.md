# motion-cli

The `motion` command. Each command is one module in `src/commands/` with its `Args` and a `run`
function, one line in the `Command` enum and one match arm.

## `motion bench`

```text
cargo run --release -p motion-cli -- bench --out <file> [--dolls 1,9,30] [--steps 600] [--internal-pgs-iterations <n>]
```

Times a step of the simulation with 1, 9 and 30 dolls in one world (`motion_sim::bench`) and writes
the median and the 99th percentile, in ms, to a results file (`docs/contracts/results.md`).

Run it from the root of a checkout: it reads `bodies/human.body.ron` there, and the commit comes
from the current folder. `--out` must not exist, and its folder must; both are checked before
anything is measured. Build with `--release`: the times of a debug build say little, and the file
records which build it was. Nothing else should run on the machine meanwhile.
`--internal-pgs-iterations` (at least 1) sets Rapier's `num_internal_pgs_iterations`; without it the
standard settings are used, and the file records the value.

## `motion compare`

```text
motion compare [--r1 docs/results/r1.json] [--r2 docs/results/r2.json] [--r3 docs/results/r3.json]
               [--look docs/results/look.json] [--r4 <file>]
               [--p08 runs/p08-fixed-scenes] [--p10 runs/imitation-fixed-scenes]
               [--rrd runs/comparison]
               [--out docs/results/comparison.json] [--answer docs/results/answer.md]
```

Judges the results of R1 to R3, and of R4 when its file is given, by the limits of the umbrella spec
(`motion-compare`) and simulates nothing. Every option but `--r4` has the default shown. Run it from the root of the repository.

It writes, in this order:

- **`--rrd`**: `<scene>.rrd` for each of the ten fixed scenes, P08 left and P10 right, for the
  rerun viewer. The folder is created when it is missing, and may not be in the folder of `--out` or
  `--answer`, which holds results only.
- **`--out`**: the report, a results file (`docs/contracts/results.md`) with every measure, its limit
  and its verdict.
- **`--answer`**: the page for a reader, made from the report as it was written.

Everything is read and checked first. `--p08` and `--p10` hold `<scene>.episode.msgpack` for each of the
ten scenes; other files there do not matter. Each recording must be whole and belong to the results:
the same physics settings, setting or checkpoint, and the same values when it is measured again.
`--look` is the judgement of the ten scenes. Without the option and without a file at its default, the
preference is open and the command says so; a file named by hand must exist, and must have been made of
these recordings.

`--r4` is the results file of R4 (`motion eval strike`), for example `docs/results/r4.json`. R4 is
optional: the file has no default, and without the option the page says that R4 was not measured, also
when the file is there. With it the report and the page have the three measures of R4. R4 does not
count for the answer, which rests on R2 and R3. The page also says at how much of its limits the helper
was. The file must be of R4, with the physics settings of the others and 100 strikes of the policy.

The command replaces the files of its last run (see [What is refused](#what-is-refused)). Each file is
written beside its place and renamed, so a failure leaves the old one whole.

### `motion compare look`

```text
motion compare look [--r1 docs/results/r1.json] [--r3 docs/results/r3.json]
                    [--p08 runs/p08-fixed-scenes] [--p10 runs/imitation-fixed-scenes]
                    [--out docs/results/look.json]
```

Shows the ten fixed scenes one after the other in the rerun viewer (it needs
[uv](https://docs.astral.sh/uv/)), P08 left and P10 right, and asks in the terminal which walks
better, then once which is preferred over all of them. Only that last answer is judged. The question
about a pair comes when its viewer is closed. When one was open already, the pair is handed to it and
the question comes at once.

**Only Jann runs it for the committed file**, since it holds his judgement. Anyone else gives a
temporary `--out`.

- The inputs are checked as by `motion compare`, and each recording once more right before it is shown.
- An unknown answer is asked again, and `r` shows the pair again. A pair that could not be shown, also
  because a recording changed or cannot be read, cannot be judged, only shown again. `r` checks the
  recordings again.
- Each answer is said back as it was understood (`walk-bumps-2: P10`), so that a `1` typed too early
  and a `0` after it are noticed.
- In a terminal, a line typed before its question does not count. Through a pipe every line does.
- At the end all answers are listed, and only `y` writes them, to a file that must not exist yet.

`q`, the end of the input, Ctrl+C, `n` at the end, and a missing `uvx` or git stop it with exit code 1.
Then nothing was written, the message says so, and the next run begins with the first
pair. After Ctrl+C a viewer that is still open has to be closed by hand.

## `motion eval`

```text
motion eval standing --run <run folder> --out <file> [--checkpoint <iteration>] [--episodes 100]
                     [--seconds 30] [--seed 9000] [--threads <n>] [--record <folder>]
motion eval imitation --run <run folder> --out <file> [--checkpoint <iteration>]
                      [--r1 docs/results/r1.json] [--threads <n>] [--record <folder>]
motion eval strike --run <run folder> --out <file> [--checkpoint <iteration>]
                   [--r1 docs/results/r1.json] [--threads <n>] [--record <folder>]
```

Plays a trained checkpoint in Rust, without Python, and writes the results file of the task's
question. A task is one subcommand with its own options (`src/commands/eval/<task>.rs`). Run it from
the root of the repository: the body, the clips and the scenes are relative to the current folder.

- **`--run`** is the trainer's run folder. The task's settings and the training speed in the results
  come from it.
- **`standing`** (R2) plays the newest checkpoint, or the one `--checkpoint` names, on randomised
  episodes drawn from `--seed`. `--record` writes every episode.
- **`imitation`** (R3) plays the newest checkpoint whose level was passed, with the helper of that
  level. When none was passed it plays the newest and warns; `--checkpoint` names another. The value
  `level` says which rule chose it (`checkpoint_rule`).
  - The policy plays the ten fixed scenes of `scenes/r1.sweep.ron` and 40 generated ones. The best
    setting without learning, found in `--r1`, plays the same 40. The scenes and their seeds are no
    options.
  - The values are given per `controller` (`policy`, `r1_best`) and `scenes`: `bumps`, `walks`,
    `shoves`, `generated-shoves`, and each fixed scene by its name.
  - The body, the clip and the physics settings must be those of the run and of R1; the clips must be
    fetched. `--record` writes the policy's episodes of the ten fixed scenes, named after them, and
    `motion measure` gives the same numbers for them.
- **`strike`** (R4) chooses the checkpoint as `imitation` does.
  - The policy and the best setting without learning, found in `--r1`, play the same 100 strikes, one
    per episode. The strikes, their number and their seed are no options.
  - The values are given per `controller` (`policy`, `no_learning`). The counts of strikes due, on
    target and on time come also per `notice`, in steps: `7-12`, `13-24`, `25-36`.
  - The body, the clips and the physics settings must be those of the run, and the body and the
    physics settings those of R1 too; the clips must be fetched. `--record` writes the policy's 100
    episodes, `strike-001` to `strike-100`. Their `conditions` hold the due step, the step of the
    notice and the target.

The episodes run in parallel, and `--threads` changes no value but the speed that `standing` reports.
Nothing is overwritten, and everything the command will write is checked before the first step (see
[What is refused](#what-is-refused)). When the run fails afterwards, the recordings and folders it
made are removed again.

## `motion fetch-clips`

```text
motion fetch-clips [--list clips/clips.ron] [--data data]
```

Fetches the clips of the list, retargets them to the body and records them in `data/LICENSES.md`. Run
it from the root of the repository. It prints per clip what the joints' axes dropped, what goes beyond
joint limits, how low the feet get and how fast the hands are, and fails when a clip failed.

## `motion measure`

```text
motion measure <scenes>… --out <file> [--episodes <folder>] [--data data] [--strikes <folder>]
```

Measures episodes with `motion-metrics` and writes a results file (`docs/contracts/results.md`)
with the command line, commit and machine of this run. A scene argument is a scene file or a folder
with `*.scene.ron` files. `--strikes` also writes one strike report per episode, creating the
folder.

- **With `--episodes`** the recorded episodes (`*.episode.msgpack`) of the folder are measured.
- **Without it** every scene is simulated once with the standard physics settings and its own helper,
  if it has one, and that episode is measured. There are no conditions, and the commit is that of
  this program. The scene names become file names (`<scene>.episode.msgpack`, reports), so a name
  that is no file name on every system, or two names that differ only in case, are refused before
  the first scene runs.
- **`--data`** (default `data`) is the folder with the clips. A scene with clips needs them there
  (`motion fetch-clips`), and the episodes of it are compared with its clips. The bodies are read
  relative to the current folder, so without `--episodes` run the command from the root of the
  repository.

Nothing is overwritten, and what the command will write is checked (see
[What is refused](#what-is-refused)): `--out` and the `--strikes` folder before anything is measured,
the reports, whose names are known only after it, before the first file is written. A refused path and
every error of the measurement end the command with exit code 1 and leave no new file. Notes (skipped episodes, strikes that cannot be searched) go to stderr. Run it in a git
checkout: the commit comes from the current folder.

## `motion sweep`

```text
motion sweep --plan <file> --out <file> [--data data] [--recordings <folder>] [--strikes <folder>]
             [--internal-pgs-iterations <n>]
```

Runs a sweep plan (`scenes/r1.sweep.ron`, `motion_drive::sweep`): the grid of helper settings, the
punches and the fixed scenes, and writes the results file of question R1. `--recordings` writes the
episodes of the fixed scenes at the best setting, `--strikes` one strike report per punch; both
folders are created when missing. Run it from the root of the repository, with the clips fetched.

Nothing is overwritten, and everything the command will write is checked before the first step (see
[What is refused](#what-is-refused)). When the run fails afterwards, the recordings and folders it made are removed again.

## What is refused

`bench`, `compare look`, `eval`, `measure` and `sweep` list the files they will write and the folders they create
(`src/commands/outputs.rs`), and refuse, with the options or paths in the message:

- a file that exists, also as a link that leads nowhere;
- a file that is also another file of the run, or that lies where a folder is needed, such as `--out x`
  with `--strikes x` or `--strikes x/sub`;
- a file whose folder neither exists nor is created (`--strikes a/b` creates `a` and `a/b`, not `a/c`);
- a folder that is, or lies below, something that is no folder.

Paths are compared as absolute paths, with links followed and upper and lower case taken as the same.

`compare` is checked in the same way, with one exception: what it writes may exist, because it follows
from its inputs. It refuses a folder in the place of a file, a file at `--out` that is not its report,
and one at `--answer` that does not begin with the first line of its page. An old `<scene>.rrd` is
replaced whatever it holds.

## `motion replay`

```text
motion replay <EPISODE> [SECOND] [--save <FILE.rrd>]
```

Shows one or two recorded episodes next to each other in the rerun viewer (it needs
[uv](https://docs.astral.sh/uv/)), or, with `--save`, writes the recording to an `.rrd` file and
opens no viewer. An episode that is cut off is shown as far as it goes, with a warning.
