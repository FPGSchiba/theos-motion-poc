# 0003 · Every brainstorming starts with a state-of-the-art check

## Status

proposed · 2026-12-23 · accepted when Jann merges the setup PR.

## Decision

Before any design, a phase's brainstorming lists the parts it must build and checks each against
maintained crates, packages and tools and against papers, talks and reference implementations of the
last two years: licence, maintenance and a probe on the pinned toolchain. It answers whether we are
rebuilding something that exists and whether the plan is still the state of the art, and writes a
"State of the art" section with sources into the phase spec.

## Why

The field moves fast (training that took hours in 2025 took minutes in late 2026). Rebuilding a
maintained tool costs more than learning it, and an outdated plan can waste a whole phase.

## Consequences

`CLAUDE.md` ("The state-of-the-art check"), the `motion-phase` skill, and the phase spec template.
