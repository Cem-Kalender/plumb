# ab012-superseded-errors

012 US6 (spec FR-050–FR-052; rows S10, S12, S15, S16, S20): one directory per case, each a copy of
`../ab012-superseded` with one change. Synthetic content only. This file is not in any corpus
(each directory has its own `plumb.toml`).

| Directory | Row | Change | Expected |
|-----------|-----|--------|----------|
| `not-a-bool/` | S12 | `replaces = "yes"` (plumb.toml only) | schema error `invalid-value` at `ref_types.supersedes.replaces`, exit 3 (`expected/errors.json`) |
| `unknown-target/` | S15 | B3's marker names `reg-dec@B9` (line 12) | `ref.unknown-target` at `regs/decisions.md:12`; no node superseded, so `note-ferry`'s `requires reg-dec@B1` is no finding; exit 1 |
| `chain/` | S10 (on disk, review 012-us6-1) | `reg-dec@B4 supersedes reg-dec@B3` and `reg-dec@B5 supersedes reg-dec@B2` (rows' key cells); `note-ferry` requires `reg-dec@B1` (line 7) and `reg-dec@B2` (line 8) | `ref.superseded` at 7 with no suggestion (its only replacement B3 is itself superseded), at 8 with suggestion `reg-dec@B5` (`expected-errors.json`; the local-rule property applies it) |
| `mutual/` | S16 (on disk) | B1's row also holds `<!-- plumb:supersedes reg-dec@B3 -->` | `ref.superseded` at `notes/ferry.md:7`, no suggestion (`reg-dec@B3` is superseded by `reg-dec@B1`) |
| `hints/` | S20 | the S5 variant (`note-new` supersedes `note-old`); `note-ferry` also requires `note-olx` (line 8) | `ref.unknown-target` at line 8 with no suggestion (`note-old` would be `ref.superseded`) |
