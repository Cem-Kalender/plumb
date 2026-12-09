# ab012-paths

012 US4 (spec FR-030–FR-034, rows PA1–PA23): a path names the file the released ranking
chooses (006's directory-first rule, 007's `path_roots`, 008's ranking and self tie, all
unchanged); when other readings of the written path name other corpus files, the mention lists
them in `other_candidates`, and only a mention marker changes the choice. A marker selects a
candidate or a suffix match (a corpus file with a usable ID whose path ends with the written
path); a plumb marker after a table row's last cell belongs to the row; a mention marker naming a
file no path of its block can name is listed as `not-a-candidate`. Synthetic content only. This
file is excluded by `plumb.toml`; `README.md` is `doc-root`'s file, in the corpus.

`expected/mentions.json`: the `result` of `plumb --format json mentions` on the base, written by
hand.

## Files and IDs

| File | ID |
|------|----|
| `CLAUDE.md` | `agent-root` |
| `svc/CLAUDE.md` | `agent-svc` |
| `svc/guide.md` | `svc-guide` |
| `README.md` | `doc-root` |
| `deploy/README.md` | `dep-readme` (section `steps`) |
| `deploy/runbook.md` | `dep-runbook` |
| `docs/ops.md` | `doc-ops` |
| `notes/ferry.md` | `note-ferry` |

## Base

Positions are `line:column` of the path's first character.

| Row | Where | Written | Outcome (0.1.10) |
|-----|-------|---------|------------------|
| PA1 | `svc/guide.md` 8:14 | `` `CLAUDE.md` `` | `unlinked` mention of `agent-svc`, `other_candidates` [`CLAUDE.md` `agent-root`] |
| PA2 | `svc/guide.md` 10:30 | `` `/CLAUDE.md` `` | mention of `agent-root`, no `other_candidates` |
| PA3 | `svc/guide.md` 12:27 | `` `./CLAUDE.md` `` | mention of `agent-svc`, no `other_candidates` |
| PA4 | `svc/guide.md` 14:17 | `[rules](CLAUDE.md)` | mention of `agent-svc`, `other_candidates` [`CLAUDE.md`] |
| PA7 | `svc/CLAUDE.md` 8:28 | `` `CLAUDE.md` `` | ambiguous path (self tie) |
| PA10 | `docs/ops.md` 10:4 | `` \| `README.md` \| deploy notes \| <!-- plumb:mention dep-readme --> `` | `marked` mention of `dep-readme` (suffix match) |
| PA13 | `docs/ops.md` 14 | `\| x \| y \| <!-- plumb:see-also note-ferry -->` | finding `marker.misplaced` |
| PA15 | `docs/ops.md` 16:29 | `` `runbook.md` `` with `<!-- plumb:mention dep-runbook -->` | `marked` mention of `dep-runbook` |
| PA19 | `docs/ops.md` 18 | `<!-- plumb:mention note-ferry -->` in a paragraph without path or mention | `covers-nothing`, only with `--all` |

## Variants (built by the tests)

| Row | Change |
|-----|--------|
| PA5 | `path_roots = [{ dir = "svc", … }]`; `svc/a/guide.md` (`svc-a-guide`) with `[x](docs/x.md)`, `svc/docs/x.md` (`svc-docs-x`), `docs/x.md` (`doc-x`) |
| PA6 | PA5 without `docs/x.md`; `` `docs/x.md` `` in `svc/a/guide.md` |
| PA8 | `svc/svc/guide.md` (`svc-svc-guide`) added; `` `svc/guide.md` `` in `svc/guide.md`; then a marker naming `svc-guide` in its paragraph |
| PA9 | PA1's paragraph with `<!-- plumb:mention agent-root -->` |
| PA11 | PA10's marker inside the row's last cell |
| PA12 | PA10's marker naming `note-ferry` |
| PA14 | a numbering `log` (`B[1-9]`, `registers = ["reg-log"]`, `forms = ["table-row"]`, `entries = true`), `regs/log.md` (`reg-log`, type `regulation`, `id_prefix = "reg"`) with `\| B1 \| text \| <!-- plumb:see-also note-ferry -->` |
| PA16 | PA1's paragraph with markers naming `agent-root` and `agent-svc` |
| PA17 | `[mentions] unresolved_paths = "finding"` |
| PA18 | PA10's marker naming `dep-readme#steps` |
| PA20 | PA12; post-edit hook for `docs/ops.md` |
| PA21 | the base; post-edit hook for `svc/guide.md` |
| PA22 | `docs/ops.md` with PA10's row as its only path (the `runbook.md` paragraph removed); `plumb related doc-ops` |
| PA23 | `deploy/CLAUDE.md` (`dep-agent`) added; PA1's paragraph with markers naming `agent-root` (a candidate) and `dep-agent` (a suffix match only): the candidate's marker selects |
