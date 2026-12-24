# 0005 · Two sessions per phase

## Status

proposed · 2026-12-24 · accepted when Jann merges this PR.

## Decision

Every phase takes two Claude Code sessions. The refinement session runs the state-of-the-art check
and the brainstorming with Jann and ends with the merged phase spec. The build session writes the
plan, builds it with subagents, runs the final review loop and ends with the merged build PR. The
review has no session of its own.

## Why

Refinement needs Jann; the build runs on its own, as P00 showed: plan, build and review ran in one
session while Jann was away. A fresh subagent per review round already gives a view that is not the
builder's, and the build session holds the ledger and the rulings that the reviews need. The break
after the spec keeps the brainstorming out of the build's context.

## Options considered

- Three sessions (refine, implement, review), as in theos-loom: one more handover for Jann to start,
  and the reviewer has to rebuild the context.
- One session for everything: the build would carry the whole brainstorming in its context, and the
  session would sit idle until the spec is approved.

## Consequences

The `motion-phase` skill and `CLAUDE.md` ("How work is done") say so. The phase spec has to hold
everything the build needs.
