# motion-cli

The `motion` command. Each command is one module in `src/commands/` with its `Args` and a `run`
function, one line in the `Command` enum and one match arm.

`motion replay <EPISODE> [SECOND] [--save <FILE.rrd>]` shows one or two recorded episodes next to
each other in the rerun viewer (it needs [uv](https://docs.astral.sh/uv/)), or, with `--save`, writes
the recording to an `.rrd` file and opens no viewer. An episode that is cut off is shown as far as it
goes, with a warning.
