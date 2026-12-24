# P00 Foundation and gate — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** a repo skeleton every later phase can start in, with the gate of `docs/gate.md` running
locally and in CI.

**Architecture:** the xtask of theos-editor (`857780e`) is copied, then cut and renamed. A check
stays a pure core (inputs in, `Verdict` out) behind one runner; CI jobs run `cargo xtask gate --only
…`. New are the checks `python` and `data-licences`, the shared Python reader `python_source`, the
workflows and their tests.

**Tech Stack:** Rust 1.99.1 (edition 2024), cargo-nextest 0.9.150, cargo-deny 0.20.2, uv 0.13.17,
ruff 0.17.8, pytest 9.2.0, Python 3.14, `ruff_python_parser` `=0.0.25`, GitHub Actions.

**Spec:** `docs/specs/phases/P00-foundation-and-gate.md` (called "the spec" below).

**Files and areas touched:** root configuration files, `.cargo/`, `.config/`, `.github/`, `crates/`,
`gate/`, `xtask/`, `tests/`, `docs/gate.md`, `docs/status.md`, this plan.

**The editor** is `~/Projects/theos-editor`. Read it, copy from it with `cp`; never write to it and
never run git or cargo in it. theos-loom (`~/Projects/theos/theos-loom`) likewise.

## Global Constraints

Copied verbatim from the umbrella, §2 and P00.

- **G1** Physics: `rapier3d` pinned with `=0.36.1`. Fixed step of 1/60 s. Impulse joints and 8
  solver iterations unless a phase spec, approved by Jann, records a measured reason for another
  choice in a decision.
- **G2** Training happens only inside Rapier. No other simulator is in the training or evaluation
  path.
- **G3** Determinism: the same build, seed, settings and inputs give the same episode, bit for bit,
  on the same machine. Every run records its Rapier version, physics settings, seed and git commit.
- **G4** Platforms: Windows 11 x64 first (Jann's training machine), macOS on Apple silicon second,
  Linux x64 for CI. Every PR runs on Linux; Windows and macOS run on every PR that touches code (not
  required). Before a phase is claimed done, `cargo xtask gate` and the phase's result commands run
  on Windows.
- **G5** Rust: stable toolchain pinned in `rust-toolchain.toml`, edition 2024, `unsafe_code`
  forbidden, `Cargo.lock` committed, all builds `--locked`.
- **G6** Python, where a phase uses it: one project managed by `uv` with a committed `uv.lock`;
  `ruff` for format and lint; `pytest` for tests.
- **G7** Errors in library crates are typed (`thiserror`); `anyhow` only in binaries. Logging with
  `tracing` in Rust and `logging` in Python.
- **G8** Motion data is never committed. A script fetches or converts it into `data/`, which git
  ignores. Every clip used for training allows commercial use and machine-learning training, and
  `data/LICENSES.md` (committed) records its source, URL, licence, date and SHA-256. Never used:
  AMASS, LAFAN1, the Bandai Namco sets, Mixamo, ActorCore, HiPHI, and anything marked
  non-commercial or forbidding ML. CMU only after Jann confirms its terms.
- **G9** Shared formats are contracts in `docs/contracts/` (P01). A phase uses a contract as
  written; changing one follows `CLAUDE.md`, "Parallel sessions".
- **G10** Every AC below has at least one test tagged with its id (`docs/gate.md` §4). Python tests
  use the same tag as a comment.
- **G11** Branches, commits and PR titles follow `CONTRIBUTING.md`.
- **G12** Every number a result question depends on is computed by a committed command and written
  to `docs/results/` with the command, commit and machine. No number is typed by hand.
- **G13** Architecture is decided per phase, in its brainstorming, with Jann. The phase spec names
  the approaches considered and why one was chosen; a choice that binds later phases becomes a
  decision in `docs/decisions/`.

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

**Also binding for every task**

- `CLAUDE.md`: engineering directives and code conventions. No `#[allow]`, no `unwrap`/`expect`
  outside tests, no reasonless `#[expect]`/`#[ignore]`, no `noqa`. Files small, one job each.
- Commits: Conventional Commits, scope from `CONTRIBUTING.md` §2, body lines at most 100 columns,
  footers `Refs: MP-00.N[, …]`, `Phase: P00`, then
  `Co-Authored-By: Claude Code <noreply@anthropic.com>`. Never push. Never `--no-verify`.
- What a check prints is read by the CI runner, so findings and errors never quote text of the
  repository or the pull request (the existing modules show the pattern).
- Paths work on Windows: `std::path`, `/` in repo-relative paths, CRLF tolerated when reading.
- Comments and docs describe this repo: no references to editor specs (`P50`, `P55`, `CE-…`,
  "Ruling 11"), crates or features that do not exist here.
- Tests need no network, no uv and no Python (the `test` job has none).

## Review Focus

1. A pull request adds only `ruff.toml` (no Python change): `python` must run and report it, not say
   "not needed" (Task 6).
2. A data file's name has a space, `|`, `_` or a non-ASCII letter: its entry matches (Task 7).
3. A Python file has a BOM, CRLF line ends or a syntax error: tags and reasons are still read, or
   one finding names the file and line; never a crash (Task 5).
4. `cargo xtask gate --only python` on a machine without uv: a `tools` finding that says how to
   install uv, not an I/O error (Task 3).
5. The pull request that adds the gate itself: `approval` runs the head's gate because the base has
   none (Task 10).

---

### Task 1: Workspace skeleton and the trimmed copy

**ACs:** MP-00.1, MP-00.3

**Files:**
- Create: `xtask/` (copy), `gate/{lints,cfg-names,clippy,nextest,code-paths,protected-paths,tools,repo-settings}.toml`,
  `gate/ruleset-main.json`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `deny.toml`,
  `clippy.toml`, `.gitattributes`, `.cargo/config.toml`, `.config/nextest.toml`, `crates/.gitkeep`
- Modify: `.gitignore`

**Interfaces — produces:**
- `Check` without `SlowTests`, `EngineFree`, `Coverage`, `Ui`. `GATE_ORDER`: `Tools, Fmt, Lints,
  CommitMsg, Clippy, Docs, Deny, Test, AcTrace`.
- `gate::Selection { only, skip }` (no `every`), `scope::for_run(root, ci) -> Scope`.
- `ac_trace::check(umbrella, phase, tags, out)` (no `junit`).

- [ ] **Step 1: the verbatim copy, its own commit.** Copy the editor's `xtask/` (without `.DS_Store`
  files and any `target/`) and nothing else. Commit `chore(xtask): copy the gate of theos-editor`
  with a body that names the commit `857780e` and says the copy does not build until the next commit.
  There is no workspace yet, so nothing builds or breaks.
- [ ] **Step 2: the skeleton** (spec §5.1).
  - `Cargo.toml`: `members = ["crates/*", "xtask"]`, `exclude = ["reference"]`, resolver 3,
    `[workspace.package]` version `0.1.0`, edition `2024`, rust-version `1.99.1`, `publish = false`,
    repository `https://github.com/FPGSchiba/theos-motion-poc`, the licence of `LICENSE`;
    `[workspace.lints]` equal to `gate/lints.toml` (copied unchanged); `[workspace.dependencies]`
    only what xtask uses, at the editor's versions; `[profile.dev.package."*"] opt-level = 1`.
  - `rust-toolchain.toml`: `1.99.1`, components `rustfmt`, `clippy`, profile `minimal`.
  - `clippy.toml` = `gate/clippy.toml`: the five `allow-*-in-tests` settings, no
    `disallowed-methods`.
  - `deny.toml`: the editor's without the engine source, the `bans.deny` list and the advisory
    ignores; plus `Unicode-DFS-2016` in the licence list.
  - `gate/nextest.toml` = `.config/nextest.toml`: profiles `default` and `ci` only, no filters.
  - `.gitattributes`: `* text=auto eol=lf`. `.gitignore`: add `.idea/`, `.superpowers/`.
  - `gate/tools.toml`: `cargo-nextest = "0.9.150"`, `cargo-deny = "0.20.2"` (Task 3 adds uv).
  - `gate/protected-paths.toml`: exactly `docs/gate.md` §5: paths `CLAUDE.md`, `.claude/**`,
    `CONTRIBUTING.md`, `docs/**`, `.github/**`, `gate/**`, `xtask/**`, `deny.toml`,
    `rust-toolchain.toml`, `.cargo/**`; except `docs/plans/**`, `docs/status.md`,
    `docs/results/**`; tables `Cargo.toml` `workspace.lints` and `pyproject.toml` `tool.ruff`.
  - `gate/code-paths.toml`: `non_code` = `docs/**`, `reference/**`, `README.md`, `CLAUDE.md`,
    `.claude/**`. `gate_docs` = `docs/specs/00-umbrella.md`, `docs/gate.md`. `always_code` = the two
    gate documents and the editor's `**/…` config globs (`Cargo.toml`, `Cargo.lock`,
    `rust-toolchain`, `rust-toolchain.toml`, `clippy.toml`, `.clippy.toml`, `rustfmt.toml`,
    `.rustfmt.toml`, `.cargo/**`, `.gitignore`, `.gitattributes`), plus `**/*.py`, `**/*.pyi`,
    `**/pyproject.toml`.
  - `reference/**` holds old probes outside every check: add `files::is_outside(path: &str) -> bool`
    (true under `reference/`). `CodePaths::is_non_code` is true for such a path before it looks at
    `always_code`; `lints` (`config_files`) and every other repo-wide scan skip it.
- [ ] **Step 3: cut.** Delete the modules and checks the spec's §4.1 lists under "Not copied", with
  their tests, fixtures and subcommands (`xtask/tests/{coverage,slow,ui,engine_free,os_checks,
  input_hash,generator_check,workflows,gate_doc}.rs` go; Tasks 10 and 11 write new workflow and
  document tests), the `theos-gen-protocol` and `quick-xml` dependencies, `gate --every` and the
  labelled-run rule of `scope`, `needs --requires-package`, `tools --table`, the second clippy and
  nextest run with `theos-editor/engine`, `worktree`, `github/gh_cache.rs` when only `caches` used it,
  and `ac_trace`'s report reading. A push, a manual and a scheduled run still run every check.
  Keep `CE-…` names for now; Task 2 renames.
- [ ] **Step 4: adapt what remains** so that tests describing the editor's files describe this
  repo's (`tests/workspace.rs`: members are `xtask` only today; every member inherits the workspace
  version, edition, `publish = false` and lints). A test whose subject exists here is adapted, never
  deleted or weakened. `github::settings` reads only `ruleset-main.json`; the label set and required
  checks are Task 9, so here only make it build and pass with `gate/repo-settings.toml` holding the
  labels `needs-jann` and `approved`, and `ruleset-main.json` the checks `gate`, `test`, `python`,
  `pr`, `approval`.
- [ ] **Step 5: test.** Install the pinned tools with `cargo xtask tools --install`. Then
  `cargo xtask gate --only fmt,clippy,docs,deny,test` passes; add tests:
  `scope`: `reference/x/Cargo.toml` alone → `DocsOnly`; `docs/x.py` → `Every`;
  `docs/gate.md` + `README.md` → `GateDocs`; a push → `Every` with a note.
- [ ] **Step 6: commit** `feat(xtask): trim the gate to this repo`. The body lists every module that
  was dropped.

### Task 2: Names of this repo

**ACs:** MP-00.5, MP-00.6

**Files:** Modify `xtask/src/{umbrella,branch,conventional}.rs`,
`xtask/src/checks/{pr_title,pr_body,commit_msg}.rs`, `xtask/src/checks/ac_trace/**`, every test and
fixture with a `CE-` id, `xtask/README.md`.

**Interfaces — produces:** `PhaseInfo { id, name, acs }` (no `repo`); ids match `MP-NN.N+` exactly
(two digits, dot, number; no letter); `BranchKind` without `Release`.

- [ ] **Step 1: failing tests.**
  - `umbrella`: `load` on this repo's umbrella gives 13 phases, P00 with exactly `MP-00.1` …
    `MP-00.9`; a table with only `Phase` and `Name` parses; `- MP-0.1`, `- MP-00R.1` and `- MP-00.`
    in a phase section are errors that name the line.
  - `conventional`: `SCOPES` equals the list of `CONTRIBUTING.md` §2, read from that file with
    `markdown::code_spans` (the paragraph starting `**Scopes:**`); same for `TYPES`.
  - `pr_title`: accepted: `feat(sim): doll and world (P02)` on `phase/P02-doll`,
    `docs(spec): doll and world (P02)` on `spec/P02-doll`, `ci: pin actions (gate)` on `gate/pin`,
    `docs: results of R1 (docs)` on `docs/r1`; rejected: no ending, `(P03)` on a P02 branch,
    `Feat: x (gate)`, `feat(editor): x (gate)`, a title of only `(P02)`.
  - `pr_body`: the real `.github/pull_request_template.md` unfilled fails and names each section;
    filled passes; each section removed in turn fails naming it.
  - `commit_msg`: on `phase/P00-x` a commit without `Phase: P00` fails; `Refs: MP-00.99` fails.
- [ ] **Step 2: implement.** Remove release titles and branches. Rename ids in fixtures `CE-90.x` →
  `MP-90.x`, `CE-99.9` → `MP-99.9`; delete the fixture `other-repo-phase` and the `Repo` columns.
- [ ] **Step 3: retag every copied test** by what it proves; remove the tag where nothing fits.

  | Editor tag | New tag |
  |---|---|
  | CE-08.3, CE-08S.6 | MP-00.2 |
  | CE-08.4, CE-08C.2 (scope and needs) | MP-00.3 |
  | CE-08.5 | MP-00.4 |
  | CE-08.6 | MP-00.5 |
  | CE-08.7, CE-08.9, CE-08.10 | MP-00.6 |
  | CE-08W.* | MP-00.8 |
  | CE-08.1, CE-08.11 (workspace) | MP-00.1 |
  | any other | no tag |

- [ ] **Step 4: verify.** `grep -rnE 'CE-[0-9]|theos-editor|Tauri|editor-ui|release-plz|theos-phase' xtask gate`
  finds only the origin note in `xtask/README.md` (which names the editor commit `857780e` and says
  fixes are carried over by hand). `cargo xtask gate --only fmt,clippy,lints,docs,test` passes.
- [ ] **Step 5: commit** `refactor(xtask): use the names of this repo`.

### Task 3: Tools per check

**ACs:** MP-00.3

**Files:** Modify `xtask/src/tools.rs`, `xtask/src/gate.rs`, `xtask/src/main.rs`, `gate/tools.toml`.
Model: `~/Projects/theos/theos-loom/xtask/src/tools.rs`.

**Interfaces — produces:**
- `enum Tool { CargoNextest, CargoDeny, Uv }`, `Tool::ALL`, `Tool::name()`, `Tool::from_name()`.
- `fn needed_by(check: Check) -> &'static [Tool]`, no wildcard arm: `Test` → nextest, `Deny` →
  cargo-deny, all others none (Task 6 adds `Python` → uv).
- `fn needed_by_all(checks: &[Check]) -> Vec<Tool>`;
  `fn check_installed(root: &Path, tools: &[Tool]) -> Result<Verdict>`.
- CLI: `tools [--install]`; `tools --print-install-spec [--for <checks>]` prints
  `name@version,…` of the **cargo** tools only (possibly an empty line); `tools --print-pin <tool>`
  prints one version.

- [ ] **Step 1: failing tests.** Pins: `uv = "0.13.17"` is required and parsed; a missing or unknown
  tool is a config error. `parse_version("uv", "uv 0.13.17 (Homebrew 2026-12-16 aarch64-apple-darwin)")`
  → `0.13.17`. `needed_by_all(&[Check::Fmt])` is empty; for `[Test, Deny]` it is nextest and deny.
  A gate run of only `fmt` passes its `tools` check when no tool is installed (inject the probe). A
  selected check that the scope does not need asks for no tool. A uv that is not on `PATH` is a
  finding naming `uv`, the pin and `https://docs.astral.sh/uv/` as where to get it.
- [ ] **Step 2: implement.** uv is probed as a program (`uv --version`), not through cargo; program
  not found means missing. `--install` installs the cargo tools and prints how to get uv.
  `cargo xtask tools` alone checks all of `Tool::ALL`.
- [ ] **Step 3: verify** `cargo xtask tools` passes here; full tests pass.
- [ ] **Step 4: commit** `feat(xtask): check only the tools of the selected checks`.

### Task 4: The Python project

**ACs:** none (its use is MP-00.7)

**Files:** Create `pyproject.toml`, `uv.lock`, `.python-version` (`3.14`), `tests/conftest.py`,
`tests/test_needs_marker.py`.

**Interfaces — produces:** the marker `needs("<what>")` and the option `--needs <what>` (repeatable).

- [ ] **Step 1: `pyproject.toml`** (spec §5.2): name `theos-motion-poc`, version `0.1.0`,
  `requires-python = ">=3.14,<3.15"`, `[tool.uv] package = false`, dev group `ruff==0.17.8`,
  `pytest==9.2.0`; `[tool.ruff] line-length = 100`, `extend-exclude = ["reference"]`,
  `[tool.ruff.lint] select = ["E", "F", "W", "I", "B", "UP", "SIM", "RUF", "PGH004"]`;
  `[tool.pytest.ini_options] testpaths = ["tests"]`, `norecursedirs` with `fixtures`. Fixtures of
  xtask (`xtask/tests/fixtures`) are excluded from ruff too: they hold deliberate violations.
- [ ] **Step 2: failing tests** with pytest's own `pytester` plugin: a test marked
  `@pytest.mark.needs("gpu")` is skipped with the reason `needs gpu`; runs with `--needs gpu`; is
  still skipped with `--needs clip`; two markers need both options; an unmarked test runs; a marker
  without exactly one non-empty string argument is a usage error that names the test.
- [ ] **Step 3: implement** in `conftest.py` with `pytest_addoption`, `pytest_configure` (registers
  the marker) and `pytest_collection_modifyitems`. Typed.
- [ ] **Step 4: verify** `uv run --locked ruff format --check`, `uv run --locked ruff check`,
  `uv run --locked pytest -o addopts= --strict-markers --strict-config` all pass.
- [ ] **Step 5: commit** `feat: add the python project with ruff and pytest`.

### Task 5: Reading Python files

**ACs:** none by itself (MP-00.5 and MP-00.7 use it)

**Files:** Create `xtask/src/python_source.rs` (split into a folder if it passes 400 lines). Modify
`Cargo.toml`, `xtask/Cargo.toml` (`ruff_python_parser`, `ruff_python_ast`, `ruff_text_size` and what
else is needed of that family, all `=0.0.25`), `xtask/src/lib.rs`.

**Interfaces — produces** (no `ruff_*` type but the AST leaves this module):

```rust
pub struct PythonSource { /* path, text, module, comments, names */ }
pub struct Comment { pub line: u32, pub text: String, pub own_line: bool } // text starts with `#`
/// The Python files the gate reads: `.py` and `.pyi`, not outside, not fixtures.
pub fn python_files(root: &Path) -> Result<Vec<String>>;
/// A file that is not UTF-8 or does not parse is a finding with its line, without its text.
pub fn parse(path: &str, bytes: &[u8]) -> std::result::Result<PythonSource, Finding>;
impl PythonSource {
    pub fn comments(&self) -> &[Comment];
    pub fn body(&self) -> &[Stmt];
    pub fn line_of(&self, node: impl Ranged) -> u32;       // from 1, of its first character
    /// `pytest.mark.skip` for an expression that means it through the file's imports, else None.
    pub fn pytest_name(&self, expr: &Expr) -> Option<String>;
}
```

- [ ] **Step 1: failing tests.** Comments: `x = "# noqa"` has none; a trailing comment has
  `own_line == false`; a comment in a triple-quoted string is none. Lines are right with CRLF, with a
  BOM, and after a non-ASCII line. `def f(:` is one finding with file and line and without the
  source text; invalid UTF-8 likewise. `.pyi` parses. `pytest_name`: `import pytest`,
  `import pytest as pt`, `from pytest import mark`, `from pytest import mark as m`,
  `from pytest import skip`, imports inside functions; `other.mark.skip` is `None`; a call expression
  is not a name.
  `python_files` leaves out `reference/a.py` and `xtask/tests/fixtures/x/a.py`.
- [ ] **Step 2: implement; Step 3: verify** tests, clippy and `cargo deny --locked check` pass.
- [ ] **Step 4: commit** `feat(xtask): read python files with ruff's parser`.

### Task 6: The `python` check

**ACs:** MP-00.7, MP-00.3

**Files:** Create `xtask/src/checks/python/{mod,commands,reasons,config}.rs`. Modify `verdict.rs`,
`gate.rs`, `scope.rs`, `needs.rs`, `code_paths.rs`, `tools.rs`, `main.rs`, `gate/code-paths.toml`.

**Interfaces — consumes:** Task 5's `python_source`, `process::run_program_in`, Task 3's `Tool::Uv`.
**Produces:**
- `Check::Python` named `python`, last in `GATE_ORDER`; `needed_by(Python)` = uv; subcommand
  `python`.
- `gate/code-paths.toml` list `python` = `**/*.py`, `**/*.pyi`, `**/pyproject.toml`, `uv.lock`,
  `.python-version`, `**/ruff.toml`, `**/.ruff.toml`; `CodePaths::is_python(path) -> bool` (any
  case; false for `files::is_outside`).
- `scope::for_run(root, ci) -> RunScope`, with `RunScope { scope: Scope, python: PythonNeed }`,
  `RunScope::runs(check) -> bool` and `RunScope::not_needed_reason(check) -> &'static str`. `gate` and
  `needs` both ask these and nothing else.

- [ ] **Step 1: failing tests, not-needed rule** (spec §5.6; pure `decide` over changes): on
  `phase/P02-x` with only `a.rs` changed → `python` not needed, every other check runs; only
  `uv.lock` → needed; a deleted `.py` → needed; a renamed `a.py` → `a.txt` → needed; only
  `reference/x.py` → not needed; only `ruff.toml` → needed; unreadable changes, no changed paths, a
  push, a manual run, a detached `HEAD` → needed. `needs python` prints the same answer.
- [ ] **Step 2: failing tests, commands.** `commands()` is exactly the three `uv run --locked …`
  lines of spec §5.3. With an injected runner that fails one command at a time, the verdict has one
  finding naming that command and the other two and the reasons rule still ran.
- [ ] **Step 3: failing tests, reasons rule** (spec §5.3). Findings (file and line, no source text):
  `# noqa`, `# noqa: F401`, `# noqa: F401, E501`, `# noqa: F401 -`, `# noqa: F401 -   `,
  `# ruff: noqa`, `# ruff: noqa: F401`, `# ruff: ignore[F401]`, `# ruff: disable[F401]`,
  `# type: ignore`, `# type: ignore[attr-defined]`, `# NOQA:F401`; `@pytest.mark.skip`,
  `@pytest.mark.skip()`, `@pytest.mark.skip(reason="")`, `reason="  "`, `@pytest.mark.skipif(cond)`,
  `@pytest.mark.xfail`, `pytest.skip()`, `pytest.xfail("")`, the same through each alias of Task 5,
  and inside `pytestmark = [...]` and `pytest.param(..., marks=...)`.
  No findings: `# noqa: F401 - re-exported`, `# type: ignore[x] - stub is wrong`,
  `s = "# noqa"`, `@pytest.mark.skip("why")`, `skip(reason="why")`, `skipif(cond, reason="why")`,
  `xfail(reason="why")`, `pytest.skip("why")`, a reason that is a variable or f-string (not judged).
  For `skipif` and `xfail` marks a positional argument is a condition, not a reason.
- [ ] **Step 4: failing tests, config rule:** `ruff.toml`, `sub/.ruff.toml` and a `[tool.ruff]` in
  `sub/pyproject.toml` are findings; the root `pyproject.toml` and `reference/ruff.toml` are not.
- [ ] **Step 5: implement.** All steps run even after a failure. Also fixture projects under
  `xtask/tests/fixtures/python/{clean,bad-format,bad-lint,failing-test}/`, run by tests marked
  `#[ignore = "needs uv and network"]`, which check the real commands; run them once here with
  `cargo nextest run -p xtask --run-ignored only`.
- [ ] **Step 6: verify** `cargo xtask python` passes on the repo; all tests pass.
- [ ] **Step 7: commit** `feat(xtask): add the python check`.

### Task 7: The `data-licences` check

**ACs:** MP-00.9

**Files:** Create `xtask/src/checks/data_licences/{mod,table,files}.rs`,
`xtask/tests/data_licences.rs`. Modify `verdict.rs`, `gate.rs`, `git.rs` (`tracked_files()`: only
tracked, unlike `ls_files`), `tools.rs`, `main.rs`.

**Interfaces — produces:** `Check::DataLicences` named `data-licences`, after `CommitMsg` in
`GATE_ORDER`; `pub fn check(tracked: &[String], table: &str, files: &[DataFile]) -> Verdict` with
`DataFile { path: String /* relative to data/, `/` */, sha256: String }`.

- [ ] **Step 1: failing tests** in temporary git repositories, one per rule of spec §5.4:
  a tracked `data/walk.bvh`; a tracked `clips/a.FBX` (extension in any case), and none for
  `crates/a/tests/fixtures/a.bvh`; an untracked file without entry, also in `data/a/b/`; a changed
  byte; each malformed table (missing column, empty cell, `/abs`, `C:/x`, `..`, `a\b`, a path twice, 63
  hex digits). An upper-case hash matches. Names `a b.bvh`, `lauf_ü.bvh` and `a|b.bvh` (written
  `a\|b.bvh`) match, with and without backticks around the name. An entry without a file is a note
  and passes. An empty table with no files passes; a missing `data/LICENSES.md` is a finding, also
  when `data/` does not exist. `git check-ignore data/x.bvh` succeeds and `data/LICENSES.md` is not
  ignored, in this repo.
- [ ] **Step 2: implement.** Read the table with `markdown::tables`; columns are found by header
  name. Hash in chunks, not by reading a whole file. A link to a file counts as the file; a link to a
  folder is a finding (it is not followed). Ordering of findings is stable.
- [ ] **Step 3: verify** `cargo xtask data-licences` passes; exit code 1 on a repo with an unlisted
  file (integration test through the binary).
- [ ] **Step 4: commit** `feat(xtask): add the data-licences check`.

### Task 8: `ac-trace` reads Python

**ACs:** MP-00.5

**Files:** Create `xtask/src/checks/ac_trace/python_tags.rs`, fixtures under
`xtask/tests/fixtures/ac-trace/`. Modify `ac_trace/mod.rs`, `xtask/tests/ac_trace.rs`.

**Interfaces — consumes** `python_source::{python_files, parse, PythonSource}`; **produces**
`python_tags::scan(source: &PythonSource) -> (Vec<Tag>, Vec<Finding>)`; `classify` takes the comment
prefix (`//` or `#`).

- [ ] **Step 1: failing tests** (spec §5.5). Counts: a tag above `def test_x`, above its decorators,
  above `async def test_x`, above a method of `class TestX`; several ids; another comment line between
  tag and test (as in `rust_tags`); CRLF; BOM. Findings: a blank line between; a tag above a helper,
  a class, a nested function, a method of a class not named `Test*`; a tag in `helpers.py`;
  `#AC: MP-00.1`; an unknown id. In a string: nothing. Does not count: `skip`, `skipif`, `xfail` or
  `needs` on the test, its class or the module's `pytestmark` (single and list, aliased imports);
  `pytest.skip("why")` as a statement directly in the body; counts when it is inside an `if`.
  A file that does not parse is one finding. Fixture runs through the binary: a phase whose second
  AC is proven only in Python passes; without that tag it fails naming the AC and showing both tag
  forms.
- [ ] **Step 2: implement; Step 3: verify** tests pass and `cargo xtask ac-trace --phase P00` runs
  (it still reports the ACs whose tests come later).
- [ ] **Step 4: commit** `feat(xtask): trace acceptance criteria in python tests`.

### Task 9: GitHub settings, approval and the watch

**ACs:** MP-00.2, MP-00.4, MP-00.8

**Files:** Modify `gate/repo-settings.toml`, `gate/ruleset-main.json`,
`xtask/src/github/**`, `xtask/src/watch/**`, `xtask/src/checks/approval/**`,
`xtask/tests/{settings,approval}.rs`, `xtask/tests/fixtures/pr-watch/**`.

- [ ] **Step 1: settings tests.** The ruleset has `deletion`, `non_fast_forward`,
  `required_linear_history`, squash as the only merge method, strict status checks, no bypass actors,
  and exactly the contexts `gate`, `test`, `python`, `pr`, `approval`, equal to the Job column of
  `docs/gate.md` §1. The repo settings are squash only, auto-merge on, delete branch on merge.
  Labels are exactly `needs-jann` and `approved`.
- [ ] **Step 2: approval tests.** The decision table against the fake GitHub covers: unprotected;
  protected without `approved` (fails, adds `needs-jann`); `approved` added (passes); protected
  content changed after the approval (removes `approved`, fails); a push that changes only
  unprotected content after the approval (still passes); two labels changed at once. The path rules
  test every line of `docs/gate.md` §5 against `gate/protected-paths.toml`, `[tool.ruff]` included.
- [ ] **Step 3: watch tests.** One recorded or built answer per state: `GREEN`, `FAIL`, `BEHIND`,
  `CONFLICT`, `WAITING FOR JANN`, `MERGED`, `PENDING`, `CLOSED`. Checks are named
  `<workflow> / <job>`, so the OS checks read `platforms / windows` and `platforms / macos`. Remove
  what only the editor's shards, commit statuses or coverage needed. The digest of a failed `python`
  job shows a pytest and a ruff failure usefully (add a small synthetic log fixture that says so).
- [ ] **Step 4: implement, verify** all tests; `cargo xtask github check` runs against the live
  repository and reports differences (expected now; do **not** run `github apply`).
- [ ] **Step 5: commit** `feat(gate): keep the github settings of this repo as files`.

### Task 10: Workflows and their tests

**ACs:** MP-00.1, MP-00.2, MP-00.3, MP-00.4

**Files:** Create `.github/workflows/{ci,pr,approval,platforms,settings}.yml`,
`.github/actions/{setup,xtask}/action.yml`,
`xtask/tests/workflows/{main,support,ci,platforms,security,caches}.rs`.

**Interfaces — consumes** `tools --print-install-spec --for`, `tools --print-pin uv`,
`needs <checks>`, `gate --only/--skip`, `pr`, `approval`, `github check`.

- [ ] **Step 1: failing tests**, written new, a few hundred lines in all, over the parsed YAML:
  - `ci` runs on `pull_request`, push to `main` and `workflow_dispatch`; jobs exactly `gate`
    (`cargo xtask gate --skip test,python`), `test` (`--only test`), `python` (`--only python`), on
    `ubuntu-latest`; together their selections cover `GATE_ORDER` without `tools` once each.
  - Every row of `docs/gate.md` §1 except `results` is run by the job it names, and those jobs are
    the ruleset's contexts. No row is missing for a check of the gate.
  - `platforms`: `pull_request`, weekly `schedule`, `workflow_dispatch`; `select` runs
    `needs clippy,test,python`; the jobs `windows` (`windows-latest`) and `macos` (`macos-latest`)
    depend on it, start only when it says `true`, and run `gate --only clippy,test,python`.
  - `pr`: types `opened, edited, synchronize, reopened`. `approval`: those and `labeled`,
    `unlabeled`; checks out the base commit, and the head only when the base has no
    `xtask/Cargo.toml`.
  - Every job has a timeout; `permissions` are `contents: read` except `approval`
    (`pull-requests: write`, `issues: write`) and `settings` (`issues: read`); no
    `pull_request_target`; every action from outside is pinned by a 40-digit commit with a version
    comment; no `${{ }}` in any `run:`; no `continue-on-error`; required jobs have no `if`; only
    `approval` keeps the git credentials; the token reaches only the steps that call GitHub; a job
    whose checks read history fetches it (`fetch-depth: 0`); caches are saved only on `main`.
- [ ] **Step 2: write the workflows** from the editor's, with these pins:
  `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1`,
  `actions/cache/{restore,save}@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0`,
  `Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3`,
  `taiki-e/install-action@68a389c788b2cd04016ce8c80ee23b80d2ab3d68 # v2.88.1`,
  `astral-sh/setup-uv@1db35dd8eee11c5894872e0b383ae6c406cf738d # v10.4.0`.
  The setup action takes `cache-key`, `save-cache`, `save-xtask` and `checks` (whose tools it
  installs; uv through setup-uv at the pin, with its own cache off). `python` uses the cached xtask,
  asks `needs python`, installs uv only when needed, and always runs the check. The xtask binary has
  the suffix `.exe` on Windows, so OS jobs call `cargo xtask`. No job prunes caches. A run of a pull
  request cancels its older run, except `approval`.
- [ ] **Step 3: lint by hand** (spec §3): `actionlint` clean; `uvx zizmor@1.33.1 .github` without a
  high finding; put both outputs in the report.
- [ ] **Step 4: verify** tests pass. **Step 5: commit** `ci: run the gate on pull requests`.

### Task 11: The gate's documents

**ACs:** MP-00.2, MP-00.8

**Files:** Modify `docs/gate.md`, `README.md` (commands, if it names none), `xtask/README.md`,
`docs/status.md`. Create `xtask/tests/gate_doc.rs`; adapt `xtask/tests/working_rules.rs`.

- [ ] **Step 1: failing tests** through `xtask::markdown`: the table of §1 lists every check of
  `GATE_ORDER` and `PR_ONLY`, and besides them only `results`; the not-needed section lists the same
  globs as `gate/code-paths.toml` (`non_code`, `gate_docs`, `python`); the PR-watch paragraph names
  all of `STATE_WORDS`; §2 names the ruff rule sets of `pyproject.toml`; `CLAUDE.md`'s command table
  names every state a session acts on; `gate/code-paths.toml` and the scope table agree.
- [ ] **Step 2: change `docs/gate.md`** exactly as spec §7 lists: a row `tools` (job `gate`; it opens
  every gate run and checks the tools of the selected checks); what `lints` also covers (config
  files, `src/` only, allowed `cfg` names); the not-needed rules of spec §5.6 with the `python` list;
  `PENDING` and `CLOSED` (and `GITHUB ERROR` if the watch prints it); the removal of `approved` when
  protected content changes; `PGH004` in §2. No other rule changes, no threshold, no check weakened.
- [ ] **Step 3: verify** `cargo xtask gate` in full, and `cargo xtask ac-trace --phase P00` shows a
  counting test for MP-00.1 … MP-00.9. **Step 4: commit** `docs(gate): describe the gate as built`.

---

After Task 11 the controller runs the final review loop (`CLAUDE.md`), the full gate, opens the pull
request and watches it. `cargo xtask github apply` waits for Jann (spec §5.9).
