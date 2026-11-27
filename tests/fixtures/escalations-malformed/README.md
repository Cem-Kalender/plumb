# escalations-malformed fixture (002 T008)

`malformed.escalations`: lines 1 (header), 2 (a pair) and 12 (a finding) are valid; every other
line breaks one rule of contracts/files.md and is `escalations.malformed` (the entry is ignored,
the input is incomplete, exit 5):

| Line | Problem |
|------|---------|
| 3 | not JSON |
| 4 | `origin` without `origin_fp` |
| 5 | question empty after trimming |
| 6 | `fp` not 32 hex characters |
| 7 | unknown key `reason` in a pair entry |
| 8 | finding without `value` |
| 9 | unknown finding rule code |
| 10 | finding path not corpus-relative |
| 11 | unsupported header version 2 |
| 13 | pair entry without `question` |
| 14 | `origin_fp` not 32 hex characters |
| 15 | `dependent` not an address |
| 16 | unknown top-level key `x` in a finding entry |
| 17 | finding entry with an empty question |

The valid lines are canonical, so there is no `escalations.not-canonical`. Normalizing is refused
with code `malformed`. Expected messages are written by hand in
`crates/plumb-core/tests/escalations_file.rs`.
