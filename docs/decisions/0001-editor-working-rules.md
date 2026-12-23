# 0001 · The working rules of theos-editor

## Status

proposed · 2026-12-23 · accepted when Jann merges the setup PR.

## Decision

This repo works under the rules of theos-editor, which work well there: phases of an umbrella spec,
each with a spec PR that waits for Jann and an implementation PR; superpowers for every step; one
worktree per phase; the hard rules of the gate; the judged final review loop of theos-editor's
decision 0005 (fresh reviewer per round, fix or rule every finding, stop when nothing is worth
fixing, at most 5 rounds plus one last fix wave and a targeted review); the engineering directives;
Conventional Commits; and the PR watch.

Changes for a PoC: the gate has no coverage, no releases, no slow-test sharding and no UI checks, and
gains a `python` job and a `data-licences` check. Acceptance criteria are tested in CI; result
questions are measured by commands and may come out badly without failing a phase. Architecture is
not fixed in the umbrella: each phase's brainstorming decides it with Jann.

## Why

The setup works well in theos-editor and theos-loom. A PoC needs the same quality of code, but not
the release and coverage machinery, which costs the most CI time.

## Options considered

- The full gate of theos-editor, coverage included.
- Loom's three-session loop (refine, implement, review in separate sessions).

## Consequences

`CLAUDE.md`, `CONTRIBUTING.md`, `docs/gate.md` and the `motion-phase` skill say so. P00 ports the
trimmed gate from theos-editor's xtask.
