# ab012-keys

012 US3 (spec FR-020–FR-025, rows K1–K25): in a document that is a register of no numbering, a
key written in a defining shape (a top-level non-header table row, a top-level list item's first
text, a heading of level 2–6) is the document's own label, and no occurrence of it in that
document is a citation; an explicit `binds` wins. `plumb mentions` lists such labels in
`local_keys`. Synthetic content only. Numbering `dec` (`B[1-9][0-9]*`, register `reg-dec`
defining `B1`–`B3` in table rows), numbering `opt` (`O[1-9]`, register `note-opts`). This README
is excluded by `plumb.toml`.

`expected/mentions.json`: the `result` of `plumb --format json mentions` on the base, written by
hand.

## Base

| Row | Where |
|-----|-------|
| K1 | `note-plan`: "- B1. Gather data" (plan.md:8:3) and "after B1 we merge" (plan.md:11:31): local, 2 occurrences |
| K2 | `note-plan`: "see B2" (plan.md:13:20): a key mention of `reg-dec` |
| K3 | `note-log`: `## B2 — Session two` (log.md:8) and "B2 closed" (log.md:10:1): local, 2 occurrences |
| K4 | `note-options`: row `\| B3 \| option C \|` (options.md:10) under the header `\| Option \| Summary \|` |
| K7 | `note-options`: "- **B1.** Gather the options" (options.md:12) |
| K9 | `reg-dec` defines `B1`–`B3` (decisions.md:10–12) and cites `B2` in prose (decisions.md:14:1, its own key: nothing reported) |
| K10 | `note-opts`, a register of `opt` (defines `O1`, opts.md:8), has "- B1. Gather data before choosing" (opts.md:9:3): a key mention of `reg-dec` |
| K15 | `note-other`: "Decision B1" (other.md:8:10): a key mention of `reg-dec` |
| K22 | `note-trace`: header `\| Decision \| Status \|`, rows `\| B1 \| done \|` (trace.md:10) and `\| B2 \| open \|` (trace.md:11) |
| K24 | `note-plan` as K1 and K2 |

## Variants (built by the tests)

`notes/plan.md` without K1's "- B1. Gather data" item, holding the row's block instead:

| Row | Block |
|-----|-------|
| K5 | the header row `\| B1 \| B2 \|` (and its delimiter row) |
| K6 | "- Steps" with the nested item "  - B1. sub-step" |
| K8 | the paragraph "B1 is done." |
| K14 | "- b1. Gather data", with `case = "ignore"` on `dec` |
| K17 | "- B12. Gather data" (the prose "after B1 we merge" stays) |

Changes to the base:

| Row | Change |
|-----|--------|
| K11 | `binds = ["doc:note-plan"]` on `dec` |
| K12 | "- B9. Extra" added to `note-plan`; `undefined = "finding"` on `dec` |
| K13 | `regs/more.md` (`reg-more`) defines `B1` too, `registers = ["reg-dec", "reg-more"]`, `ambiguous = "finding"` on `dec`; for the `ambiguous_keys` check also without the `B1` citations of `note-other` and `note-opts` |
| K16 | `scope = ["regs/**"]` on `dec` |
| K18, K19, K21 | the base |
| K20 | "Also `B1`." added to `note-plan`; `code_spans = true` in `[mentions]` |
| K22 | `binds = ["doc:note-trace"]` on `dec` |
| K23 | `note-plan` without "When in doubt, see B2." |
| K25 | "Also B3." (plan.md:15:6) and an anchored `## Later` section (`#later`) holding "- B3. Bound step" (plan.md:20:3) appended to `note-plan`; `binds = ["doc:note-plan#later"]` on `dec`: `B3` is no local label (its only defining block is bound), both `B3` are key mentions of `reg-dec` |
