# motion-compare

The rules that turn the results files of R1 to R3 into verdicts (phase P11). The crate reads no file
and runs no simulation: its caller loads the results and the recordings and hands them over as
`Source`s and `Recording`s.

| Module | Job |
|---|---|
| [`inputs`](src/inputs.rs) | the results files, and what must agree between them: question, physics settings, the R1 that R3 was measured against |
| [`find`](src/find.rs) | finds one value by its name and some of its conditions; none or several are an error |
| [`recordings`](src/recordings.rs) | whether the two recordings of a fixed scene belong to the results and to each other; three values are measured again |
| [`recordings/values`](src/recordings/values.rs) | the values that are measured again, and how near they must be |
| [`look`](src/look.rs) | the values of `look.json`, what was said about the ten scenes, and how they are read back |
| [`report`](src/report.rs) | the values of `comparison.json`: judged rows, measures passed, the answer, the scene values and the files, from `judge` and the results |
| [`measures`](src/measures.rs) | the table of measures with their limits, the verdicts, and `judge` |
| [`measures/read`](src/measures/read.rs) | where the values of each measure are |
| [`measures/rules`](src/measures/rules.rs) | the limits as numbers |
| [`error`](src/error.rs) | why files are refused; every message names the file and the value or key |

**To add a measure,** add an entry to `TABLE` with the words of the umbrella spec, §4, a function in
`read` that finds its values, and one in `rules` that judges the number, tested at its limit. The
tests look up every name and limit in the umbrella, so a limit cannot drift in the code.
