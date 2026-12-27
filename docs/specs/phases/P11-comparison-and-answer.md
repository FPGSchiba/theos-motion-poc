# P11 · Comparison and answer — phase spec

Status: accepted when Jann merges this file · 27 Dec 2026
Umbrella entry: `docs/specs/00-umbrella.md` §3, P11; result questions R1 to R3, §4
Decision: `docs/decisions/0017-one-report-and-a-strict-answer.md`

Marks: **(Jann)** is a choice Jann made in the brainstorming. **(shown)** is a proposal he was shown
there and did not object to. **(call)** is a choice of this spec that he has not seen; correct it in
the review.

## 1. Goal

One command turns the result files of R1 to R3 into one report: every measure of the umbrella's §4
with its limit and its verdict, and the ten fixed scenes as recordings with P08 next to P10. A second
command asks Jann what he sees in them. The answer of the PoC is generated from the report.

**Not in this phase:** new measurements, simulation, training, any change to a limit or a measure, R4
(P12), charts, and a web page.

## 2. Acceptance criteria

Copied verbatim from the umbrella.

**MP-11 Comparison**
- MP-11.1 `motion compare` writes one report from the results of R1–R3: every measure of §4 with its
  limit and verdict, and the rerun recordings of the ten fixed scenes, P08 next to P10.
- MP-11.2 `docs/results/answer.md` is generated from that report and states the PoC's answer.

## 3. State of the art

Checked on 27 Dec 2026. For the papers and the blog post only the summaries of a search were read.

| Part | What exists | Finding | Choice |
|---|---|---|---|
| Two episodes side by side | `motion replay a b --save` (P04) on [rerun](https://github.com/rerun-io/rerun) 0.47.0, the newest version on crates.io; [Foxglove's comparison mode](https://docs.foxglove.dev/docs/visualization/comparison-mode) | Ours exists. Probed on Windows with the real recordings of `walk-shoves-1`: 0.9 s, 8.4 MB per pair. Foxglove would need another recording format | `motion-viewer`, with names for the two views (§5.6) |
| Measures from an episode | `motion-metrics` (P07) | Exists | Used to check the recordings (§5.3) |
| Report with limits and verdicts | [ProtoMotions' evaluators](https://nvlabs.github.io/ProtoMotions/api_reference/protomotions.agents.evaluators.html); [mjlab's nightly benchmark](https://mujocolab.github.io/mjlab/nightly) | They compute measures inside their own simulators. No tool was found that judges result files against limits | Own code: one table of measures (§5.2) |
| Asking a person | Side-by-side videos in studies of simulated characters: [2503.07481](https://arxiv.org/pdf/2503.07481), [2405.18418](https://arxiv.org/pdf/2405.18418) | Pairs, a forced choice, often with random sides. Ours is one judge whom the umbrella names | Pairs, sides fixed (§4.2) |
| How much a count proves | [NVIDIA on evaluating policies](https://developer.nvidia.com/blog/how-to-evaluate-general-purpose-robot-policies-for-real-world-deployment/) recommends confidence intervals | The umbrella's limits are on the plain numbers | The report shows counts and times beside a rate; no interval **(call)** |
| Writing Markdown | [`minijinja`](https://crates.io/crates/minijinja) 3.1.0 (Apache-2.0) | Works, but the page is one screen of text and three tables | `std::fmt`; no new crate |

**Are we rebuilding something that exists?** No. **Is the plan still the state of the art?** Yes, for
one judge and fixed limits. No new crate is needed.

### 3.1 What the files already say

`docs/results/r1.json` to `r3.json` are on `main`, so this spec was written with the numbers known.
That is why the rules below follow the umbrella word for word and add no leniency.

| Question | Measure | Value | Limit | Verdict |
|---|---|---|---|---|
| R1 | Helper share on bumps | 60.9 % | below 70 % | good |
| R1 | Spread of the peak fist speed | 3.8 % | 3–12 % | good |
| R1 | Peak fist speed against the clip's | 110 % | at least 80 % | good |
| R2 | Survived shove episodes | 69 of 100 | 95 | fail |
| R3 | Helper share on bumps | 2.3 % | 30.4 % | pass |
| R3 | Falls | 0.05 per minute, 1 in 19.8 minutes | 0.1 per minute | pass |
| R3 | Joint error | 1.9 cm | 5 cm | pass |
| R3 | Foot sliding | 68 mm | 20 mm | fail |
| R3 | Jann's preference | – | P10 | open |

**Jann has seen three pairs** (`walk-shoves-1`, `walk-bumps-1`, `walk-flat`) on 27 Dec 2026 and clearly
prefers P10 (`docs/status.md`). The measure asks for all ten scenes, so it stays open until he has run
`motion compare look` (§5.7).

**The recordings of P08.** `r1.json` was made without `--recordings`. The files in
`runs/p08-fixed-scenes` come from a second run of the same sweep at commit `7b9092c`; all 1,882 values
of its results equal those of `r1.json`. P10's are in `runs/imitation-fixed-scenes`, from the run that
wrote `r3.json`. Both folders are in the main checkout only and are ignored by git.

## 4. Architecture

Chosen by Jann on 27 Dec 2026 **(Jann)**.

### 4.1 Where the report lives

| Option | Trade-off |
|---|---|
| **A. `docs/results/comparison.json` in the results format, limit and verdict as conditions of a value (chosen)** | The check `results` judges it already, no protected path changes. Verdicts as texts of a condition are a little awkward |
| B. A report format of its own | Cleaner; a new contract and a change of the gate for a throwaway PoC |
| C. Only `answer.md` | Simplest; no program can read the numbers |

### 4.2 How Jann's preference is recorded

| Option | Trade-off |
|---|---|
| **A. `motion compare look` shows the ten pairs, asks after each and once overall, and writes a results file (chosen)** | Shows what was looked at. Until then the measure is "open" |
| B. A flag `--prefers p10` | Less work, no trace |
| C. As A, with hidden sides | Fairer in theory; P08's doll slides more than a metre per footstep and is recognised at once |

### 4.3 How the answer gets its headline

| Option | Trade-off |
|---|---|
| **A. Strict: "yes" only when R2 and R3 pass every limit, else "not yet" with what failed; below it the parts of the goal one by one (chosen)** | Follows "All must hold" of the umbrella |
| B. Three steps with "partly" | Nearer to the impression; a rule made after the results were seen |

### 4.4 Where the code lives

| Option | Trade-off |
|---|---|
| **A. A small library `motion-compare` and a thin command in `motion-cli` (chosen)** | The rules are tested without files; R4 is one more entry in the table |
| B. All in `motion-cli` | One crate fewer; rules mixed with files and a viewer |

```text
r1.json r2.json r3.json ──────────┐
recordings of P08 and P10 ── check ┼─> motion compare ─┬─> comparison.json ─> answer.md
        │                          │                   └─> runs/comparison/<scene>.rrd (10)
        └─> motion compare look ─> look.json (Jann's preference)
```

The command reads files and never simulates **(shown)**.

## 5. Design

### 5.1 The commands

```text
motion compare [--r1 docs/results/r1.json] [--r2 docs/results/r2.json] [--r3 docs/results/r3.json]
               [--look docs/results/look.json]
               [--p08 runs/p08-fixed-scenes] [--p10 runs/imitation-fixed-scenes]
               [--rrd runs/comparison]
               [--out docs/results/comparison.json] [--answer docs/results/answer.md]

motion compare look [--r1 …] [--r3 …] [--p08 …] [--p10 …] [--out docs/results/look.json]
```

- Every option has the default shown. Without a file at the default of `--look`, the preference is open
  and the command says so; a file named by hand must exist.
- Everything is read and checked before anything is written.
- **`motion compare` replaces its own files (call).** Unlike all other commands of `motion`, whose
  numbers cost hours, it writes what follows from its inputs, and it runs again after Jann has
  looked. Each file is written beside its place and renamed, and `answer.md` comes last. A file at
  `--out` that is not a report of `motion compare`, and one at `--answer` that does not begin with the
  first line of §5.5, is refused.
- `motion compare look` never replaces a file: it holds a judgement.

### 5.2 The measures

`crates/motion-compare`, a library. It depends on `motion-formats`, `motion-metrics` and `thiserror`,
never on `motion-viewer`, `motion-drive` or `motion-sim`.

| Module | Job |
|---|---|
| `inputs` | the three result files, `look.json`, and what must agree between them |
| `measures` | the table of measures: where a value is found, its limit, its verdict |
| `recordings` | whether a recording belongs to the results (§5.3) |
| `report` | the values of `comparison.json` |
| `answer` | the text of `answer.md` from a report |
| `look` | the values of `look.json` from the answers given |

A measure is one entry of the table; R4 is added there by P12. **The name of a measure and the text of
its limit are the words of the umbrella's §4, and a test finds each of them there**, so that a limit
cannot drift in the code. The numbers of the rules are tested just inside, at and just outside.

| Question | Value read | Verdict |
|---|---|---|
| R1 | `best_helper_share` | good below 70; in between 70 to 90; bad above 90, or when `usable_settings` is 0 |
| R1 | `peak_limb_speed_spread`, `scene` `walk-punch-starts`, `part` `right_hand` | good 3 to 12; in between 1 to 3 and 12 to 20; bad below 1 and above 20 |
| R1 | `peak_limb_speed_share`, same point | good from 80; in between from 50; bad below 50 |
| R1 | `momentum_change_spread` beside the spread of the peak speed | recorded: which of the two is smaller |
| R2 | `survived` | pass from 95; `episodes` must be 100 |
| R2 | `train_steps_per_second` | recorded |
| R3 | `helper_share` of `policy` on `bumps` | pass up to half of `best_helper_share` in the R1 file |
| R3 | `falls_per_minute` of `policy` on `generated-shoves`, **and** `falls` on `shoves` | pass up to 0.1, **and** at 0 (P10 spec, §4.4) |
| R3 | `joint_error` of `policy` on `walks` | pass below 5 |
| R3 | `foot_sliding` of `policy` on `walks` | pass below 20 |
| R3 | the overall preference in `look.json` | pass for P10; fail for P08 and for "no difference"; open without the file |

- Rules compare the numbers as stored; only the text of `answer.md` is rounded. A value that would
  look like its limit after rounding gets more digits **(call)**.
- **A question** passes when all its measures pass, fails when one fails, and else is open. R1 has no
  verdict as a whole: it asks "how far", and it is the baseline.
- **Refused, with the file and the value named:** a missing or doubled value; a file whose `question`
  is another one; physics settings that differ between the files (`differences`); an
  `r1_best_helper_share` in R3 that is not the R1 file's `best_helper_share`; `broken_episodes` above
  0 in a group that is judged, since numbers of a broken simulation prove nothing **(call)**.
- A `dirty` input is allowed, as in the contract, and shown in the answer.

### 5.3 The recordings belong to the results

A folder holds `<scene>.episode.msgpack` for each of the ten scenes of P08's spec, §5.8. The names are
constants. Before anything is written, each file is read whole and checked:

1. It is complete, and its header has the physics settings of the result files.
2. P08's and P10's file of a scene have the same body, the same clip hashes and the same scene, but
   for the helper.
3. P10's `controller` names the run and the checkpoint of `r3.json`; P08's `conditions` are the
   setting under which `r1.json` lists its fixed scenes.
4. `falls`, `helper_share` and `foot_sliding`, measured again from the file with `motion-metrics`, equal
   the values for that scene in `r1.json` or `r3.json` within a relative 1e-9. These three need no
   clips, so the command runs without `data/`. **(call)**

So a recording of another run, setting or checkpoint cannot stand beside the numbers. The commit in a
header may differ from that of the results (§3.1); rule 4 is what counts.

### 5.4 `comparison.json`

The results format, version 1, as written. No `question`, since it answers several. `physics` is the
one of the inputs, `seeds` the union of theirs, `command`, `commit` and `machine` those of this run.

| `name` | `value` | `conditions` |
|---|---|---|
| the name of the value read | the number | `question`, `measure`, `limit`, `verdict`; for R3's helper share also `limit_value` |
| `scenes_looked_at` | 0 to 10 | the same four, for the preference; `answer` when there is one |
| `measures_passed` | how many | `question` (R2, R3), `of`, `verdict` |
| `answer` | 1 for "yes", else 0 | `verdict`: `yes`, `not yet` or `open` |
| `helper_share`, `helper_side_share`, `joint_error`, `foot_sliding`, `falls`, `measured_time` | the number | `scene`, `controller` (`P08` or `P10`), for each of the ten scenes |
| `falls`, `measured_time` | the number | `controller`, `scenes` `generated-shoves`: for the text beside the rate |
| `level`, `helper_factor` | the number | `controller` `P10` |
| `source_values` | how many values the file has | `file`, `question`, `command`, `commit`, `dirty` (`yes` or `no`), `sha256` |

Verdicts are `good`, `in between`, `bad`, `pass`, `fail`, `open` and `recorded`. Conditions allow texts
and numbers, so nothing in the contract or the gate changes.

### 5.5 `answer.md` (MP-11.2)

`answer(&Results) -> String` sees nothing but the report. The same report gives the same bytes. The
command loads the file it has just written and makes the text from that.

```text
<!-- Generated by `motion compare` from comparison.json. Do not edit. -->
# The answer of the PoC

<the question of the umbrella, §1>

**Not yet.** 2 of 6 measures failed: …; 1 is open: Jann looks at the ten fixed scenes

| Part of the question | Answer | Measures |
| Learns to stand in Rapier without a helper | … | R2: 69 of 100 (95 needed) |
| Follows the clip | … | joint error …; foot sliding … |
| Survives shoves | … | … falls in … minutes, with the helper at … % of its limits |
| Needs clearly less help | … | … % against … % without learning |
| Looks better | … | Jann's preference |

## Every measure      question, measure, value, limit, verdict
## The ten fixed scenes, P08 next to P10
## Where the numbers come from      file, command, commit
```

- **The headline** is "Yes" when R2 and R3 pass; "Not yet" as soon as one of them fails; "Open" when
  nothing failed and something is open.
- **The parts (call).** Every measure of R2 and R3 with a limit belongs to exactly one part, and a
  test proves it. A part is "yes" when all its measures pass, "not yet" when one fails, else "open".
  R3's two rows of falls are one measure.
- The headline names every failed and every open measure. R1 stands in the table with its own words.
- R4 is listed as not measured (P12, optional).
- The page says only what the report holds. It has no reasons and no outlook: an explanation of a
  bad number, such as why the feet slide, is not a measurement (G12).
- Texts from the inputs, such as commands, are escaped so that they cannot break a table.
- LF line ends, UTF-8.

### 5.6 The pairs as recordings

`motion compare` writes `<scene>.rrd` for the ten scenes to `--rrd`, P08 left and P10 right, through
`motion_viewer::replay::write_rrd`. By the probe that is about 10 s and 80 MB; the folder is under
`runs/`, which git ignores.

Today a view has the name of its file, and here both files of a pair have the same one. So
`write_rrd` gets a name for each episode **(call)**: `motion replay` goes on passing the file name, and
the comparison passes `P08, no learning` and `P10, learned`.

### 5.7 `motion compare look`

1. Checks the recordings as in §5.3.
2. For each scene: writes the pair to a temporary folder, opens the viewer as `motion replay` does,
   and asks in the terminal:

   ```text
   3 of 10 · walk-bumps-2 · left: P08, no learning · right: P10, learned
   Which walks better? [8] P08  [10] P10  [0] no difference  [r] show again  [q] stop
   ```

   For `walk-punch` it asks "Which moves better?".
3. Then once: "Over all ten scenes, which do you prefer?" with the same answers. **Only this answer is
   R3's measure**; the ten others are there for reading.
4. Shows all answers, asks whether to write them, and writes `look.json`.

- An unknown answer is asked again. `q`, the end of the input and Ctrl+C write nothing, and the message
  says so.
- **`look.json`** is a results file with `question` R3. Per scene `prefers_p10`, 1 or 0, with the
  conditions `scene`, `answer` (`P08`, `P10`, `no difference`) and the SHA-256 of both recordings;
  overall the same without `scene` and hashes. `seeds` are those of the ten scenes.
- `motion compare` compares the hashes with the recordings it is given and refuses a judgement of
  other recordings.
- **Only Jann runs it for the committed file.** A session tests it with recordings of its own and a
  temporary `--out`, and never commits a `look.json` that he did not make.
- The questions and answers are a function over a reader, a writer and "show this pair", so tests need
  neither a terminal nor a viewer.

### 5.8 After the build

1. The build session runs `motion compare` on the real files, in the main checkout's data, before the
   PR, into a temporary folder, and quotes the headline in the PR.
2. After the merge, "Runs for Jann" gets the two commands with their paths: `look` first, then
   `motion compare`. Both run from a clean checkout of `main` that has the two folders of §3.1.
3. `look.json`, `comparison.json` and `answer.md` go to `main` in one small `docs/` PR.

If the P08 recordings are lost, `motion sweep --plan scenes/r1.sweep.ron --out runs/p08-sweep.json
--recordings runs/p08-fixed-scenes` makes them again in some minutes; P10's come from
`motion eval imitation … --record`.

## 6. Contracts

**Used, as written:** `results`, `episode`, and in it `scene` and `body`.
**Changes needed:** none. **Protected paths of the build:** none.

## 7. How each criterion is proven

CI has no recordings, so tests make synthetic episodes and result files and say so.

| AC | Tests |
|---|---|
| MP-11.1 | Every rule of §5.2 just inside, at and just outside its limit. Names and limits are found in the umbrella's §4, and every row of its tables for R1 and R3 has an entry. Each refusal of §5.2 and §5.3, with the file named. The verdict of a question with passed, failed and open measures. The report passes `results::load`. The binary on ten small synthetic pairs writes the report and ten `.rrd`, whose views have the two names; a second run replaces them; a foreign file at `--out` stays. `r1.json` to `r3.json` of the repository give a report, whatever its verdicts |
| MP-11.1 | `look`: answers in, values out; an unknown answer; show again; stop and end of input write nothing; a changed recording is refused by `motion compare` |
| MP-11.2 | The text of three reports, all passed, one failed, one open, as whole stored texts; every measure of R2 and R3 in exactly one part; the file equals `answer` of the file `comparison.json`; a command with a vertical bar or a backtick does not break a table |

## 8. Interfaces for other phases

| Phase | Uses |
|---|---|
| P12 | an entry for each measure of R4 in `measures`, an option `--r4`, and `motion compare` once more |

**Agreed with P12,** whose spec session ran at the same time:

- P11 has decision 0017, P12 has 0018. P12 adds R4 after the build of P11 is merged.
- P12 brings version 3 of the scene format. Episodes hold a scene, so the recordings of §3.1 can then no
  longer be read. Its contract PR merges only after `look.json`, `comparison.json` and `answer.md` are
  on `main` (§5.8). **The session that merges them tells the P12 session,** which waits for it.

## 9. Risks

| Risk | Handling |
|---|---|
| The rules were written with the numbers known | They are the umbrella's words, checked by a test, and the headline is the strict one (§4.3) |
| "Not yet" hides how much was gained | The parts and the ten scenes stand right below it, P08 next to P10 |
| A reader takes 1 fall in 19.8 minutes for a proven rate | The count and the time stand beside it |
| R3 was measured with some help left, R2 without any | The level's share of the helper's limits stands in the part about shoves |
| The recordings exist on one machine only | §5.8 names the commands that make them again; rule 4 of §5.3 checks them |
| `helper_share` and `joint_error` cover only the time before a fall | `falls` and `measured_time` stand beside them for every scene (§5.4) |
| The policy never trained on a punch, and falls in `walk-punch` | The scene is shown and listed; no limit is judged on it, as in P10 |
| The viewer returns at once when one is open already (P04) | The question waits for an answer anyway; `r` shows the pair again |

## 10. Review Focus

The inputs most likely to break this phase:

- Values exactly at a limit; a value that rounds to its limit; 0 usable settings, where
  `best_helper_share` is missing.
- Conditions: several values with one name and different points; a number stored as text; more points
  than one that fit a rule.
- A recording that is cut off, of another checkpoint, of another setting, with the names of P08 and
  P10 swapped; a folder with nine files or with others besides.
- `foot_sliding` missing for a scene without footsteps, in both the results and the recording.
- A second run after `look`; a run that fails between the two files; `--out` and `--answer` at one
  path; `--rrd` inside `docs/results/`.
- Input that ends in the middle; CRLF from a Windows terminal; Ctrl+C while the viewer is open.
- Paths with spaces and `\` in the commands shown in `answer.md`.
- An episode in which one of the pair falls early (`walk-punch`: both do).

## 11. Left to the plan

The order of the tasks, exact Rust names, how a point is described in the table of measures, the texts
of errors, the wording of the page within §5.5, and how the tests are split into files.
