# motion-cli

The `motion` command. Each command is one module in `src/commands/` with its `Args` and a `run`
function, one line in the `Command` enum and one match arm.

- `motion fetch-clips [--list clips/clips.ron] [--data data]`: fetches the clips of the list, retargets
  them to the body and records them in `data/LICENSES.md`. Run it from the root of the repository. It
  prints per clip what the joints' axes dropped, what goes beyond joint limits, how low the feet get
  and how fast the hands are, and fails when a clip failed.
