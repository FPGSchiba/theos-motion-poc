# motion-provenance

Where a result came from: the command line as typed, the git commit and whether tracked files had
changes, and the machine (operating system, architecture, processor, cores). Fills the `command`,
`commit`, `dirty` and `machine` keys of a results file (`motion-formats`). `collect` takes the
arguments, so a Python extension can pass its own; `of_process` uses those of the running process.
