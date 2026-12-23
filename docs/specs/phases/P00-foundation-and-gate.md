# P00 · Foundation and gate — phase spec

Status: accepted when Jann merges this file · 23 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P00
Decision: `docs/decisions/0004-copy-and-trim-the-gate.md`

"The editor" is theos-editor at commit `857780e`. It is read-only for this phase.

## 1. Goal

A repo skeleton in which every later phase can start, and the gate of `docs/gate.md` running
locally and in CI. The gate is copied from the editor's xtask and trimmed.

**Not in this phase:** coverage, releases, sharded or slow tests, UI checks, engine checks, the
`results` check (P01 builds it as `results-check`, MP-01.7), and any simulation or training code.

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-00 Workspace, CI and gate**
- MP-00.1 The workspace builds and tests in CI on Linux; Windows and macOS run on every PR that
  touches code.
- MP-00.2 Every check of `docs/gate.md` §1 runs in a required status check on `main`; branch
  protection matches `docs/gate.md` §6.
- MP-00.3 `cargo xtask gate` gives the same verdicts as CI on Windows and Linux.
- MP-00.4 `approval` fails for a PR that touches a protected path without the label `approved` and
  passes once it is added; CI adds `needs-jann` to such PRs.
- MP-00.5 `ac-trace` fails for a phase AC without a tagged test, Rust or Python, and for a tag naming
  an unknown AC.
- MP-00.6 `pr-body` fails for a description missing a template section; `pr-title` fails for a
  title that is not a Conventional Commit ending with `(PNN)`, `(gate)` or `(docs)`; `commit-msg`
  fails when any commit of the PR is not a Conventional Commit.
- MP-00.7 `python` runs `ruff format --check`, `ruff check` and `pytest` through `uv`, and reports
  "not needed" when the PR changes no Python and no Python project file.
- MP-00.8 `cargo xtask pr-watch <n>` reports `GREEN`, `FAIL`, `BEHIND`, `CONFLICT`,
  `WAITING FOR JANN` or `MERGED` for a pull request.
- MP-00.9 `data/` is ignored by git, and `cargo xtask data-licences` fails when a file in `data/`
  has no entry in `data/LICENSES.md` or its SHA-256 differs.

## 3. State of the art

Checked on 23 Dec 2026. Probes ran on macOS (Apple silicon) with Rust 1.99.1.

| Part | Candidates | Finding | Choice |
|---|---|---|---|
| Gate tool | the editor's xtask; theos-loom's xtask; a new one | The editor's builds here in under a minute and its 876 library tests pass. Loom is an earlier port of it, without `pr-watch` | Copy the editor's; take per-check tools from loom |
| Rust toolchain | 1.99.1 (the editor's pin); 1.100.1 (current stable) | Nothing in P00 needs 1.100. The probes for this phase built on 1.99.1 | 1.99.1 |
| Test runner, dependency check | cargo-nextest, cargo-deny | Newer releases exist (0.9.154, 0.22.3); none is needed | The editor's pins: 0.9.150, 0.20.2 |
| Commit and title rules | [committed](https://github.com/crate-ci/committed), [cocogitto](https://github.com/cocogitto/cocogitto), [action-semantic-pull-request](https://github.com/amannn/action-semantic-pull-request) | Looked up, not probed. Our rules depend on the branch and the umbrella (`(PNN)` endings, `Phase:` footer, known AC ids), so a general tool would still need our own code beside it | The editor's checks, on the crate `git-conventional` |
| Python project | [uv](https://docs.astral.sh/uv/), [ruff](https://docs.astral.sh/ruff/), [pytest](https://docs.pytest.org/) | Fixed by G6. Probed together on Python 3.14: lock, format, lint, tests, custom marker | uv 0.13.17 (the probed version; 0.14.0 is six days old), ruff 0.17.8, pytest 9.2.0 |
| Python version | 3.13, 3.14, 3.15 | PyTorch 2.16.0 has Windows x64 and macOS arm64 wheels for all three | 3.14 |
| Reading Python in xtask | [`ruff_python_parser`](https://crates.io/crates/ruff_python_parser), `tree-sitter-python`, `rustpython-parser` | Ruff's parser is MIT, released 17 Dec 2026, builds on 1.99.1, and tells comments from strings. `rustpython-parser` last released in 2024. `tree-sitter-python` was not probed | `ruff_python_parser`, pinned exactly |
| Reasons on `noqa`, `skip`, `xfail` | ruff rules | `PGH004` finds a `noqa` without codes. In the probe no rule reported a missing reason, or a bare `skip` or `xfail` | Own rule in the `python` check |
| Data licences | [reuse](https://reuse.software/) | Made for licence headers of tracked files; our clips are untracked and need URL, date and hash | Own check, small |
| Workflow linting | [actionlint](https://github.com/rhysd/actionlint) 1.7.12, [zizmor](https://github.com/zizmorcore/zizmor) 1.33.1 | On the editor's workflows actionlint is clean; zizmor's only high findings are in the release workflow, which is not copied | Run both once by hand in this phase; not part of the gate |

**Are we rebuilding something that exists?** No: the gate is copied, and the two new checks have no
tool that does them. **Is the plan still the state of the art?** Yes; the newer versions above are
upgrades to make later in a `gate/` PR.

## 4. Architecture

Jann chose option A on 23 Dec 2026.

| Option | Trade-off |
|---|---|
| **A. Copy and trim (chosen)** | About 11,000 lines of code (estimate) for a PoC, but proven, and fixes in the editor stay easy to carry over |
| B. Copy, but make `lints` scan the sources instead of asking cargo what it compiles | Up to about 1,900 fewer lines, but new code in the check that guards against shortcuts |
| C. Rewrite small | About 3,000 lines, but it meets again the edge cases the editor has fixed; the umbrella says "ported" |

The design of the copied xtask stays: a check is a pure core (inputs in, `Verdict` out); git, cargo
and GitHub are started in one place each; the CI jobs run `cargo xtask gate --only …`, so CI and a
local run share one code path.

### 4.1 What happens to each module

| Fate | Modules |
|---|---|
| **Copied, names adapted** | `branch`, `changes`, `ci`, `conventional`, `error`, `files`, `git`, `github`, `github_output`, `globs`, `markdown`, `process`, `repo_path`, `report`, `view`, `watch`; checks `approval`, `commit_msg`, `lints`, `pr_body`, `pr_title` |
| **Copied and cut** | `main`, `gate`, `verdict`, `scope`, `needs`, `code_paths`, `tools`, `umbrella`; checks `cargo_cmds`, `ac_trace` |
| **Rewritten** | the `platforms` workflow (a plain matrix; no xtask module), the workflow tests |
| **New** | checks `python`, `data_licences`; `python_source` (reads Python files, shared by `python` and `ac_trace`) |
| **Not copied** | `caches`, `generator_check`, `platforms`, `release`, `shards`, `ui_tools`, `worktree`, `gate_doc_readers`; checks `coverage`, `engine_free`, `slow`, `ui`; `ac_trace::junit`, `ac_trace::ts_tags` |

A copied module comes with its tests. Tests of things that are not copied are deleted with them. A
copied test's `CE-…` tag becomes the `MP-00.…` id it proves, or is removed.

### 4.2 Names that change

- Acceptance criteria are `MP-NN.N`; the editor's optional letter after the group is dropped.
- The phase table of the umbrella has no `Repo` column, so `umbrella` reads only `Phase` and `Name`,
  and `ac_trace` loses its rule for phases built in another repository.
- The commit scopes are those of `CONTRIBUTING.md` §2. The `release-plz-*` branch kind goes.

## 5. Design

### 5.1 Repo skeleton

```text
Cargo.toml              workspace: members = ["crates/*", "xtask"], exclude = ["reference"]
Cargo.lock  rust-toolchain.toml  deny.toml  clippy.toml  .gitattributes
.cargo/config.toml      the alias `cargo xtask`, building into target/xtask-bin
.config/nextest.toml    copy of gate/nextest.toml
crates/.gitkeep         P01 adds the first crate
gate/                   lints, cfg-names, clippy, nextest, code-paths, protected-paths, tools,
                        repo-settings (TOML); ruleset-main.json
xtask/
pyproject.toml  uv.lock  .python-version
tests/                  Python tests; conftest.py
```

- `crates/.gitkeep` is needed: without any entry in `crates/`, cargo refuses the glob (probed).
- `reference/` is outside the workspace, ruff, pytest, `lints` and `ac-trace`.
- `clippy.toml` keeps the editor's settings for tests and drops its ban on `std` float functions:
  that ban serves equal bits across platforms, and G3 asks for equal bits on one machine.
- `deny.toml` drops the editor's engine source, zlib bans and advisory exceptions, and allows
  `Unicode-DFS-2016`, which a dependency of ruff's parser uses.
- `.gitattributes` sets LF for all text files. `.gitignore` gains `.idea/`.
- No crate is created for later phases; each phase decides its own (G13).

### 5.2 Python project

One project at the root, `package = false`, `requires-python = ">=3.14,<3.15"`, with ruff and pytest
in the `dev` group at exact versions. `[tool.ruff]` selects the rule sets of `docs/gate.md` §2, plus
`PGH004`, sets the line length to 100 and excludes `reference/`.

`tests/conftest.py` defines the marker `needs("<what>")` of `CONTRIBUTING.md` §4: a marked test is
skipped with the reason `needs <what>` unless pytest gets `--needs <what>`. Its own tests are the
first Python tests, so pytest never runs an empty suite.

### 5.3 The `python` check

In order, and all of them even after a failure:

1. `uv run --locked ruff format --check`
2. `uv run --locked ruff check`
3. `uv run --locked pytest -o addopts= --strict-markers --strict-config` (`-o addopts=` keeps
   `pyproject.toml` from deselecting tests)
4. the reasons rule, over every tracked `.py` and `.pyi` file outside `reference/` and fixtures

**The reasons rule** reports:

- a suppression comment without a reason: `noqa`, `ruff: noqa`, `ruff: ignore`, `ruff: disable` and
  `type: ignore`. The accepted form is the comment, then ` - ` and text:
  `# noqa: F401 - re-exported`;
- `pytest.mark.skip`, `skipif`, `xfail`, `pytest.skip()` and `pytest.xfail()` whose reason is
  missing or an empty string. `skip()` and `xfail()` may give it as the first argument;
- a ruff configuration outside the root `pyproject.toml`: `ruff.toml`, `.ruff.toml`, or a
  `[tool.ruff]` table in another `pyproject.toml`.

Names are resolved through the file's own imports (`import pytest as pt`, `from pytest import
mark`). Anything more indirect is left to the reviews (engineering directive 4). A finding names the
file, the line and what is wrong, and never repeats the source text, because the CI runner reads
commands from output.

### 5.4 The `data-licences` check

The table in `data/LICENSES.md` is read with the shared Markdown reader. `File` is the path relative
to `data/`, with `/`. The check fails when:

1. git tracks a file in `data/` other than `LICENSES.md`;
2. git tracks a file with a motion extension (`.bvh`, `.fbx`, `.c3d`, `.amc`, `.asf`) outside a
   `tests/fixtures/` folder, where synthetic fixtures live;
3. a file in `data/`, at any depth, has no entry;
4. a file's SHA-256 differs from its entry;
5. the table is malformed: missing column, empty cell, a path that is absolute or has `..`, a file
   listed twice, or a hash that is not 64 hex digits.

An entry whose file is not on this machine is a note, not a failure: CI and fresh worktrees have no
data. So rules 3 and 4 only do work on a machine with data, and in the tests.

The check does not judge whether a licence is allowed; `motion fetch-clips` does (MP-03.4).

### 5.5 `ac-trace`

Rust tags work as in the editor. A Python tag is a `# AC: MP-NN.N[, MP-NN.N]*` comment directly
above a test function or its decorators. A test function is `test_*` at the top level or in a
`Test*` class, in a `test_*.py` or `*_test.py` file. A tag anywhere else is a finding.

A Python test does not count as proof when it, its class or its module carries `skip`, `skipif`,
`xfail` or `needs`, or when `pytest.skip()` is a statement directly in its body. This matches Rust,
where an `#[ignore]`d test does not count.

The phase comes from a `phase/PNN-…` branch or `--phase PNN`. Without a phase only the rules for
tags apply.

### 5.6 When a check is not needed

`gate/code-paths.toml` decides, as in the editor, and every uncertain case runs more, not less:

| Change | Runs |
|---|---|
| Only non-code paths (`docs/**`, `reference/**`, `README.md`, `CLAUDE.md`, `.claude/**`) | `commit-msg` |
| Those and gate documents (umbrella, `docs/gate.md`) | `tools`, `commit-msg`, `lints`, `ac-trace`, and `test` for xtask only |
| Anything else; any `phase/` branch; a push to `main`; a manual or weekly run | every check |

`python` has one more rule, from MP-00.7. On a pull request or a local run, a `phase/` branch
included, it runs only when a changed path matches the list `python` of that file: `**/*.py`,
`**/*.pyi`, `**/pyproject.toml`, `uv.lock`, `.python-version`, all outside `reference/`. If the
changed paths cannot be read or there are none, it runs.

### 5.7 Tools

`gate/tools.toml` pins cargo-nextest, cargo-deny and uv; ruff and pytest are pinned by `uv.lock`.
Each check names the tools it needs, as in loom, and the `tools` check that opens every gate run
looks only at the tools of the selected checks. So the `python` job needs no nextest, and the
`test` job no uv.

### 5.8 CI

| Workflow | Jobs | Trigger |
|---|---|---|
| `ci` | `gate` (`--skip test,python`), `test` (`--only test`), `python` (`--only python`) | pull request, push to `main`, manual |
| `pr` | `pr` (`pr-title`, `pr-body`) | pull request, edits included |
| `approval` | `approval` | pull request, edits and labels included |
| `platforms` | `select`, then `windows` and `macos` (`--only clippy,test,python`) | pull request, weekly, manual |
| `settings` | compares the live repository with `gate/` | weekly, manual |

- `select` asks `xtask needs clippy,test,python`; for a change without code no OS job starts.
- Actions are pinned by commit, permissions are read-only except for `approval`, and no `run:` step
  contains an expression with text of the pull request.
- Build caches and the xtask binary are saved only on `main` and by the weekly run. GitHub removes
  old caches itself, so nothing prunes them.
- `approval` runs the gate of the base commit, not the one the pull request brings. For the P00 pull
  request, whose base has no gate, it runs the head's.
- An approval belongs to the content Jann saw: when protected content changes afterwards, CI removes
  `approved`, as in the editor.
- The labels `windows` and `macos` of the editor are not copied; every PR with code runs both.

### 5.9 GitHub settings

`gate/repo-settings.toml` and `gate/ruleset-main.json` hold the settings of `docs/gate.md` §6: squash
merges only, auto-merge on, branches deleted after merge, linear history, no force push or deletion,
branches up to date, no bypass, and the required checks `gate`, `test`, `python`, `pr` and
`approval`. Today the repository has none of this.

Order, because a required check must exist before it is required:

1. The P00 PR runs all workflows. Jann approves and merges it by hand.
2. With Jann's explicit go-ahead, the session runs `cargo xtask github apply`.
3. `cargo xtask github check` must report no difference; its output goes into `docs/status.md`.

### 5.10 PR watch

Copied. Besides the six states of MP-00.8 it prints `PENDING` and `CLOSED`, which `docs/gate.md` does
not list.

## 6. How each criterion is proven

| AC | Tests | Also shown live |
|---|---|---|
| MP-00.1 | workflow tests: Linux jobs on every PR, both OS jobs for code | the P00 PR's own runs |
| MP-00.2 | every row of `docs/gate.md` §1, except `results`, runs in the job it names; those jobs are the ruleset's; the settings match §6 | `github check` after step 2 of §5.9 |
| MP-00.3 | every CI job runs the gate runner; selections cover every check once | the `windows` job of the P00 PR; see §6.1 |
| MP-00.4 | the approval decision table against a fake GitHub | the P00 PR: red, then green after the label |
| MP-00.5 | fixtures in Rust and Python: missing tag, unknown id, tag that does not count | |
| MP-00.6 | tables of good and bad descriptions, titles and commits | |
| MP-00.7 | a fixture project per failing step; the not-needed rule by changed path | |
| MP-00.8 | recorded GitHub answers, one per state | the watch on the P00 PR |
| MP-00.9 | a temporary repository per rule of §5.4, and `git check-ignore` on `data/` | |

The workflow tests are written new, a few hundred lines: triggers, jobs and commands, runners,
timeouts, permissions, pinned actions, no expressions in `run:`, and saving caches only on `main`.

### 6.1 No local Windows run for P00

Jann accepted on 23 Dec 2026 that P00 is built on a Mac. For P00 only, the `windows` job of
`platforms` on the build PR stands in for the local Windows run that G4 and `docs/gate.md` §7 ask
for, and it must be green before P00 is claimed done. It runs `clippy`, `test` (which includes the
tests of every check) and `python`. The other checks do not run against this repo on Windows until
someone runs the full gate there; the build PR says so.

## 7. Interfaces for other phases

- **A new check** is one module, one `Check` variant (the compiler then names every place that must
  decide about it) and one row in `docs/gate.md` §1.
- **P01** adds its crate under `crates/`, and `results-check` as the check `results`.
- **Every phase** uses `cargo xtask gate`, `ac-trace --phase PNN`, `pr-watch <n>`; Python phases add
  dependencies to the root `pyproject.toml` with `uv add`.
- **Markers** for tests that CI cannot run: `#[ignore = "needs <what>"]` and
  `@pytest.mark.needs("<what>")`.

**Contracts:** none used, none changed.

**Changes to `docs/gate.md`**, made in the build PR, which waits for Jann anyway: a row for `tools`;
what `lints` also covers (config files, `src/` only, allowed `cfg` names); the not-needed rules of
§5.6; `PENDING` and `CLOSED` in the PR watch; the removal of `approved` when protected content changes;
`PGH004` in the ruff list.

## 8. Risks

| Risk | Handling |
|---|---|
| **A PR that changes only Rust does not run pytest** (MP-00.7). From P05 on, a change to the Rust side of the bridge could break Python and show only after the merge, on `main` | Follows the AC, so P00 builds it so. P05's spec must settle it: Rust-side tests of the bridge, or Jann widens the AC |
| `ruff_python_parser` is version 0.0.x and may change with any release | Exact pin; used only in `python_source` |
| P00 is built on a Mac, so a fault that only a full local gate on Windows shows is found later | Accepted by Jann, §6.1 |
| A trimmed test hides a lost rule | The copy is its own commit before the trim, so the diff shows each deletion |
| Later fixes in the editor do not arrive by themselves | The editor commit is recorded here and in the xtask README |

PyO3 0.30.1 compiles under `unsafe_code = "forbid"` with a class and a module (probed), so G5 does
not stand in the way of P05.

## 9. Review Focus

The inputs most likely to break this phase:

- `python` on a `phase/` branch without Python changes; with only `uv.lock` changed; with a Python
  file deleted or renamed; with only `reference/**/*.py` changed.
- A tag in a string, a tag separated from its test by a blank line, a tag above a decorator, tags on
  methods, a file that does not parse, CRLF line ends, a BOM.
- `noqa` in a string; several codes; a reason that is only spaces; aliased pytest imports; a
  module-level `pytestmark` list.
- `data/` missing; files in subfolders; names with spaces, `|` or non-ASCII letters; upper-case
  hashes; Windows separators in the table.
- `approval` on the first PR, whose base has no gate; a push after the approval; two labels changed
  at once.
- The Windows xtask binary locked by a running `pr-watch`.
- PR titles, branch names and file names that contain workflow commands (`::error`).

## 10. Left to the plan

The order of tasks, the split of the workflow tests into files, and which of the editor's
integration tests are kept as they are.
