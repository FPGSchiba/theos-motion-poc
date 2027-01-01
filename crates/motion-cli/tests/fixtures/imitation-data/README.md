# Synthetic clips for the tests of the imitation and the strike task

**Synthetic, and not motion data.** `clips/walk.clip.json`, `clips/cross_right.clip.json` and
`clips/guard_punch.clip.json` are written by a program from formulas (functions of the time): a walk
of 1 s that moves the pelvis 1.2 m forward, a punch with the right hand, and one that stands still in
guard until frame 32 and is fastest at frame 37. No capture is in them, so the ban on committed motion
data (G8) does not apply. Their `source.title` is "synthetic".

They are the clips of `crates/motion-drive/tests/drive/synthetic.rs` as files, because `sin` of
the standard library may differ between systems, and a run's config holds the hash of its clip.
The Python tests (`tests/tasks/imitation-tiny.toml` and `strike-tiny.toml`) and the tests of the CLI
use them as their `data` folder. A test in `motion-drive` checks that the files still equal the formulas.

They are made by a program and never edited by hand. To remake them, from the root of the
repository, and then update the hashes in `tests/tasks/imitation-tiny.toml` and `strike-tiny.toml`:

    cargo run -p motion-drive --example synthetic_clips -- crates/motion-cli/tests/fixtures/imitation-data
