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
- `fetch::fetch_clips(&FetchPaths)`: the run behind `motion fetch-clips`. Each clip is computed in
  memory first; then the BVH, the clip and `data/LICENSES.md` are written through `.part` files, the
  table last. A failed clip changes nothing, and the next run heals one that was killed.
- `download`: HTTPS only, at most 100 MB, the SHA-256 compared before a zip is opened. The tests use
  plain HTTP with a server on the same machine; that switch exists under `#[cfg(test)]` only.
- A row of the table has the hash of the BVH, not of the zip it came from. To get a new zip from an
  address that did not change, change `sha256` in the list and delete the stored BVH.

All test files are synthetic and written inline. `tests/real.rs` is the exception: it derives the joint
map again from the real ACCAD files and measures the heading of the punch. It is ignored and run by
hand, with `ACCAD_MALE2` set to the folder of the files.
