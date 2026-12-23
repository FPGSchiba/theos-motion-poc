# 0002 · Parallel sessions settle collisions between themselves

## Status

proposed · 2026-12-23 · accepted when Jann merges the setup PR.

## Decision

The phases are cut so that most of them run in parallel (umbrella §3): a contracts phase (P01) fixes
the shared formats, and the six phases of wave 1 build against them. Every active session records
in `docs/status.md` what it owns and uses. Before changing something another active session owns or
relies on, a session contacts that session through Claude Code's session messaging, and the two
agree on one solution, recorded as a ruling in both ledgers. Contract changes get their own `docs/`
PR, which waits for Jann. A collision the sessions cannot settle goes to "Needs Jann".

## Why

Jann wants most of the PoC built in parallel. Claude Code sessions can message each other, so a
collision is cheapest to settle where both sides know the details.

## Options considered

- A strict order of phases, with no parallel work.
- Parallel work with every collision going to Jann.

## Consequences

`CLAUDE.md` ("Parallel sessions"), the `motion-phase` skill and `docs/status.md` ("Active sessions").
