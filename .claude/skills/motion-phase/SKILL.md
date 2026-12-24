---
name: motion-phase
description: Use to run the next phase of theos-motion-poc (or a phase Jann names) in two sessions — refinement (state-of-the-art check, phase spec) and build (plan, subagent-driven build, final review loop, PR) — following the umbrella spec in docs/specs/00-umbrella.md.
---

# Run one phase

Announce: "Running phase PNN with the motion-phase skill." Read `CLAUDE.md` first; its rules and its
changes to the superpowers loop apply to every step below.

## Two sessions per phase

A phase takes two sessions, never three (decision 0005):

| Session | Steps | Ends when |
|---|---|---|
| **Refinement** | 0 and 1: state-of-the-art check, brainstorming with Jann, phase spec | the spec PR is merged |
| **Build** | 0 and 2 to 6: plan, build, final review loop, verification, PR | the build PR is merged and `docs/status.md` says `done` |

- The state of the phase decides which one this session is: `todo` means refinement; a merged spec
  PR means build.
- The build session reviews its own work through fresh subagents (steps 3 and 4). Do not hand the
  plan or the review to a further session.
- The phase spec is the whole handover: the build session has not seen the brainstorming, so
  everything it needs is in the spec.
- A session that ends early is resumed or replaced by one of the same kind, which continues from the
  branch, the ledger and `docs/status.md`.

## 0. Pick the phase

1. Read `docs/status.md` and `docs/specs/00-umbrella.md` §3.
2. Take the phase Jann named, or else the lowest-numbered phase whose dependencies are `done`, whose
   state is `todo`, or whose spec PR is merged and not built yet, and which no active session holds.
   A phase that still says `spec-pr` although its spec PR is merged counts as `spec-approved`, and
   the "Active sessions" row of its refinement session is free for the build session to take over.
3. If its phase spec PR is open and not merged, stop: tell Jann the spec waits for approval.
4. Add the phase to "Active sessions" in `docs/status.md` with what it owns and uses (`CLAUDE.md`,
   "Parallel sessions"). Read the rows of the other active sessions.

## 1. Phase spec (refinement session; state `todo` → `spec-pr`)

1. superpowers:using-git-worktrees: worktree `.worktrees/PNN-<slug>-spec` on a new branch
   `spec/PNN-<slug>` from current `origin/main`. All work of this step happens there.
2. **State-of-the-art check** (`CLAUDE.md`), before any design.
3. superpowers:brainstorming, starting from the phase's umbrella entry, the contracts it uses, the
   check's findings and the code that exists. Scope and ACs are fixed by the umbrella; the questions
   are about how. **Discuss the architecture with Jann**: the real options, what each trades off,
   your recommendation; he chooses.
4. Write `docs/specs/phases/PNN-<slug>.md` with: goal, ACs copied verbatim, state of the art,
   architecture with the options considered and the choice, design, interfaces other phases will
   use, contracts used and any contract change needed, risks, and the "Review Focus" inputs most
   likely to break it. A choice that binds later phases also gets a decision in `docs/decisions/`.
5. Commit, push, open a PR titled `docs(spec): <name> (PNN)`. Do not enable auto-merge (protected
   path). Set the phase to `spec-pr` in `docs/status.md` in the same PR.
6. Tell Jann the spec is ready for review and work the comments into the same PR.
7. Once the PR is merged, remove the spec worktree, give Jann the line that starts the build session,
   and end: "Run phase PNN with the motion-phase skill, from step 2 (plan) on. The spec is merged
   (PR #<n>)." Never start the plan in this session.

## 2. Plan (build session; state `spec-approved` → `in-progress`)

Start only when the spec PR is merged.

1. superpowers:using-git-worktrees: worktree `.worktrees/PNN-<slug>` on a new branch
   `phase/PNN-<slug>` from current `origin/main`.
2. superpowers:writing-plans → `docs/plans/PNN-<slug>.md`. Global Constraints = umbrella G1–G13 plus
   the phase ACs, verbatim. Each task lists the AC ids its tests prove. List the files and areas
   the phase touches at the top.
3. Self-review the plan against the phase spec, then continue without waiting.
4. Set the phase to `in-progress` in `docs/status.md`; update its "Active sessions" row; commit.

## 3. Build

superpowers:subagent-driven-development over the plan, with superpowers:test-driven-development in
every implementer. Tests carry `// AC: <id>` (Python `# AC: <id>`). Never change protected paths on
this branch, not in the fixes of the final review loop either (`CLAUDE.md` hard rule 3).

Before touching anything another active session owns, follow "Parallel sessions" in `CLAUDE.md`.

Push when CI feedback helps, and after every push watch the PR with `cargo xtask pr-watch <n>`
under Monitor (`CLAUDE.md`, "CI and pull requests").

Training: prove every training command with a smoke run of at most 15 minutes. Write the full run's
exact command, expected duration and output folder into `docs/status.md` under "Runs for Jann".

## 4. Final review loop

As defined in `CLAUDE.md` ("Final review is a judged loop"): fresh whole-branch reviewer each round;
every finding is fixed or ruled not worth fixing (`Ruling:` line), and Minor findings that change no
behaviour and risk nothing are ruled; one fix subagent per round with the complete list of findings
to fix; stop when a fresh reviewer reports nothing worth fixing. After 5 rounds: one last fix wave
and a targeted review of it, then open the PR ready (not draft) with its open findings listed.

## 5. Verify

superpowers:verification-before-completion: run `cargo xtask gate` and read the output. Every phase
AC must show at least one passing test in `cargo xtask ac-trace --phase PNN`. Before claiming the
phase done, the gate and the phase's result commands (smoke size) have run on Windows; if this
session is not on Windows, say so under "Needs Jann" with the command to run.

## 6. PR

1. Set the phase to `pr-open` in `docs/status.md`; add anything for Jann under "Needs Jann".
2. Push, open the PR with a Conventional Commit title ending in the phase
   (`feat(sim): doll and world (P02)`, see `CONTRIBUTING.md` §3) and the template filled: ACs met,
   final review rounds and last verdict, every ruling, agreements with other sessions, open
   findings if the loop hit its cap, gate output summary.
3. Enable auto-merge if the PR touches no protected path; otherwise leave it for Jann.
4. When it is merged, this session sets the phase to `done` and removes its "Active sessions" row in
   a small `docs/` PR, and messages the active sessions that depend on it.

## Results

When Jann reports a finished full run, a session (any phase's, or one he names) runs the phase's
`eval` command, commits the results file to `docs/results/` in a `docs/` PR, and fills the result
question's row in `docs/status.md`. It never edits the numbers.
