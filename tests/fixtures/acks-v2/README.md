# acks-v2 fixtures (002 T007)

Hand-written `plumb.acks` files for format version 2 (contracts/files.md "`plumb.acks` version 2",
research R4). Fingerprints are arbitrary 32-hex strings: these files are tested on their own
(read, check, canonical write), not against a corpus.

- `v1.acks`: a canonical version 1 file; read and written back unchanged.
- `v2.acks`: a canonical version 2 file: a direct entry with a caveat, two passed-on entries for
  the same (dependent, dependency, fp) that differ only in `origin_fp` (a different key each), and
  a plain entry. Key order `dependent`, `dependency`, `fp`, `origin`, `origin_fp`, `reason`,
  `caveat`; sort by (dependent, dependency, fp, origin, origin_fp), absent origin first.
- `v2-shuffled.acks`: the same entries unsorted, one with its keys in another order →
  `acks.not-canonical` at line 2; the canonical write is `v2.acks`.
- `header2-without-new-keys.acks`: header 2 but no entry uses a new key → `acks.not-canonical`
  at line 1 (the header must be 1); the canonical write is `v1.acks`.
- `v1-plus-caveat.expected.acks`: `v1.acks` after giving the `proc-b` entry a caveat; the
  header becomes 2.
- `v1-header-new-key.acks`: header 1 with entries using `caveat` (line 2) and `origin` (line 4) →
  `acks.malformed` on those lines; line 3 is a valid entry.
- `malformed.acks`: header 2; line 2 valid; lines 3–10 each break one v2 rule; line 11 is an
  unsupported header (3) → `acks.malformed` on lines 3–11.
- `conflict-caveat.acks`: lines 2 and 3 share a key and differ only in the caveat →
  `acks.conflict`; lines 4 and 5 share (dependent, dependency, fp) but differ in `origin`, so they
  are different keys and do not conflict.

Expected results are written by hand in `crates/plumb-core/tests/acks_v2.rs`.
