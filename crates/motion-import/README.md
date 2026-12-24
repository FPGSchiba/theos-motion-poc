# motion-import

Turns motion files into clips of the P01 format (phase P03).

- `bvh::import(bytes, &ImportOptions)`: a BVH file becomes a raw clip (no `body`). The parser is
  `baozi-format-bvh` in strict mode. Euler angles become quaternions here, in the channel order of
  the file, with `libm` sines and cosines, so the clip is the same on every machine.
- Root position channels replace the root's `OFFSET` (ACCAD repeats the place in both). A bone that
  is not the root may have position channels only while they stay at 0 or at its `OFFSET`.
- End sites are not bones. The rate is `1 / frame time`, rounded to a whole number within 0.1 %.
- Every error of a malformed file names its line (counted from 1; LF, CRLF and a bare CR end a
  line; a BOM is skipped). Where the parser gives only a byte range, the line is counted from it.

All test files are synthetic and written inline.
