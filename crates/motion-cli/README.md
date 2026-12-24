# motion-cli

The `motion` command. Each command is one module in `src/commands/` with its `Args` and a `run`
function, one line in the `Command` enum and one match arm.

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
