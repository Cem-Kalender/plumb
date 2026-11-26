# acks-union-merge fixtures (T074)

`plumb.acks` files as a union merge (`merge=union`) can leave them, each in a small clean corpus.
`expected.json` (hand-written) lists the validation findings and what `plumb ack --normalize`
does; `expected-normalized.acks` is the canonical file it must write.

- `unsorted`: entries out of order → `acks.not-canonical` at the first line that differs from the
  canonical form (line 2); normalize sorts.
- `duplicate`: an exact duplicate line → `acks.not-canonical` at line 4; normalize removes it.
- `header-misplaced`: the header is not the first line → `acks.not-canonical` at line 1.
- `conflict`: two entries with the same (dependent, dependency, fp) and different reasons →
  `acks.conflict` at the first, `related` the second; normalize refuses (contracts/lock-format.md:
  delete one line by hand). The entries still count as an acknowledgement.
- `malformed`: an unterminated JSON line, an `fp` that is not 32 hex characters, and an empty
  reason → one `acks.malformed` each; the entries are ignored and the input is incomplete
  (exit 5); normalize refuses (fix by hand). The remaining lines are canonical, so no
  `acks.not-canonical`.
