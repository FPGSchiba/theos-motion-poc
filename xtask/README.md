# xtask

Library and binary. The gate tooling (`docs/gate.md`). Run it as `cargo xtask`.

## Origin

This xtask is a copy of the one in theos-editor at commit `857780e`, cut and renamed for this
repository (`docs/specs/phases/P00-foundation-and-gate.md` §4). Later fixes in the editor are
carried over by hand.

## Commands

| Command | What it does |
|---|---|
| `gate [--only <checks>] [--skip <checks>]` | runs every check that needs no pull request, in order, and prints one table; the CI jobs run it too |
| `fmt`, `clippy`, `test`, `docs`, `deny`, `lints`, `commit-msg`, `data-licences`, `results`, `ac-trace`, `python` | one check of the gate on its own; `ac-trace --phase PNN` names the phase; `results-check` is another name of `results` |
| `tools` | checks the installed tools against `gate/tools.toml`; `--install` installs cargo-nextest and cargo-deny and says how to get uv |
| `pr` | `pr-title` and `pr-body` for the pull request of a CI run; on their own they take `--title` and `--body-file` |
| `approval` | the check of the label `approved`; only in CI |
| `needs <checks>` | says whether the change needs any of these checks; CI asks before it installs their tools |
| `pr-watch [<n>]` | watches a pull request, see below |
| `github check`, `github apply` | compares the settings of the repository with `gate/`, or changes them; `apply` only after Jann has agreed |

A command exits with 0 when it passed, 1 when it found something and 2 when it could not run;
`pr-watch` has its own codes, below. `cargo xtask <command> --help` has the details. A new check is
one module in `src/checks/`, one variant of `Check` in `src/verdict.rs` and one row in
`docs/gate.md` §1.

## pr-watch

`cargo xtask pr-watch [<n>] [--interval <seconds>]` watches pull request `n`, by default the one of
the branch, until it is merged or closed (default interval 30 s, minimum 10 s). With `--after-merge`
it watches the checks of a merged pull request until they finish. It prints one line per change of
state, shaped `pr #<n> · <STATE> · <next action>`, with the states `MERGED`, `CLOSED`, `CONFLICT`,
`FAIL`, `WAITING FOR JANN`, `BEHIND`, `PENDING` and `GREEN`, and `GITHUB ERROR` after 5 failed
polls. It exits 0 when the pull request is merged or closed, 1 when it cannot be watched, for
example because it does not exist or `gh` is not logged in, or when `--after-merge` finds it still
open, and 2 on an error, for example when its output cannot be written. Sessions run it under Claude
Code's Monitor tool (`CLAUDE.md`, "CI and pull requests").
