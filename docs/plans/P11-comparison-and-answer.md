# P11 Comparison and Answer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `motion compare` turns the result files of R1 to R3 and the recordings of the ten fixed scenes
into `comparison.json`, ten `.rrd` files and the generated `answer.md`; `motion compare look` asks Jann
which doll walks better and writes `look.json`.

**Architecture:** a library `motion-compare` holds every rule: one table of measures, the checks of inputs
and recordings, the values of both files and the text of the answer. It touches no file. Thin commands in
`motion-cli` read, hash, write and ask; `motion-viewer` writes the pairs, with a name for each view.

**Tech Stack:** Rust 1.99.1, `motion-formats`, `motion-metrics`, `motion-viewer` (rerun 0.47.0), `clap`,
`ctrlc`, `tempfile`, `thiserror`; for tests `pulldown-cmark` (already in the workspace). No new dependency
from outside the workspace.

**Spec:** `docs/specs/phases/P11-comparison-and-answer.md` ("the spec"; §n is its section n) and decision
0017. `docs/contracts/{results,episode}.md` bind too, as written.

## Files and areas this phase touches

- New: `crates/motion-compare/**`, `crates/motion-cli/src/commands/compare.rs`,
  `crates/motion-cli/src/commands/compare/**`, `crates/motion-cli/tests/{compare.rs,compare_look.rs}`
- Changed: `crates/motion-viewer` (`replay.rs`, its tests, README), `crates/motion-cli` (`replay.rs`,
  `outputs.rs`, `commands.rs`, `Cargo.toml`, README), `Cargo.toml` (one member path),
  `Cargo.lock`, `docs/status.md`, this plan
- Protected and not changed on this branch: `docs/**` outside plans/status/results,
  `crates/motion-formats/**`, `.github/**`, `xtask/**`, `gate/**`, `[workspace.lints]`, `[tool.ruff]`. No
  contract changes (§6).
- `docs/results/{look,comparison}.json` and `answer.md` are **not** committed here (§5.8).

## Global Constraints

From the umbrella spec, verbatim.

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

The phase's acceptance criteria, verbatim.

**MP-11 Comparison**
- MP-11.1 `motion compare` writes one report from the results of R1–R3: every measure of §4 with its
  limit and verdict, and the rerun recordings of the ten fixed scenes, P08 next to P10.
- MP-11.2 `docs/results/answer.md` is generated from that report and states the PoC's answer.

For every task: tests first; `// AC: <id>` directly above a test that proves a criterion; no
`unwrap`/`expect` outside tests; no `#[allow]`; `#[expect]` only with a real reason; every public item
documented; files we write have LF; paths through `std::path`. `cargo fmt --all` and
`cargo clippy -p <crate> --all-targets --locked -- -D warnings` are clean before each commit. Commits:
Conventional Commits, footers `Refs: MP-11.n`, `Phase: P11`,
`Co-Authored-By: Claude Code <noreply@anthropic.com>`. Subagents never push. A limit is never softened and
a number never adjusted to get a better verdict.

## Review Focus

Inputs the spec implies that are easy to miss; each has a test in the task named.

- A value exactly at a limit, and one that rounds to it (19.96 mm against 20): the verdict follows the
  stored number and the text shows enough digits to tell them apart (Tasks 2, 5).
- The two recording folders swapped, or one file of another checkpoint or setting: refused with the file
  named, nothing written (Tasks 3, 6).
- `comparison.json` or `answer.md` of somebody else at the target: refused and untouched; our own, also
  with CRLF: replaced (Task 6).
- The viewer cannot show a pair, or Ctrl+C comes while it is open: no judgement of an unseen pair,
  nothing written, and the message says so (Task 7).
- A command with a bar, a backtick, a backslash, `<` or `*` in the sources table: the table keeps its cells
  and the text reads as typed (Task 5).

## Decisions of this plan

Where the spec leaves something open. Each is a `Ruling:` in the ledger and in the pull request.

1. **A point** is a value's name and the texts some of its conditions must have; other conditions are free.
   Exactly one value must match: none is "missing", more are "doubled". A number where a text is asked
   does not match.
2. **Limits as words.** A limit is `Grades { good, between, bad }`, `Pass(words)` or `Recorded(words)`. For R2,
   whose criterion is a sentence, the measure is "shove episodes of 30 s without a helper" with the limit
   "Survives 95 of 100", and "Throughput in steps per second" with "recorded". Both rows of R3's falls
   carry the umbrella's words; their value names tell them apart, and the page says of the second
   "none allowed".
3. **R1 without a usable setting** is judged "bad" by the table, but R3 then has no limit for its helper
   share, so the command refuses with a message that says exactly this. `motion eval imitation` refuses
   such a file too.
4. **`broken`** of R2 is held to the same rule as `broken_episodes`. A recording with a broken step is
   refused too: its numbers prove nothing.
5. **`answer` returns a `Result`**, not a bare `String`: a report without a value the page needs is an error,
   never a page with a hole. It still sees nothing but the report.
6. **Generated shoves** give `falls` and `measured_time` for `P10` only: the page uses no others.
7. **`--rrd` may not be the folder of `--out` or `--answer`, or lie in it**: `docs/results/` holds results only.
8. **Stopping `look`** (`q`, end of input, Ctrl+C, "no" at the end) ends with exit code 1 and the message
   `nothing was written`. The question over all scenes has no `[r]`.
9. **A pair that could not be shown** can only be shown again or end the session; it cannot be judged. A
   missing `uvx` ends the command at once.
10. **The unit** of `prefers_p10` and `answer` is `1`, that of counts `count`, as in the other results files.
11. **`eval.rs` is not touched:** P12 owns `commands/eval*` in its build, so its private `results_text` stays there
    and `compare/` has one of its own for its two commands.

---

### Task 1: A name for each view of a recording

**Files:**
- Modify: `crates/motion-viewer/src/replay.rs`, `crates/motion-viewer/README.md`,
  `crates/motion-cli/src/commands/replay.rs`
- Test: `crates/motion-viewer/tests/viewer/replay.rs`

**Interfaces:**
- Produces, in `motion_viewer::replay`:
  ```rust
  /// An episode file to show and the name of its view.
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct Titled { pub path: PathBuf, pub name: String }
  impl Titled {
      pub fn new(path: &Path, name: &str) -> Self;
      /// Named after its file.
      pub fn by_file_name(path: &Path) -> Self;
  }
  pub fn write_rrd(first: &Titled, second: Option<&Titled>, out: &Path)
      -> Result<Vec<Shown>, ViewerError>;
  ```
- Produces, in `motion-cli` `commands/replay.rs`:
  `pub(super) fn view(first: &Titled, second: Option<&Titled>) -> anyhow::Result<()>` (today's private `view`,
  which makes the temporary recording, opens the viewer and removes the folder).

- [ ] **Step 1: failing test** `the_views_have_the_names_they_are_given` (`// AC: MP-11.1`): two episodes with
  the same file name in two folders, named `P08, no learning` and `P10, learned`; `recording.views()` equals
  `["A: P08, no learning", "B: P10, learned"]`. The existing tests call `Titled::by_file_name` and keep every
  assertion.
- [ ] **Step 2:** `cargo nextest run -p motion-viewer --locked` does not compile: `Titled` is missing.
- [ ] **Step 3: implement.** `Episode::name` goes; `motion replay` passes `Titled::by_file_name`. README: one
  sentence.
- [ ] **Step 4:** `cargo nextest run -p motion-viewer -p motion-cli --locked -E 'package(motion-viewer) or binary(replay)'`
  passes.
- [ ] **Step 5: commit** `feat(viewer): name the views of a recording`.

---

### Task 2: The crate, its inputs and the table of measures

**Files:**
- Create: `crates/motion-compare/{Cargo.toml,README.md}`, `src/{lib,error,find,inputs,measures}.rs`,
  `tests/compare/{main,support,inputs,measures,umbrella}.rs`
- Modify: root `Cargo.toml` (`motion-compare = { path = "crates/motion-compare" }`), `Cargo.lock`

Dependencies: `motion-formats`, `motion-metrics`, `thiserror`. Dev-dependencies only from the workspace's list.

**Interfaces:**
- Produces:
  ```rust
  // error.rs: every variant names the file; its message says the value or key and what is wrong.
  pub enum CompareError { … }

  // inputs.rs
  pub struct Source { pub file: String, pub sha256: String, pub results: Results }
  /// The two sides of the comparison: R1 (P08) and R3 (P10).
  pub struct Sides { r1: Source, r3: Source }
  impl Sides {
      pub fn new(r1: Source, r3: Source) -> Result<Self, CompareError>;
      pub fn r1(&self) -> &Source;
      pub fn r3(&self) -> &Source;
      pub fn physics(&self) -> &PhysicsSettings;
  }
  pub struct Inputs { sides: Sides, r2: Source, look: Option<Source> }
  impl Inputs {
      pub fn new(sides: Sides, r2: Source, look: Option<Source>) -> Result<Self, CompareError>;
      pub fn sides(&self) -> &Sides;
      pub fn r2(&self) -> &Source;
      pub fn look(&self) -> Option<&Source>;
      /// The seeds of every file, sorted, each once.
      pub fn seeds(&self) -> Vec<u64>;
  }

  // find.rs
  pub(crate) fn one<'a>(source: &'a Source, name: &str, point: &[(&str, &str)])
      -> Result<&'a Measure, CompareError>;
  /// None when there is none; more than one is still an error.
  pub(crate) fn at_most_one<'a>(source: &'a Source, name: &str, point: &[(&str, &str)])
      -> Result<Option<&'a Measure>, CompareError>;

  // measures.rs
  pub enum Verdict { Good, InBetween, Bad, Pass, Fail, Open, Recorded }  // text() and from_text()
  pub enum Limit {                                                       // Display
      Grades { good: &'static str, between: &'static str, bad: &'static str },
      Pass(&'static str),
      Recorded(&'static str),
  }
  pub enum Part { Stands, Follows, Survives, NeedsLessHelp, LooksBetter }  // with `ALL`
  pub struct Entry {
      pub question: Question,
      pub measure: &'static str,
      pub limit: Limit,
      pub part: Option<Part>,
      …  // private: the function that reads and judges its values
  }
  pub fn table() -> &'static [Entry];
  /// One judged value: its name, number and unit; `limit_value` only for R3's helper share.
  pub struct Judged {
      pub entry: &'static Entry,
      pub value: Measure,
      pub limit_value: Option<f64>,
      pub verdict: Verdict,
  }
  /// In the order of the table. An entry may give two rows (R3's falls).
  pub fn judge(inputs: &Inputs) -> Result<Vec<Judged>, CompareError>;
  /// Fail when one fails, else open when one is open, else pass.
  pub fn verdict_of(verdicts: impl IntoIterator<Item = Verdict>) -> Verdict;
  ```
  P12 adds R4 as entries and nothing else. The number rules are plain functions `fn(f64) -> Verdict`, tested
  alone. Names and limits: the cells of the umbrella's tables word for word, and Decision 2. The points and
  rules: the table of §5.2. The texts of the verdicts: §5.4. This task judges the preference from the value
  `prefers_p10` without `scene`; Task 3 moves that to `look`.

- [ ] **Step 1: support.** `support.rs` builds valid synthetic `Results` for R1, R2, R3 and `look` with the shapes
  of the real files (read `docs/results/r1.json` to `r3.json`: R1 also has grid points with the same value
  names but no `scene`), and functions to set, remove and double one value. It says that nothing in it was
  measured. It uses only the public API, since Task 6 includes it from `motion-cli` with `#[path]`.
- [ ] **Step 2: failing tests** (`// AC: MP-11.1`), one per rule, just inside, at and just outside:

  | Rule | Expected |
  |---|---|
  | R1 helper share | 69.999 good; 70 and 90 in between; 90.001 bad; 0 usable settings bad, with or without a share |
  | R1 spread | 0.999 bad; 1 and 2.999 in between; 3 and 12 good; 12.001 and 20 in between; 20.001 bad |
  | R1 peak share | 49.999 bad; 50 and 79.999 in between; 80 good |
  | R2 survived | 94 fail; 95 pass |
  | R3 helper share | half of R1's pass, `next_up` of it fail; `limit_value` is that half |
  | R3 falls | 0.1 per minute pass; 0.1001 fail; 0.0 with one fall on `shoves` fail |
  | R3 joint error | 4.999 pass; 5 fail |
  | R3 sliding | 19.999 pass; 20 fail |
  | R3 preference | `P10` pass; `P08` and `no difference` fail; no file open |

  Refusals, each asserting file and value name in the message: missing; doubled; `scenes` as a number; a
  wrong `question`; each file with other physics (the key is named); another `r1_best_helper_share`;
  `broken_episodes` 1 in each judged group (`walk-punch-starts`; `bumps`, `walks`, `shoves`, `generated-shoves`);
  `broken` 1 in R2; `episodes` 99 in R2; no usable setting (Decision 3).
  `umbrella.rs`: every measure and every limit cell is in §4 of `docs/specs/00-umbrella.md` (white space made one
  space); every row of the tables of R1 and R3 has an entry with exactly its cells; both sentences of R2
  are covered. `the_real_files_are_judged`: the three files of the repository give a verdict for every
  entry; no verdict is asserted.
- [ ] **Step 3:** run them: they do not compile. **Step 4: implement.**
- [ ] **Step 5:** `cargo nextest run -p motion-compare --locked` passes. README: what the crate is, its modules, how
  a measure is added. **Step 6: commit** `feat(metrics): judge the measures of the result questions`.

---

### Task 3: Recordings that belong to the results, and what `look` writes

**Files:**
- Create: `crates/motion-compare/src/{recordings,look}.rs`, `tests/compare/{recordings,look}.rs`
- Modify: `src/{lib,error,measures}.rs`, `tests/compare/support.rs`, README

**Interfaces:**
- Consumes: `Sides`, `Source`, `find`.
- Produces:
  ```rust
  // recordings.rs
  /// walk-flat, walk-bumps-1 … 5, walk-shoves-1 … 3, walk-punch
  pub const FIXED_SCENES: [&str; 10];
  pub fn file_name(scene: &str) -> String;  // "<scene>.episode.msgpack"
  pub enum Side { P08, P10 }  // name(): "P08", "P10"; title(): "P08, no learning", "P10, learned"
  /// A recording that was read whole; `file` is for messages.
  pub struct Recording { pub file: String, pub sha256: String, pub episode: Episode }
  /// A scene whose two recordings passed every check of §5.3.
  pub struct Pair { … }  // scene() -> &str, sha256(Side) -> &str, seed() -> u64
  pub fn check_pair(sides: &Sides, scene: &'static str, p08: &Recording, p10: &Recording)
      -> Result<Pair, CompareError>;

  // look.rs
  pub enum Preference { P08, P10, NoDifference }  // text(): "P08", "P10", "no difference"
  /// The values of `look.json` (§5.7), scenes in the given order, the overall one last.
  pub fn values(answers: &[(Pair, Preference)], overall: Preference) -> Vec<Measure>;
  /// What a `look.json` says. Refuses a scene that is missing or unknown and an answer that does
  /// not fit its number.
  pub struct Judgement { … }
  impl Judgement {
      pub fn of(source: &Source) -> Result<Self, CompareError>;
      pub fn overall(&self) -> Preference;
      pub fn scenes(&self) -> usize;
      /// Whether it was made of these recordings, by their hashes.
      pub fn check(&self, pairs: &[Pair]) -> Result<(), CompareError>;
  }
  ```
  Conditions of a scene's `prefers_p10`: `scene`, `answer`, `p08_sha256`, `p10_sha256`; of the overall one:
  `answer`.

- [ ] **Step 1: support.** Small episodes for the ten scenes on both sides: about 30 steps of the doll of
  `docs/contracts/examples/fall.episode.msgpack` with feet that move in contact, lifted by a helper of
  different force per side; `walk-punch` falls on both sides; one scene has no footstep. Results of R1 and R3
  whose per-scene values come from `motion_metrics::Totals` over exactly these episodes, so that a pair
  passes by construction.
- [ ] **Step 2: failing tests** (`// AC: MP-11.1`). All ten pairs pass, the one without `foot_sliding` included.
  Refused with the file named, one case each: other physics; another body; another clip hash; another
  scene name; a changed shove; another ground seed; a P10 of another checkpoint and of another run; a P08
  of another setting and one without `conditions`; the two sides swapped; each of `falls`, `helper_share`,
  `foot_sliding` off by a relative 1e-8 in the results (1e-12 passes); `foot_sliding` in only one of results
  and recording; a broken step. Another commit and another helper pass.
  `look`: values, conditions, units and order of ten answers; `Judgement::of` reads them back; refused are a
  removed scene, an eleventh one, an answer `P09` and a number that does not fit its answer; `check` refuses
  one changed hash and names the scene.
- [ ] **Step 3: implement.** Measure with `Totals::of` (`StrikeMode::Skip`, no reference). Compare scenes with both
  helpers removed. The relative tolerance is one constant, 1e-9; two zeros are equal.
- [ ] **Step 4:** `cargo nextest run -p motion-compare --locked` passes. **Step 5: commit**
  `feat(metrics): check that recordings belong to the results`.

---

### Task 4: The values of the report

**Files:**
- Create: `crates/motion-compare/src/report.rs`, `tests/compare/report.rs`
- Modify: `src/lib.rs`, README

**Interfaces:**
- Consumes: `judge`, `verdict_of`, `Judgement`, `FIXED_SCENES`, `find`.
- Produces: `pub fn values(inputs: &Inputs) -> Result<Vec<Measure>, CompareError>` and
  `pub fn is_report(results: &Results) -> bool` (no `question`, and exactly one value `answer` with a text
  `verdict`).

- [ ] **Step 1: failing tests** (`// AC: MP-11.1`): the values are those of the table of §5.4 with exactly its
  conditions, for the synthetic inputs: one row per judged value; `scenes_looked_at` 0 without `answer` and 10
  with it; `measures_passed` for R2 (`of` 1) and R3 (`of` 5: the two rows of falls are one measure); `answer`
  1/`yes`, 0/`not yet` (also when something else is open), 0/`open`; the six values per scene and controller, a
  missing `foot_sliding` left out; `falls` and `measured_time` of `generated-shoves`; `level` and `helper_factor`;
  one `source_values` per file, `look` included, with its number of values. Wrapped in `Results`, they pass
  `results::save` and `results::load` unchanged, and `is_report` holds; it does not for R1, R2, R3 and `look`. The
  repository's three files give a valid report.
- [ ] **Step 2:** run: fails to compile. **Step 3: implement**, one function per row of §5.4.
- [ ] **Step 4:** the crate's tests pass. **Step 5: commit** `feat(metrics): gather the comparison in one report`.

---

### Task 5: The answer

**Files:**
- Create: `crates/motion-compare/src/answer.rs`, `src/answer/{markdown,numbers,parts}.rs`,
  `tests/compare/answer.rs`, `tests/fixtures/answer-{yes,not-yet,open}.md`
- Modify: `src/lib.rs`, README

**Interfaces:**
- Consumes: the values of Task 4, `table()`, `Part`, `Verdict`.
- Produces: `pub const FIRST_LINE: &str` (the first line of §5.5) and
  `pub fn answer(report: &Results) -> Result<String, CompareError>` (Decision 5).

Wording, fixed here within §5.5:

- Title, question (that of the umbrella's §1, without its bold marks; a test finds it there), headline.
- Headlines: `**Yes.** All 6 measures passed.`; `**Not yet.** 2 of 6 measures failed: <list>; 1 is open: <list>` (the
  second half only when something is open; `are` from two on); `**Open.** No measure failed; 1 is open: <list>`. An
  item of a list is the measure's name with its value in brackets; the preference has no value until it was
  looked at.
- The parts and their first column are those of §5.5; the answer is `yes`, `not yet` or `open`. Third column:
  - `R2: 69 of 100 episodes (95 needed)`
  - `joint error 1.9 cm (below 5 cm needed); foot sliding 68 mm per step (below 20 mm needed)`
  - `0.05 falls per minute (at most 0.1), 1 in 19.8 minutes; 0 on the fixed scenes with shoves (none allowed); with the helper at 20 % of its limits`
  - `2.3 % of the weight on bumps against 60.9 % without learning (at most 30.4 % needed)`
  - `Jann prefers P10`, `Jann prefers P08`, `Jann sees no difference` or `Jann has not looked at the ten scenes yet`
- "Every measure": question, measure, value, limit in the umbrella's words, verdict. Last row:
  `R4`, `Can a learned strike be timed?`, `–`, `–`, `not measured (P12, optional)`. "Which varies less" has the value
  `peak speed (3.8 % against 7.5 %)`, `change of momentum (7.5 % against 3.8 %)` or `both the same (3.8 %)`.
- "The ten fixed scenes": one row per scene, `P08 / P10` in one cell each for falls, measured time in s, helper
  share, side share, joint error and foot sliding; a missing value is `–`. One sentence above it: helper share
  and joint error cover the time before a fall.
- "Where the numbers come from": file, question, command, commit, with `with uncommitted changes` when dirty.
- Decimals: %, cm, minutes and s 1; mm and counts 0; per minute 2.

- [ ] **Step 1: failing tests** (`// AC: MP-11.2`).
  `numbers.rs` (unit): `text(value, decimals, limits)` gives `68` for 67.84, `19.96` for 19.96 at 0 decimals against
  20, `20` for exactly 20, `0.0999` for 0.0999 at 2 decimals against 0.1, and never `-0`.
  `markdown.rs` (unit): escaped text, parsed again with `pulldown-cmark` with tables on, is the text as typed, for
  a bar, a backtick, a Windows path with a space, `*x*`, `<b>`, `_a_`, `[x](y)` and `&amp;`; a line break becomes a space.
  `answer.rs`: the texts of three reports (all passed, one failed, one open) equal the three stored files byte
  for byte; each has LF only, ends in one line break and starts with `FIRST_LINE`; every entry of R2 and R3 with a
  pass limit has exactly one part and every part has an entry; a command with a bar and a backtick leaves its
  row as many cells as the header; a report without the `measured_time` of the generated shoves is an error that
  names it; the repository's files give a page whose headline names every failed measure of its report.
- [ ] **Step 2:** run: fails. **Step 3: implement** with `std::fmt`; the headline and the parts read verdicts from the
  report and never judge again. Read the three stored texts by eye before committing them.
- [ ] **Step 4:** the crate's tests pass. **Step 5: commit** `feat(metrics): write the answer from the report`.

---

### Task 6: `motion compare`

**Files:**
- Create: `crates/motion-cli/src/commands/compare.rs`, `src/commands/compare/{sides,replace,results_text}.rs`,
  `crates/motion-cli/tests/compare.rs`
- Modify: `src/commands.rs`, `src/commands/outputs.rs`, `Cargo.toml`, `README.md`

**Interfaces:**
- Consumes: Tasks 1 to 5; `motion_drive`'s `sha256_hex` when it is public, else `sha2` as a dependency.
- Produces:
  ```rust
  // compare/results_text.rs: used by both commands
  pub fn results_text(question: Option<Question>, provenance: Provenance, physics: PhysicsSettings,
      seeds: Vec<u64>, values: Vec<Measure>) -> anyhow::Result<String>;

  // outputs.rs: `replaced` are checked like `files`, but may exist (not as a folder)
  pub struct Outputs { pub files: Vec<Output>, pub replaced: Vec<Output>, pub folders: Vec<Output> }

  // compare/sides.rs: the options both commands share
  pub struct SideArgs { r1, r3, p08, p10 }  // clap::Args with the defaults of §5.1
  pub struct Scene { pub pair: Pair, pub p08: PathBuf, pub p10: PathBuf }
  impl SideArgs { pub fn load(&self) -> anyhow::Result<(Sides, Vec<Scene>)>; }  // reads and checks all
  impl Scene { pub fn titled(&self) -> [Titled; 2]; }
  pub fn source(path: &Path) -> anyhow::Result<Source>;

  // compare/replace.rs
  pub fn check_report(path: &Path) -> anyhow::Result<()>;  // absent, or `report::is_report`
  pub fn check_answer(path: &Path) -> anyhow::Result<()>;  // absent, or begins with `FIRST_LINE`, CRLF too
  pub fn replace(path: &Path, text: &str) -> anyhow::Result<()>;  // a file beside it, then a rename
  ```
  `compare::Args` uses `args_conflicts_with_subcommands`, so that Task 7 adds the subcommand `look`. A file's
  bytes are read once, for its hash and its content. An episode is dropped before the next pair is read.

- [ ] **Step 1: failing tests**, with the binary and the support of `motion-compare` through `#[path]`, in a folder
  with a space.
  `// AC: MP-11.1`: writes a report that `results::load` accepts, `answer.md`, and ten `.rrd` named after the scenes
  whose 3D views are `A: P08, no learning` and `B: P10, learned` (decoded as
  `crates/motion-viewer/tests/viewer/replay.rs` does); without `look.json` it says that the preference is open; a
  `--look` given by hand that is missing fails; a second run, after a `look.json` was added, replaces all twelve
  files and leaves no temporary one. Refused with every target as it was: a foreign file at `--out`; one at
  `--answer`; a folder at `--out`; `--out` and `--answer` at one path; `--rrd` equal to or below the folder of `--out`;
  nine recordings (the missing one is named); a cut-off one; swapped folders; a `look.json` of other recordings.
  More files in a folder do not matter.
  `// AC: MP-11.2`: `answer.md` equals `answer(&load(comparison.json))`; one with CRLF is replaced; the page holds
  the command line of a source.
  Unit tests for `replaced` in `outputs.rs` beside the existing ones, which keep every assertion.
- [ ] **Step 2:** run: fails. **Step 3: implement.** Order: outputs and foreign files, provenance, inputs, pairs,
  judgement, values and text; then the ten `.rrd`, `comparison.json`, read it again, `answer.md` last. At the end log
  the verdict and the paths.
- [ ] **Step 4:** `cargo nextest run -p motion-cli --locked` passes. README: a section `motion compare`, and the exception
  in "What is refused". **Step 5: commit** `feat(cli): compare the results and write the answer`.

---

### Task 7: `motion compare look`

**Files:**
- Create: `crates/motion-cli/src/commands/compare/{look,ask,terminal}.rs`,
  `crates/motion-cli/tests/compare_look.rs`
- Modify: `src/commands/compare.rs`, `README.md`

**Interfaces:**
- Consumes: `SideArgs`, `Scene`, `look::values`, `Preference`, `replay::view`, `files::write_all`, `Outputs`,
  `results_text`.
- Produces:
  ```rust
  // ask.rs: the dialogue of §5.7, without terminal or viewer
  pub struct Answers { pub scenes: Vec<Preference>, pub overall: Preference }
  /// `next_line` gives None at the end of the input and after Ctrl+C.
  /// None: stopped, or not to be written.
  pub fn ask(scenes: &[&str], path: &str,
      next_line: &mut dyn FnMut() -> io::Result<Option<String>>, out: &mut dyn Write,
      show: &mut dyn FnMut(usize) -> anyhow::Result<()>) -> anyhow::Result<Option<Answers>>;

  // terminal.rs
  /// Lines of stdin (any bytes, read lossily) on a thread of their own, and Ctrl+C as their end,
  /// so that a waiting question ends too.
  pub struct Lines { … }  // start() -> anyhow::Result<Self>; next() -> io::Result<Option<String>>
  ```
  Texts as in §5.7. The overall question:
  `Over all ten scenes, which do you prefer? [8] P08  [10] P10  [0] no difference  [q] stop`. Then the eleven
  answers, and `Write these answers to <path>? [y] yes  [n] no`. Answers are trimmed, and `q`, `r`, `y`, `n` count in
  either case.

- [ ] **Step 1: failing tests** (`// AC: MP-11.1`).
  `ask.rs` (unit), with lines from a list and a `show` that notes its calls: ten different answers and an overall one
  come back in order, and each pair was shown once, before its question; `walk-punch` asks "Which moves better?";
  `3 of 10 · walk-bumps-2 · left: P08, no learning · right: P10, learned` is in the output; `x`, an empty line and `9`
  ask again without showing; `r` shows again; `10` with CRLF is `P10`; `q` and the end of the input at a scene, at the
  overall question and at the last one, and `n`, give None; after a `show` that fails the question has only `[r]` and
  `[q]`, `10` is no answer, and `r` with success brings the full question back; `ViewerError::NoUvx` ends with that
  error.
  `compare_look.rs` (binary): an existing `--out` is refused before anything is asked and stays; with an empty `PATH`
  for programs it fails, names `uv` and writes nothing; swapped folders are refused.
- [ ] **Step 2:** run: fails. **Step 3: implement.** The command checks `--out` first, then loads the pairs, shows them
  through `replay::view`, and writes with `question` R3, the physics of the results and the seeds of the scenes. A
  stop is an error whose text has `nothing was written`. The Ctrl+C handler only sends on the channel and logs
  `stopping: close the viewer if it is still open`.
- [ ] **Step 4:** `cargo nextest run -p motion-cli --locked` passes. README: `look`, who runs it and what stops it.
  **Step 5: commit** `feat(cli): ask which doll walks better`.

---

### Task 8: The real files (controller)

**Files:** Modify: `docs/status.md`

Runs in the session, not in a subagent.

- [ ] **Step 1:** `cargo run --release -p motion-cli -- compare` with the real result files and `--p08`, `--p10` of the
  main checkout; `--out`, `--answer` and `--rrd` in the scratch folder. Read the report and the page; compare every
  number of §3.1 with them. Time it.
- [ ] **Step 2:** `motion compare look` with the input ended at once, into the scratch folder: nothing is written. The
  session never judges.
- [ ] **Step 3:** "Runs for Jann" gets both commands, `look` first, with their paths; "Needs Jann" keeps the note
  about the folders.
- [ ] **Step 4: commit** `docs: hand the comparison to jann`.

## Coverage of the spec

| Spec | Task | Spec | Task |
|---|---|---|---|
| §5.1 commands | 6, 7 | §5.5 answer | 5, 6 |
| §5.2 measures | 2 | §5.6 pairs as recordings | 1, 6 |
| §5.3 recordings | 3, 6 | §5.7 look | 3, 7 |
| §5.4 comparison.json | 4, 6 | §5.8 after the build | 8, and the session after the merge |
| §7 tests | in every task | §8 P12 | 2 (an entry per measure) |
