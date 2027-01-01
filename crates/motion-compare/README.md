# motion-compare

The rules that turn the results files of R1 to R4 into verdicts (phases P11 and P12). The crate
reads no file and runs no simulation: its caller loads the results and the recordings and hands them
over as `Source`s and `Recording`s.

| Module | Job |
|---|---|
| [`inputs`](src/inputs.rs) | the results files, and what must agree between them: question, physics settings, the R1 that R3 was measured against |
| [`find`](src/find.rs) | finds one value by its name and some of its conditions; none or several are an error |
| [`recordings`](src/recordings.rs) | whether the two recordings of a fixed scene belong to the results and to each other; three values are measured again |
| [`recordings/values`](src/recordings/values.rs) | the values that are measured again, and how near they must be |
| [`look`](src/look.rs) | the values of `look.json`, what was said about the ten scenes, and how they are read back |
| [`report`](src/report.rs) | the values of `comparison.json`: judged rows, measures passed, the answer, the scene values and the files, from `judge` and the results |
| [`answer`](src/answer.rs) | the text of `answer.md` from the report alone: title, question, headline, and the order of the page |
| [`answer/rows`](src/answer/rows.rs) | how each judged value is written: unit, decimals, and its limit in words and numbers |
| [`answer/parts`](src/answer/parts.rs) | the parts of the question with their answers |
| [`answer/tables`](src/answer/tables.rs) | the ten scenes, and the files that the numbers come from |
| [`answer/numbers`](src/answer/numbers.rs) | rounding; a value never looks like a limit that it is not |
| [`answer/markdown`](src/answer/markdown.rs) | escaped texts and tables |
| [`measures`](src/measures.rs) | the table of measures with their limits, the verdicts, and `judge` |
| [`measures/read`](src/measures/read.rs) | where the values of each measure are |
| [`measures/rules`](src/measures/rules.rs) | the limits as numbers |
| [`error`](src/error.rs) | why files are refused; every message names the file and the value or key |

**R4 is optional.** `Inputs::with_r4` adds its file. Without it the report has nothing of R4, and the page
says that it was not measured. With it the page has the three measures of R4 and says below them: R4 does
not count for the answer, which rests on R2 and R3 (decision 0017). It also says at how much of its
limits the helper was, since the level of the checkpoint is not fixed. A file whose policy had another
number of strikes than 100 is refused, since the limits are for 100. A broken episode is not: a strike
that breaks before it is due is a miss in the file, and one that breaks later can be on target but is
never on time.

**To add a measure,** add an entry to `TABLE` with the words of the umbrella spec, §4, a function in
`read` that finds its values, and one in `rules` that judges the number, tested at its limit. Say in
`SHAPES` of `answer/rows` how the page writes it. The tests look up every name and limit in the
umbrella, and hold the limits of the page against the rules, so a limit cannot drift in the code.
