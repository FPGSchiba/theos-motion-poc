# 0017 · One report in the results format, and a strict answer

## Status

proposed · 2026-12-27 · Jann chose the place of the report, how his preference is recorded, the rule
of the headline and the crate in the brainstorming of P11; accepted when Jann merges the P11 spec PR.

## Decision

- **The report is a results file.** `motion compare` writes `docs/results/comparison.json` in the
  format of `docs/contracts/results.md`; the limit and the verdict of a measure are conditions of its
  value. `docs/results/answer.md` is generated from that file alone.
- **The answer is strict.** It is "yes" only when R2 and R3 pass every limit of the umbrella, "not
  yet" as soon as one fails, and "open" while nothing failed and something is not measured. Below it
  stand the parts of the PoC's question, each with its measures.
- **Jann's preference is a result like the others.** `motion compare look` shows him the ten pairs,
  asks, and writes `docs/results/look.json`. Only he makes the committed file.
- **The rules are in one crate, `motion-compare`,** as a table with one entry per measure, whose names
  and limits are the words of the umbrella.

## Why

The gate already checks results files, so nothing protected has to change for a PoC that is thrown
away. The umbrella says of R3 "All must hold", and the rule was written when the numbers were known:
any softer rule would have been made to fit them.

## Options considered

- A report format of its own, or only a Markdown page.
- A flag for the preference, or a comparison with hidden sides.
- An answer with "partly" as a third step.
- All of it inside `motion-cli`.

## Consequences

- P12 adds its measures of R4 to the table and runs `motion compare` again.
- `motion compare` replaces its own two files, which no other command of `motion` does.
- A verdict is text inside `conditions`, which the contract allows and does not check.
