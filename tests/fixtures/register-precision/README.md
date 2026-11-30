# Register precision fixture (007 Phase 1, T001–T003)

Synthetic corpus for spec 007 (declared definition forms and sections, emphasis-line
definitions, path roots). Every name and sentence is invented. `README.md`, `variants/` and
`expected/` are not corpus files (the schemas, the example schema extended by the types
`register`, `doc`, `policy` and `billing` and the keys below, exclude `README.md`; the other two
hold no Markdown). Tests copy the corpus to a temporary directory and put the chosen
schema in place as `plumb.toml`.

Document IDs follow plumb's `<id_prefix>-<slug>` rule, so the root register is `decisions-log`
(the spec's examples call it `decisions`, which is not a valid ID) and its definition section is
`decisions-log#adr-log`.

## Schemas

| File | `adr` (`ADR-[1-9][0-9]*`, register `decisions-log`) | `rfc` (`RFC-[1-9][0-9]*`, register `billing-decisions`) | `path_roots` |
|------|------|------|------|
| `plumb.toml` | `forms = ["table-row"]`, `sections = ["decisions-log#adr-log"]` | `forms = ["emphasis-line"]`, `entries = true` | `services/billing` |
| `variants/none.toml` | default (0.1.2 behaviour) | default | none |
| `variants/us1.toml` | as `plumb.toml` | default | none |
| `variants/us2.toml` | not declared | as `plumb.toml` | none |
| `variants/us3.toml` | not declared | not declared | `services/billing` |

Both numberings have the whole corpus as scope and advisory undefined citations.
`none.toml` is accepted by plumb 0.1.2; the other schemas use 007 keys.

## Planted items

`docs/decisions.md` (ID `decisions-log`, type `register`):

- lines 10–11: `## Log` with `<!-- plumb:anchor adr-log -->`; line 13 header row `| Key | …`;
  lines 15–44 the rows `ADR-1` … `ADR-30` (row `ADR-n` on line 14 + n).
- lines 46–54: `## Open questions` (no anchor); rows at lines 50–54 start with `ADR-3 (scope of
  …)`, `ADR-5 (…)`, `ADR-8 (…)`, `ADR-12 (…)`, `ADR-21 (…)`. With `none.toml` each row defines
  its key a second time: `numbering.duplicate` at 17/50, 19/51, 22/52, 26/53, 35/54 (10
  findings, `expected/duplicates-0.1.2.json`), so `plumb lock` refuses. With `us1.toml` or
  `plumb.toml` they are citations of the register's own definitions (no output, no finding).
- lines 56–59: `## Related reading` (no anchor), a list whose first item (line 58) starts with
  `ADR-40`, which no table row defines. With `none.toml` the item defines `ADR-40` (owner: the
  file); with `forms = ["table-row"]` and `sections` it is an undefined citation, and so are the
  policy citations of `ADR-40`.

`policies/*.md` (type `policy`): citations of defined `ADR-` keys (none of them an
open-question key), `ADR-40` in `retention.md:9`, `archive.md:9` and `payments.md:9`, and the
planted dangling keys `ADR-31` (`retention.md:9`), `ADR-77` (`archive.md:9`) and `ADR-500`
(`access.md:8`). `retention.md:10` writes `docs/decisions.md` (outside every path root).

`services/billing/` is a sub-project with its own `CLAUDE.md` (ID `agent-billing`) and its own
`docs/decisions.md`, `docs/overview.md`, `docs/glossary.md`, `docs/runbook.md` and
`policies/retention.md`, all of which also exist at the corpus root (other IDs), and
`docs/tariffs.md`, which exists only in the sub-project. The corpus root has
`docs/policies.md`, which the sub-project has not.

`services/billing/docs/decisions.md` (ID `billing-decisions`, type `billing`): `## Decision log`
with `<!-- plumb:anchor rfc-log -->` (lines 10–11), then `RFC-1` … `RFC-40`, each a paragraph that
starts with an emphasized line (`*RFC-n · accepted*`; `**RFC-7** · superseded` at 39,
`_RFC-9 · accepted_` at 47, `***RFC-15 · accepted***` at 65). Variations inside the entries:

| Key | Line | Variation |
|-----|------|-----------|
| `RFC-3` | 19 | emphasized line alone, the text in a second paragraph (21) |
| `RFC-4` | 23 | a second paragraph (26) |
| `RFC-6` | 31 | a table whose rows define nothing (34–37) |
| `RFC-8` | 42 | a thematic break (45) |
| `RFC-16` | 68 | the emphasized line ends in a backslash hard break |
| `RFC-20` | 80 | followed by the level-3 heading `### Rollout notes` (83), which ends the entry; lines 83–85 belong to no entry |
| `RFC-31` | 117 | a second paragraph (120) |
| `RFC-40` | 146 | the last entry, ending at the end of the document (147) |

Every other entry is the emphasized line plus one text line in the same paragraph. No other
`RFC-` token occurs in the register. Without `emphasis-line` (`none.toml`, `us1.toml`) each of
the 40 lines is an undefined citation of the register (source `billing-decisions#rfc-log`), and
so is every guide citation.

Guides `services/billing/docs/guide/*.md` (no anchors, so every mention's source is the file):

- `RFC-` citations of defined keys on lines 8–9 of each guide, and the planted dangling keys
  `RFC-41` (`invoicing.md:9`), `RFC-90` (`refunds.md:9`) and `RFC-404` (`dunning.md:9`).
- Paths written relative to `services/billing` (13 mentions; 11 of them name a file that also
  exists at the corpus root): `invoicing.md` 13, 14, 20 (two links, one with the fragment
  `#rfc-log`); `refunds.md` 13–16; `dunning.md` 13, 14, 15 (reference-style link); `exports.md`
  15, 16 (table cells). `docs/tariffs.md` (`invoicing.md:20`, `dunning.md:14`) resolves only with
  the path root.
- `invoicing.md`: `docs/policies.md` (15, corpus root only), `/docs/decisions.md` (16, leading
  `/`), `../decisions.md` (17, the file's directory), `refunds.md` (18, the file's directory).
- `refunds.md:17`: `../../../../docs/decisions.md` resolves in step 1 to the corpus root's
  `docs/decisions.md`.
- `services/billing/CLAUDE.md` lines 10–12: paths in the path root's own directory (step 1, the
  same with and without the root). Root `CLAUDE.md` lines 8 and 10: paths outside every root.

No document references an entry; tests add references in temporary copies.

## Truth set (`expected/`)

Hand-written from the rules of the 007 contracts and the 006 contracts they extend, not
produced by plumb. Items carry `variants` (`none`, `us1`, `us2`, `us3`, `plumb` for
`plumb.toml`) where they depend on the schema. Columns are 1-based in Unicode scalar values.

| File | Content |
|------|---------|
| `duplicates-0.1.2.json` | the `validate` findings with `none.toml` (rule, path, line, value, related): the 10 `numbering.duplicate` of the open-question keys; the only findings of that schema |
| `undefined.json` | every undefined citation (path, line, column, source, numbering, key, text) with the variants it holds for, `planted` for the planted dangling keys and a note: 6 planted, `ADR-40` 4 times (`us1`, `plumb`), the 40 register lines and 19 guide citations of `rfc` (`none`, `us1`) |
| `key-mentions.json` | every `key` mention with its target and variants: 11 `adr` (`decisions-log#adr-log`; `none`, `us1`, `plumb`), 3 `ADR-40` (`decisions-log`; `none` only), 19 `rfc` (`billing-decisions@RFC-n`; `us2`, `plumb`) |
| `path-mentions.json` | every path mention of the corpus with `target_with_root` (`us3`, `plumb`) and `target_without_root` (`none`, `us1`, `us2`; `null`: no mention) |
| `entries.json` | the 40 `rfc` entries with `us2.toml` and `plumb.toml`: address, path, `line` (the emphasized line), `last_line` (the last non-blank line of the entry's range), parent |
