# 0004 · The gate is a trimmed copy of theos-editor's xtask

## Status

proposed · 2026-12-23 · chosen by Jann in the brainstorming of P00; accepted when Jann merges the
P00 spec PR.

## Decision

P00 copies theos-editor's xtask at commit `857780e` and deletes what `docs/gate.md` does not list:
coverage, slow tests and shards, releases, UI, engine and generator checks. What stays keeps the
editor's structure and tests. The `platforms` workflow and the workflow tests are written new and
small. `python` and `data-licences` are new checks.

There is one Python project, at the repo root, on Python 3.14.

## Why

The editor's gate is in use there, and many edge cases are already found and fixed. Keeping its
structure makes later fixes easy to carry over. The two rewritten parts serve mostly jobs that this
repo does not have.

## Options considered

- Copy, but make `lints` scan the sources without cargo: up to about 1,900 fewer lines, but new code
  in the check that guards against shortcuts.
- Rewrite small, about 3,000 lines: easier to read, but it meets the same edge cases again.

## Consequences

About 11,000 lines of xtask code (estimate), more than a PoC would write for itself. Fixes from the
editor are carried over by hand. Every phase that uses Python adds to the root `pyproject.toml`.
