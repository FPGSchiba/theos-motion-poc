# The gate

Status: accepted with the umbrella spec; built in phase P00. Binding. Changing this file needs Jann's
approval.

The gate decides what may reach `main`. It is a trimmed port of theos-editor's gate: the same rules,
without coverage, releases, slow-test sharding and the UI checks. Code PRs merge on their own when
every check is green. PRs that touch protected paths wait for Jann. Claude works under Jann's GitHub
account, so GitHub cannot tell the two apart: the rules in `CLAUDE.md` that Claude never approves,
never weakens the gate and never merges a waiting PR are part of the gate.

## 1. Required checks

Each check runs through `cargo xtask`; `cargo xtask gate` runs them all locally with the same
verdicts as CI. A check that is not needed by a pull request (it changes no code the check reads)
reports "not needed" with the reason and counts as passed, so a required check is never missing.

| Check | Job | What it runs |
|---|---|---|
| `tools` | `gate` | the tools of the checks that run have the versions of `gate/tools.toml`; runs first, also in the jobs `test` and `python`, unless the change does not need it (below); when it fails, no other check runs |
| `fmt` | `gate` | `cargo fmt --all --check` |
| `clippy` | `gate` | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| `docs` | `gate` | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` |
| `deny` | `gate` | `cargo deny --locked check` (licences, advisories, bans, sources) |
| `lints` | `gate` | `[workspace.lints]` equals `gate/lints.toml` and every crate inherits it; `clippy.toml` and `.config/nextest.toml` equal their copies in `gate/`, and there is no rustfmt configuration, no second clippy or cargo configuration and no file `rust-toolchain`; library and binary code comes only from the `src/` of its crate; no `allow` or `warn` attribute; a reason on every `#[expect]` and `#[ignore]`; no unknown `cfg`, and only the names of `gate/cfg-names.toml` |
| `ac-trace` | `gate` | every AC of the PR's phase has at least one test tagged `AC: <id>`, Rust or Python; no tag names an unknown AC |
| `commit-msg` | `gate` | every commit of the PR is a Conventional Commit (`CONTRIBUTING.md` §2); the PR title has a `!` exactly when a commit has a `BREAKING CHANGE:` footer |
| `data-licences` | `gate` | no motion data is tracked by git; every file in `data/` has a matching entry in `data/LICENSES.md` |
| `results` | `gate` | every `*.json` in `docs/results/` validates against the results contract (`docs/contracts/results.md`), and nothing else is there but `.gitkeep` and the generated `answer.md` |
| `test` | `test` | `cargo nextest run --workspace --locked`, then `cargo test --doc --workspace --locked` |
| `python` | `python` | through `uv`: `ruff format --check`, `ruff check`, `pytest`; no `noqa`, `skip` or `xfail` without a reason |
| `pr-body` | `pr` | the PR description has every section of the template, filled |
| `pr-title` | `pr` | the title is a Conventional Commit ending with `(PNN)`, `(gate)` or `(docs)` |
| `approval` | `approval` | fails while the PR touches a protected path and lacks the label `approved` |

The required status checks on `main` are the jobs `gate`, `test`, `python`, `pr` and `approval`.

**When a check is not needed.** `gate/code-paths.toml` decides, and every uncertain case runs more,
not less. The table covers the checks of the jobs `gate`, `test` and `python`; `pr` and `approval`
always run.

| Change | Runs |
|---|---|
| Only non-code paths, without the gate documents of the next row: `docs/**`, `reference/**`, `README.md`, `.claude/**` | `commit-msg`, `data-licences`, `results` |
| Those and gate documents: `docs/specs/00-umbrella.md`, `docs/gate.md`, `CLAUDE.md`, `.claude/skills/motion-phase/SKILL.md` | `tools`, `commit-msg`, `data-licences`, `results`, `lints`, `ac-trace`, and `test` for xtask only |
| Anything else; any `phase/` branch; a push to `main`; a manual or weekly run | every check |
| No Python path: `**/*.py`, `**/*.pyi`, `**/pyproject.toml`, `uv.lock`, `.python-version`, `**/ruff.toml`, `**/.ruff.toml` | what the rows above say, without `python`, on a `phase/` branch too, but not on a push, a manual or a weekly run |

Python files and the configuration files of the tools count as code in every folder but
`reference/`, where nothing is checked except that it holds no motion data. `docs/contracts/**`
counts as code too: tests read the pages and the examples.

**Platforms.** The workflow `platforms` runs `clippy`, `test` and `python` on Windows and on macOS
(Apple silicon) for every pull request that touches code, and weekly. It is not required, because a
runner may queue; a red OS check that the change caused is fixed like any failure.

**Caching.** Build caches are restored by every run and saved only by pushes to `main` and the
schedule, as in theos-editor. Every check of a pull request that touches code should finish within
15 minutes with the caches of `main` restored; this is an aim, not a check.

**PR watch.** `cargo xtask pr-watch <n>` follows a pull request's checks and mergeability and prints
one of `GREEN`, `FAIL`, `BEHIND`, `CONFLICT`, `WAITING FOR JANN`, `MERGED`, `PENDING` (not
finished) and `CLOSED` (closed without a merge), and `GITHUB ERROR` while GitHub does not answer.
`GREEN` and `WAITING FOR JANN` need every required check to have appeared.

## 2. Lints (`gate/lints.toml`, mirrored into `Cargo.toml`)

As in theos-editor: `unsafe_code = "forbid"`, `missing_docs = "deny"`, `unexpected_cfgs = "forbid"`,
`clippy::all` and `clippy::pedantic` as warnings (errors under `-D warnings`), and denied
`clippy::unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`, `print_stdout`,
`print_stderr`, `allow_attributes`, `allow_attributes_without_reason`, `ignore_without_reason`,
`exit`, `mem_forget` (use `#[expect(…, reason = "…")]` where one is justified; binaries' `main` may
print). Python: `ruff` with the rule sets `E`, `F`, `W`, `I`, `B`, `UP`, `SIM`, `RUF`, the rule
`PGH004` and `pyproject.toml` as the only place for its settings. P00 writes the final lists; later
changes need approval.

## 3. Thresholds

None. The PoC measures no coverage.

## 4. Acceptance-criterion tags

A test proves a criterion by a comment directly above it:

```rust
// AC: MP-02.4
#[test]
fn same_seed_gives_identical_states() { … }
```

```python
# AC: MP-06.3
def test_onnx_export_matches_torch() -> None: ...
```

Several: `// AC: MP-02.1, MP-02.3`. Criteria are defined only in `docs/specs/00-umbrella.md`.

A Python test proves a criterion only in a file `test_*.py` or `*_test.py` under `tests/`, the
folder pytest runs, and not in a folder `fixtures`, which pytest skips. It does not count while it,
its class or its file carries the mark `skip`, `skipif`, `xfail` or `needs`, or calls
`pytest.skip()`, `pytest.xfail()` or `pytest.importorskip()` directly in its body.

## 5. Protected paths — Jann approves

- `CLAUDE.md`, `.claude/**`, `CONTRIBUTING.md`
- `docs/**`, except `docs/plans/**`, `docs/status.md` and `docs/results/**`
- `.github/**`, `gate/**`, `xtask/**`, `deny.toml`, `rust-toolchain.toml`, `.cargo/**`
- `crates/motion-formats/**`: the code of the contracts, which also judges the results files
- the `[workspace.lints]` table of the root `Cargo.toml`, and the `[tool.ruff]` table of
  `pyproject.toml`

Flow: CI adds the label `needs-jann` to such a PR and `approval` fails. Jann reviews and adds the
label `approved`; the check re-runs and auto-merge completes. Only Jann adds `approved`.

An approval belongs to the content Jann saw. After any push that changes the pull request's own
diff, in a protected path or not, CI removes `approved`, and Jann adds it again after review. A
merge of `main` keeps it, unless `main` changed a file that the pull request changes too.

## 6. Merging

- Squash merge only, linear history, branch deleted after merge.
- Branches must be up to date with `main` before merging.
- No direct pushes, force pushes or deletions on `main`, for administrators too.
- Claude enables auto-merge on its PRs that do not touch protected paths.

## 7. Process requirements outside CI

- Every phase follows `.claude/skills/motion-phase/SKILL.md`, the state-of-the-art check included.
- The final whole-branch review loops until a fresh reviewer reports nothing worth fixing; every
  finding is fixed or ruled, and after 5 rounds a last fix wave and a targeted review end it as best
  effort (`CLAUDE.md`).
- The PR description carries the final review summary, every ruling, every agreement with another
  session, and the open findings of a loop that hit its cap.
- A PR that touches protected paths lists every protected path it changes.
- Before a phase is claimed done, `cargo xtask gate` has run on Windows.
