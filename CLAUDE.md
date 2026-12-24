# theos-motion-poc — instructions for Claude

This repo builds a proof of concept for learned, physically simulated character motion with Rapier
and PPO. Claude builds it; Jann owns the architecture and approves documentation. Read this file
fully at the start of every session.

The working rules are those of theos-editor (decision 0001), plus parallel sessions and the
state-of-the-art check (decisions 0002 and 0003).

## Sources of truth

1. `docs/specs/00-umbrella.md` — phases, acceptance criteria (ACs), result questions, global
   constraints.
2. `docs/gate.md`, `CONTRIBUTING.md`, `docs/contracts/` (from P01 on), `docs/decisions/`.
3. `docs/specs/phases/PNN-*.md` — the approved spec of a phase.
4. `docs/plans/PNN-*.md` — the plan of a phase.
5. `docs/status.md` — where the build stands and which sessions are active.

Higher beats lower. `docs/research.md` is background, not a source of truth.

## How work is done

- Every piece of work is a phase of the umbrella spec, run with the project skill
  `.claude/skills/motion-phase/SKILL.md`. Use superpowers for every step it names.
- One phase = one phase spec PR (waits for Jann) + one implementation branch and PR.
- One phase = two sessions: one refines it up to the merged spec, one plans, builds and reviews it up
  to the merged PR (decision 0005).
- Never work on `main`. Never push to `main`.
- **Every phase runs in its own git worktree from its first step on**, the spec included, so
  several sessions can run phases in parallel from the same clone. Consent for
  superpowers:using-git-worktrees is hereby given; use the native worktree tool if the session has
  one, otherwise `.worktrees/<name>`. Never switch branches in the main checkout.
- **One writer per worktree.** Subagents may share their session's worktree only when they run one
  after another. Agents that write in parallel each get their own worktree and branch, merged back
  into the phase branch one at a time.
- Parallel PRs touch `docs/status.md` at the same time. When a merge conflicts there, keep the
  newest state of every row and every list entry from both sides.

## Parallel sessions

Most phases run in parallel (umbrella §3). Collisions are settled between the sessions, not by
guessing.

1. When a phase starts, its session adds a row to "Active sessions" in `docs/status.md`: phase,
   worktree, branch, and the paths and contracts it **owns** (writes) and **uses** (reads). It
   removes the row when its PR is merged.
2. Before changing a path or contract that another active phase owns, or that another active phase
   uses and the change would break, contact that session with Claude Code's session messaging.
   Say what you need to change, why, and what it means for them; propose a solution.
3. Agree on one solution. Record the agreement in **both** phases' ledgers as
   `Ruling: <what> — <why> — <cost if wrong>`, naming the other phase.
4. A change to a contract in `docs/contracts/` goes into its own small `docs/` PR, which waits for
   Jann. Message every active session that uses the contract when that PR opens and when it merges.
5. If the sessions cannot agree, or the other session does not answer within its working time,
   leave that part alone, continue with the rest, and list it under "Needs Jann" in
   `docs/status.md` with both positions and a recommendation.
6. Never edit another phase's worktree or branch.

## CI and pull requests

`cargo xtask` exists from P00 on. Until then, CI checks nothing, and the setup and P00 PRs wait for
Jann anyway.

- Runner minutes are free (the repository is public), so push whenever CI feedback helps. Run cheap,
  targeted checks locally; a full `cargo xtask gate` is needed before a phase is claimed done, not
  before every push. Subagents never push.
- After opening or pushing to a pull request, watch it with `cargo xtask pr-watch <n>` under the
  Monitor tool (`timeout_ms` at its maximum). Re-arm the Monitor when it expires, until the watch
  ends.
- On Windows a running watch locks the xtask binary of its worktree: stop the Monitor before a local
  `cargo xtask` command that rebuilds xtask, and re-arm it afterwards.
- Report a pull request as finished only when the watch says `GREEN`, `WAITING FOR JANN` or
  `MERGED`. Keep the watch armed until the pull request is merged or closed.
- On `CONFLICT` (always) and on `BEHIND` (never for a pull request that waits for Jann):
  `git merge origin/main`, resolve, push. Never rebase a pushed branch.
- Do not add `needs-jann` to a pull request: `approval` adds it to one that touches a protected path.
- A `FAIL` that names only OS checks (`platforms / <os> / …`) while `main`'s latest `platforms` run
  fails the same OS the same way is not caused by the pull request: list it once in
  `docs/status.md` under "Needs Jann", report the pull request as finished with that note and keep
  the watch armed.

| When | Command |
|---|---|
| Before a push | the checks of the task, or `cargo xtask gate --only <checks>` |
| After opening or pushing to a pull request | Monitor: `cargo xtask pr-watch <n>` |
| `FAIL` | read the digest, `gh run view --job <id> --log-failed` if more is needed, fix, push |
| `BEHIND` / `CONFLICT` | `git fetch origin && git merge origin/main`, resolve, push |
| `WAITING FOR JANN` | report it; keep the watch armed; act only on a later `CONFLICT` or `FAIL` |
| `GREEN` / `MERGED` | finish: status, clean-up |

## Hard rules — the gate

These rules are part of the gate (`docs/gate.md`). Claude works under Jann's GitHub account, so
GitHub cannot enforce them; breaking one is never acceptable, also not to unblock work.

1. Never add or remove the label `approved`. Never remove `needs-jann`.
2. Never enable auto-merge, merge, or ask anyone to merge a PR that touches a protected path
   (`docs/gate.md` §5). Those PRs wait for Jann.
3. Never change protected paths inside an implementation PR. Gate, spec, contract or doc changes go
   in their own PR. A PR that already touches protected paths may change protected paths in the fix
   waves of its own final review loop without asking Jann first; it lists every protected path it
   changes, and Jann's approval of the PR covers them. No fix ever weakens a check (rule 4).
4. Never lower a threshold, disable or skip a check, delete or weaken a test to make it pass, add
   `#[allow]`, or add `#[ignore]` / `#[expect]` without a real reason in the attribute. The same
   holds for Python: no `noqa`, `pytest.skip` or `xfail` without a written reason.
5. Never use `--no-verify`, force-push to a shared branch, or rewrite history on `main`.
6. Never claim a check passed without having run it and read its output
   (superpowers:verification-before-completion).
7. Never change an AC or a limit of a result question. If one is wrong or impossible, stop and say
   so (see "When to stop").
8. Never type a result by hand, and never change code, rewards or settings only to make a result
   look better. A bad result is reported as it is.
9. Never commit motion data, and never use a clip whose licence G8 forbids.

## Changes to the superpowers loop (they override the skills)

- **Locations.** Phase specs: `docs/specs/phases/PNN-<slug>.md` (not `docs/superpowers/specs/`).
  Plans: `docs/plans/PNN-<slug>.md` (not `docs/superpowers/plans/`).
- **Brainstorming** for a phase starts with the **state-of-the-art check** (below), then from the
  phase's entry in the umbrella spec. Its scope and ACs are fixed; the phase spec decides how.
  **Architecture is discussed with Jann** (G13): lay out the real options for how the parts talk to
  each other and hold their state (for example a direct call, a channel, an event bus, shared
  memory, files), with what each trades off and your recommendation, and let him choose. Write the
  phase spec, open the spec PR and stop until Jann approves it.
- **Plans** copy the umbrella's global constraints (G1–G13) and the phase ACs verbatim into "Global
  Constraints". Every task names the ACs its tests prove; tests carry `// AC: <id>` (Python:
  `# AC: <id>`).
- **Execution** is superpowers:subagent-driven-development.
- **Final review is a judged loop** (theos-editor decision 0005):
  1. Dispatch a fresh whole-branch reviewer (most capable model) with the review package, the phase
     spec, the umbrella constraints and ACs, the ledger's deferred and parked lines, and the list of
     all earlier findings with their resolutions and rulings.
  2. Judge every finding it reports, Critical, Important or Minor: fix it, or rule it not worth
     fixing with a `Ruling: <what> — <why> — <cost if wrong>` line in the ledger. Minor findings
     that change no behaviour and risk nothing are ruled, not fixed.
  3. If any finding is to be fixed, dispatch one fix subagent with the complete list of findings to
     fix, then go back to step 1 with a new, fresh reviewer (never a scoped re-review).
  4. Stop when a fresh reviewer reports nothing worth fixing.
  5. A reviewer may not reopen a finding that an earlier round resolved or ruled on unless it brings
     new evidence; it says so explicitly.
  6. After 5 rounds: one last fix wave and a targeted review of that fix wave, then stop. The review
     was best effort: open the PR ready for review (not as a draft) and list its open findings in
     the description. The cap is no reason to ask Jann or to label the PR.
- **Finishing** is always a PR (never a local merge). Fill the PR template completely, including
  every ruling from the ledger. Enable auto-merge only when rule 2 above allows it.
- **Model selection** as in the skill: plans and final reviews on the most capable model; task
  reviewers on a mid-tier model; implementers on the cheapest model that fits the task.

## The state-of-the-art check

Every brainstorming starts with it, before any design is proposed.

1. List the parts the phase has to build.
2. For each part, search for maintained crates, Python packages and tools, and for papers, talks
   and reference implementations of the last two years. Prefer primary sources: repositories,
   docs, licence files, papers.
3. For each candidate: what it does, licence (commercial use allowed?), maintenance (last release,
   open issues), and a quick probe on the pinned toolchain where it would be used.
4. Answer two questions per part: **are we rebuilding something that exists**, and **is what we
   plan still the state of the art**?
5. Write the result into the phase spec as a "State of the art" section with a table and sources.
   Every design choice later names the tool or crate it uses, or why custom code is needed
   (engineering directive 2).

## Commands

Available once P00 is merged.

```text
cargo xtask gate                 # every local check of docs/gate.md, same verdicts as CI
cargo xtask ac-trace --phase P02 # ACs of a phase and their tests
cargo xtask pr-watch <n>         # watch a pull request (under Monitor) until merged or closed
cargo nextest run --workspace
uv run pytest
```

## Engineering directives

These decide how something gets built, before any code is written. They bind every session and
every subagent; put them in subagent briefs.

1. **Maintainability and extendability come first.** Code is easy to read, change and extend: small
   modules with one job, shared inputs built in one place, and a new rule, metric or task is one new
   module plus one line that registers it.
2. **Use what exists before building anything.** Before writing a parser, trainer, viewer or tool,
   find out whether an existing tool or a maintained crate or package already does it, and confirm
   that with a quick probe on the pinned toolchain. Prefer, in this order: configuring a standard
   tool, a well-known crate or package, custom code. Never hand-write a parser for a format that has
   a real one. Every design and plan names, for each part, the tool or crate that does it, or says
   why custom code is needed.
3. **When fixes keep leaking, change the approach.** If reviews keep finding new variants of the
   same problem, stop patching single cases. Step back, name the class, and run the full superpowers
   loop for a new approach instead of improvising.
4. **The gate keeps code quality high; it is not a fortress.** It must reliably catch the everyday
   shortcuts (silencing a lint, skipping a test) and never flag ordinary code. Deliberate, exotic
   evasion that any diff shows is left to the reviews.
5. **Gates are enforced in code, not in prompts.** If a rule matters, it is a check.
6. **Physics settings are data.** Rapier version, step, solver settings and seeds are recorded with
   every run, result and exported policy, and compared when they are loaded.

## Code conventions

- Rust edition 2024, toolchain from `rust-toolchain.toml`. Library errors with `thiserror`;
  `anyhow` only in binaries. Logging with `tracing`. No `unwrap`/`expect` outside tests.
- Small files with one responsibility. Public items documented. Unit tests next to the code
  (`#[cfg(test)]`), behaviour tests in `tests/`, fixtures in `crates/<crate>/tests/fixtures/`.
  Synthetic fixtures say so in their file.
- Physics tests compare with tolerances, never exact floats, except determinism tests, which compare
  bit for bit on purpose.
- Python: typed (`from __future__ import annotations`, type hints on public functions), `ruff` clean,
  tests in `tests/`.
- Windows matters most: paths through `std::path` and `pathlib`, no shell assumptions, LF in files we
  write, processes stopped as whole trees. `cargo xtask gate` runs on Windows before any phase is
  claimed done.
- Long training never runs inside a session. A session prepares a run, proves it with a smoke run of
  at most 15 minutes, and writes the exact command for Jann into `docs/status.md` under "Runs for
  Jann".
- Branches, commits and PR titles follow `CONTRIBUTING.md`: Conventional Commits with the `Refs:`
  and `Phase:` footers and the Claude trailers.

## When to stop and ask Jann

Only for: an irreversible or destructive action; a security-sensitive action; anything that needs a
protected-path change outside a PR that already touches protected paths (hard rule 3); an AC or
result limit that is wrong or impossible; a collision with another session that the two sessions
cannot settle; and every architecture choice in brainstorming (G13).
Everything else is decided, recorded as `Ruling: <what> — <why> — <cost if wrong>` in the ledger,
and listed in the PR. Put open questions for Jann in `docs/status.md` under "Needs Jann".

## Language

English for code, docs, commits and PRs. README files are named README.
