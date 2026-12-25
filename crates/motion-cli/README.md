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

`bench`, `measure` and `sweep` list the files they will write and the folders they create
(`src/commands/outputs.rs`), and refuse, with the options or paths in the message:

- a file that exists, also as a link that leads nowhere;
- a file that is also another file of the run, or that lies where a folder is needed, such as `--out x`
  with `--strikes x` or `--strikes x/sub`;
- a file whose folder neither exists nor is created (`--strikes a/b` creates `a` and `a/b`, not `a/c`);
- a folder that is, or lies below, something that is no folder.

Paths are compared as absolute paths, with links followed and upper and lower case taken as the same.

## `motion replay`

```text
motion replay <EPISODE> [SECOND] [--save <FILE.rrd>]
```

Shows one or two recorded episodes next to each other in the rerun viewer (it needs
[uv](https://docs.astral.sh/uv/)), or, with `--save`, writes the recording to an `.rrd` file and
opens no viewer. An episode that is cut off is shown as far as it goes, with a warning.
