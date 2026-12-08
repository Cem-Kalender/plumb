# followups-terms

011 US3 (spec FR-020–FR-024): common terms. Synthetic content only (an invented river and
book-keeping domain). N = 9 documents with usable IDs: four definitions, five rules.

| Row | Term | Where | Expected |
|-----|------|-------|----------|
| T1, T5 | `Batch` (`def-batch`) | open in `rules/alder.md`, `birch.md`, `cedar.md`, `damson.md` (twice): D = 4, M = 5; linked in `rules/elm.md` | common (16 > 9) |
| T1, T5 | `Ledger` (`def-ledger`) | open in `definitions/sluice.md`, `rules/alder.md` (twice), `birch.md`, `cedar.md` (twice): D = 4, M = 6 | common; equal D, so listed after `Batch` (T5) |
| T2 | `Sluice` (`def-sluice`) | open in `rules/alder.md`, `birch.md`, `elm.md`: D = 3 | not common (9 = 9) |
| T3 | `Weir` (`def-weir`) | dismissed in `rules/alder.md`, `birch.md`, `cedar.md`, `damson.md` (`plumb.notlinks`), linked in `rules/elm.md` | not common (no open mention) |
| T14 | `Batch` | `rules/elm.md` declares `uses-term` to `def-batch` (and `def-weir`) | the reference stays valid when `Batch` is quiet (T19's variant) |

`expected/mentions.json` is the `result` of `plumb --format json mentions`, written by hand. Row
T19's variant (`[mentions] quiet_terms = ["Batch"]`) is made on a temporary copy by
`crates/plumb/tests/cli_common_terms.rs`.
