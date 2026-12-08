# semantic-related

010 US3 (`plumb related`, spec rows R1–R28) and US4 (`plumb sections`, rows X1–X10). Synthetic content only. `expected/related.json`
(per subject) and `expected/related-all.json` (`--all`) are written by hand from these files.
`## Document history` / `Reviewed yearly by records office.` is the same segment in 17 of the 40
documents with an ID (boilerplate).

| Row | Where |
|---|---|
| R1 | `procedures/archive.md` (proc-archive) and `policies/retention.md#retention-periods`: tape, cold, storage, every |
| R2 | `notes/ledger.md` shares only `barcode` with proc-archive |
| R3 | `notes/links.md`: frontmatter references only; it and `procedures/vault.md` both cite `reg-vault-act` |
| R4 | `notes/alpha.md` and `notes/beta.md`: both anchor a heading `retention`, nothing else in common |
| R5 | proc-archive `implements` policy-backup (`policies/backup.md`) |
| R6 | `policies/disposal.md#shredding` refers to proc-archive (`see-also`) |
| R7 | `plumb.notlinks`: `policy-media` / `proc-archive`, `related`, written in that (reverse) order |
| R8 | the `## Document history` segment of 17 documents |
| R9 | `notes/gamma.md` and `notes/delta.md`: the same `## Contact` segment, nothing else in common |
| R10 | `notes/brief.md` `## Pallet`: three words, two shared with proc-archive |
| R11 | `notes/pruefung.md` and `notes/revision.md`: `Prüfung`/`PRÜFUNG`, `Bänder`/`BÄNDER` |
| R12 | `notes/cjk-a.md` and `notes/cjk-b.md`: CJK runs without spaces |
| R13 | `policies/retention.md` `## Offsite copies` (unanchored, line 14) |
| R14 | `policies/retention.md` two `## Exceptions` (lines 18, 22); `notes/hold.md` lists the first |
| R15 | subject `policy-retention#retention-periods` |
| R16 | `notes/invoices.md` names `rule-payment-terms` |
| R17 | `notes/invoices.md` and `notes/dunning.md` cite key `E4` (defined in `policies/exceptions.md`) |
| R18 | `late-fee` in `notes/invoices.md`, `late fee` in `notes/dunning.md` |
| R19 | `notes/code.md`: `zebrafish walrus` in a code span, fenced code, frontmatter and a marker only; `notes/walrus.md` has them as prose |
| R20 | `policies/retention.md` line 7: `[cold storage](archive.md)` |
| R21 | `checklists/onboarding.md` (no `implements`) and `standards/security.md`, `standards/crypto.md`; the `min = 1` constraint |
| R22 | `notes/empty.md`: frontmatter only |
| R23 | proc-vault lists `notes/links.md` (neighbourhood #1) and `notes/vault-log.md` (lexical #1) with equal scores |
| R24 | `notes/scratch.md`: no frontmatter, no ID |
| R25 | the whole fixture, 1 and 8 threads, shuffled listing |
| R26 | proc-archive ↔ policy-retention; note-invoices ↔ note-dunning (equal both ways) |
| R27 | proc-archive with policy-backup, policy-disposal (linked) and policy-media (not related) |
| R28 | CLI only (`related <subject> --all`, `related`) |
| R29 | `checklists/access.md` (chk-access) implements `standards/crypto.md`: its `min = 1` is met, so `standards/security.md` gets no schema evidence from it |
| R30 | `notes/archiv.md` `## Übersicht` (unanchored, line 9, no ASCII name) shares `kranich`, `schleuse` with `notes/kranich.md` |
| R31 | `notes/sluice.md` cites the entry `note-decisions@D1` (numbering `dec`, `entries = true`), a row of the anchored `## Log` of `notes/decisions.md`; both share `lamprey`, `weir`, `gates` |
| R32 | `notes/sluice.md` also shares `decision register` with the head of `notes/decisions.md`; `notes/canal.md#locks` refers to `note-barge` (`see-also`); the head of `notes/canal.md`, `#locks` and `#moorings` all share `towpath`, `mooring` with `notes/barge.md` |
| R33 | `--all`: the pair `notes/barge.md` / `notes/canal.md` (a section-level link, words shared by `#moorings` too) |
| R34 | not in this fixture (no word here has df² > N): nine one-segment notes built in `crates/plumb-related/tests/related.rs` |
| (FR-033 evidence) | `notes/ferry.md` cites `D3`, an entry of `note-decisions#log` in its unanchored `### Pending` (line 17) |

011 US1 (rows R1–R13, `related` leaves textual traces to `plumb mentions`) builds its corpora in
`crates/plumb-related/tests/related_mentions.rs`. In this fixture the four unlinked mentions
(`notes/invoices.md`: `rule-payment-terms` and `E4`; `notes/dunning.md`: `E4`; `notes/ferry.md`:
`D3`) now exclude their pairs (`excluded.mentioned`), so R16 and the FR-033 evidence row assert
exclusion instead of a `mention` family.

US4 (`plumb sections`; `notes/quay.md` and `notes/wharf.md` were added for X5, X7 and X8):

| Row | Where |
|---|---|
| X1 | `policies/retention.md` `## Retention periods` (anchored `retention-periods`, line 9) |
| X2 | `policies/retention.md` `## Offsite copies` (unanchored, line 14) |
| X3 | `policies/retention.md` two `## Exceptions` (lines 18, 22) |
| X4 | `policies/retention.md` lines 1–8: the text before the first heading |
| X5 | `notes/quay.md` `### Old berths` (unanchored, line 14) below the anchored `## Archive` |
| X6 | `notes/scratch.md`: no frontmatter, no ID |
| X7 | `notes/quay.md` `## Sources` (anchored, line 18): only a table of two links to `notes/wharf.md`, and two `see-also` markers |
| X8 | `notes/quay.md` `## Inside item`, a heading inside a list item of `## Tasks` (line 28) |
| X9 | CLI and library: an argument naming nothing |
| X10 | MCP `sections` and the CLI |
