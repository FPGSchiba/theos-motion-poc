# motion-cli

The `motion` command. Each command is one module in `src/commands/` with its `Args` and a `run`
function, one line in the `Command` enum and one match arm.

## `motion bench`

```text
cargo run --release -p motion-cli -- bench --out <file> [--dolls 1,9,30] [--steps 600]
```

Times a step of the simulation with 1, 9 and 30 dolls in one world (`motion_sim::bench`) and writes
the median and the 99th percentile, in ms, to a results file (`docs/contracts/results.md`).

Run it from the root of a checkout: it reads `bodies/human.body.ron` there, and the commit comes
from the current folder. `--out` must not exist, and its folder must; both are checked before
anything is measured. Build with `--release`: the times of a debug build say little, and the file
records which build it was. Nothing else should run on the machine meanwhile.

## `motion fetch-clips`

```text
motion fetch-clips [--list clips/clips.ron] [--data data]
```

Fetches the clips of the list, retargets them to the body and records them in `data/LICENSES.md`. Run
it from the root of the repository. It prints per clip what the joints' axes dropped, what goes beyond
joint limits, how low the feet get and how fast the hands are, and fails when a clip failed.

## `motion measure`

```text
motion measure <scenes>… --episodes <folder> --out <file> [--strikes <folder>]
```

Measures the recorded episodes (`*.episode.msgpack`) of the scenes with `motion-metrics` and writes
a results file (`docs/contracts/results.md`) with the command line, commit and machine of this
run. A scene argument is a scene file or a folder with `*.scene.ron` files. `--strikes` also writes
one strike report per episode, creating the folder.

Nothing is overwritten. An existing `--out` or report (reports are checked before the first
file is written), a missing folder for `--out`, `--out` named like a report and every error of the
measurement end the command with exit code 1 and leave no new file. Notes (skipped episodes,
strikes that cannot be searched) go to stderr. Run it in a git checkout: the commit comes from the
current folder.

## `motion replay`

```text
motion replay <EPISODE> [SECOND] [--save <FILE.rrd>]
```

Shows one or two recorded episodes next to each other in the rerun viewer (it needs
[uv](https://docs.astral.sh/uv/)), or, with `--save`, writes the recording to an `.rrd` file and
opens no viewer. An episode that is cut off is shown as far as it goes, with a warning.
