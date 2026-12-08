# ab012-anchor

012 US1 (spec FR-001–FR-009, rows D1–D26): `plumb anchor` keeps the not-a-link decisions
(records apply by containment) and reports the mention changes of the write. Synthetic content
only. The fixture holds no `plumb.notlinks`: each row's test writes the row's records. Variants
are built in memory by the tests (`crates/plumb-core/tests/anchor_records.rs`,
`crates/plumb-core/tests/mention_changes_property.rs`, `crates/plumb/tests/cli_anchor_report.rs`,
`crates/plumb-related/tests/related_012.rs`).

## Base

- `notes/ferry.md` (`note-ferry`): head text (line 8); unanchored `## Crossing` (line 10)
  holding exactly four occurrences: the text `note-quay` at 12:20 (D1), the key `B2` at 12:43
  (D3), the undefined key `B9` at 13:10 (D7) and the path `` `old.md` `` at 13:50 (D8);
  anchored `## Fares` (line 15, anchor `fares`) with unanchored `### Night fares` (line 20)
  holding the text `note-quay` at 22:13 (D4, D6; source `note-ferry#fares`). These two are the
  only `note-quay` texts of `note-ferry`.
- `notes/quay.md` (`note-quay`): cites `B1` (9:12) and `B2` (9:19) in prose (D2, D12, D17); no
  reference. Lines 7 and 8 are replaced by the D15 variant ("Crossing" at 7:12 and 8:5).
- `notes/pier.md` (`note-pier`): no occurrence (D16 gives it `code: Crossing`).
- `regs/decisions.md` (`reg-dec`, the register of numbering `dec`, `B[1-9][0-9]*`): the table
  rows `B1`, `B2` under unanchored `## Log` (line 8), then `## Rules` anchored `rules`.

Every key citation outside `reg-dec` is written in prose, never in a defining shape.

## Rows

| Row | Where | Variant |
|-----|-------|---------|
| D1 | ferry.md 12:20 under `## Crossing`; anchor `Crossing` | base |
| D2 | quay.md 9:19 `B2`; anchor `reg-dec` `Log` | base |
| D3 | ferry.md 12:43 `B2`; both anchors | base |
| D4 | ferry.md 22:13 under `### Night fares`; anchor `Night fares` | base |
| D5 | ferry.md 12:20 with a record from `note-ferry#fares` | base |
| D6 | ferry.md 22:13 with a record from `note-ferry` | base |
| D7 | ferry.md 13:10 `B9` | base |
| D8 | ferry.md 13:50 `` `old.md` `` | base |
| D9–D11 | ferry.md 22:13 only | line 12 without `note-quay` |
| D12 | quay.md 9:12 `B1` (target `reg-dec@B1`) | `entries = true` |
| D13, D25 | `plumb related note-ferry#crossing` | quay.md shares rare words with `## Crossing` |
| D14 | the four occurrences of `## Crossing` | base |
| D15, D19, D24 | quay.md 7:12 and 8:5 "Crossing" | `names = [{ headings = true }]` |
| D16 | as D15, `note-pier` with `code: Crossing` | `names = ["code", { headings = true }]` |
| D17 | quay.md 9:12, 9:19 and ferry.md 12:43 | base |
| D18 | as D17 | quay.md declares `see-also reg-dec#rules` |
| D20 | `Fares`, already anchored | base |
| D21 | two `## Crossing` | a second `## Crossing` in ferry.md |
| D22 | `B1`–`B3` | `sections = ["reg-dec#log"]`, `## Pending` with `B3` |
| D23 | a malformed `plumb.notlinks` line | base |
| D26 | `<!-- plumb:see-also note-quay -->` under `## Crossing` | reference marker |

`expected/` holds the `result` of `plumb anchor --format json` for D1 (`d01.json`), D15
(`d15.json`) and D19 (`d19.json`), written by hand from the rows (no `title_name` at US1).
