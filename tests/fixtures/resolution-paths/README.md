# Resolution paths fixture (008 US1 and US2, research R8)

Synthetic corpus for spec 008 User Story 1 (path ranking, FR-001–FR-006) and User Story 2
(missing files, FR-010–FR-014). Every name and
sentence is invented. `README.md` is excluded by the schema; `expected/` holds no Markdown and
`src/main.rs` is no corpus file (no `.md`). Tests copy the corpus or read it in place.

Schema (`plumb.toml`): the example schema (`examples/schema/plumb.toml`) plus the document type
`doc` (`doc-…`, `dir = "."`); its `instructions` type (`agent-…`) also has
`dir = "."`; `[mentions] addresses = "see-also"`; path roots `services` and `services/billing`.
No 008 key is used, so every outcome below is the default (advisory) one.
`variants/strict.toml` is the same schema with `[mentions] unresolved_paths = "finding"`
(rows U13, U14; `expected/findings-strict.json` lists its `path.*` findings); `errors/` holds
schemas with an invalid `unresolved_paths` (`expected/schema-errors.json`).

`services/billing/docs/notes.md` has no frontmatter (no ID: the finding `frontmatter.missing`);
it exists only for rows P22, U11 and U12.

## Files and IDs

| File | ID |
|------|----|
| `CLAUDE.md` | `agent-root` |
| `docs/CLAUDE.md` | `agent-docs` |
| `docs/decisions.md` | `doc-decisions` |
| `docs/policies.md` | `doc-policies` |
| `docs/common.md` | `doc-common` |
| `docs/shared.md` | `doc-shared` |
| `docs/notes.md` | `doc-notes` |
| `docs/missing.md` | `doc-missing` (sections `retired`, `twice`) |
| `docs/guide/invoicing.md` | `doc-invoicing` |
| `services/docs/shared.md` | `doc-services-shared` |
| `services/docs/common.md` | `doc-services-common` |
| `services/billing/CLAUDE.md` | `agent-billing` (section `layout`) |
| `services/billing/docs/decisions.md` | `doc-billing-decisions` (section `adr-log`) |
| `services/billing/docs/common.md` | `doc-billing-common` |
| `services/billing/docs/guide/invoicing.md` (F) | `doc-billing-invoicing` (sections `decisions`, `reference`, `missing`) |
| `services/billing/docs/guide/my notes.md` | `doc-billing-notes` |
| `services/billing/docs/notes.md` | none |

## Rows (spec 008 US1 table)

F is `services/billing/docs/guide/invoicing.md`; B is `services/billing/CLAUDE.md`. Positions
are `line:column` of the path's first character. `expected/outcomes.json` holds the outcome of
every row and the unused markers.

| Row | Where | Written | Outcome |
|-----|-------|---------|---------|
| P1 | F 11:9 | `` `docs/decisions.md` `` | mention of `doc-billing-decisions` |
| P2 | F 12:14 | P1 + marker `doc-decisions` | marked mention of `doc-decisions` |
| P3 | F 38:43 | P1 in section `reference`, which declares `see-also doc-decisions` | mention of `doc-billing-decisions` (references never select) |
| P4 | F 13:28 | `` `/docs/decisions.md` `` | mention of `doc-decisions` |
| P5 | F 14:19 | `` `../decisions.md` `` | mention of `doc-billing-decisions` |
| P6 | F 15:16 | `` `./invoicing.md` `` | self mention |
| P7 | B 11:7 | `` `CLAUDE.md` `` | ambiguous: `CLAUDE.md`, `services/billing/CLAUDE.md` |
| P8 | B 13:37 | P7 followed by "(repo root)" | ambiguous, as P7 |
| P9 | B 15:26 | P7 + marker `agent-root` | marked mention of `agent-root` |
| P10 | B 17:15 | P7 + marker `agent-billing` | self mention; the marker is used |
| P11 | `CLAUDE.md` 8:7 | `` `CLAUDE.md` `` (and `docs/CLAUDE.md` exists) | self mention |
| P12 | F 16:22 | `` `docs/guide/invoicing.md` `` | ambiguous: `docs/guide/invoicing.md`, F |
| P13 | F 17:14 | `` `docs/policies.md` `` | mention of `doc-policies` |
| P14 | F 18:17 | `` `docs/shared.md` `` | mention of `doc-services-shared` (outer root) |
| P15 | F 19:11 | `` `docs/common.md` `` | mention of `doc-billing-common` |
| P16 | F 20:20 | P15 + marker `doc-services-common` | marked mention of `doc-services-common` |
| P17 | F 21:29 | P1 + marker `doc-policies` | mention of `doc-billing-decisions`; marker unused (`not-a-candidate` since 0.1.10, 012 FR-033; covers-nothing in 0.1.9) |
| P18 | F 22:24 | `[log](docs/decisions.md)` | mention of `doc-billing-decisions` |
| P19 | F 23:32 | `[log](../decisions.md#adr-log)` | mention of `doc-billing-decisions#adr-log` |
| P20 | F 24:11 | `` `my%20notes.md` `` | mention of `doc-billing-notes` |
| P21 | F 25:18 | `` `%2E%2E/decisions.md` `` | mention of `doc-billing-decisions` |
| P22 | F 26:32 | `` `docs/notes.md` `` (nearest: the ID-less billing file) | mention of `doc-notes` |
| P23 | F 27:15, 27:42, 31:2 | `` `docs/decisions.md:12` ``, `` `docs/*.md` ``, a path in fenced code | nothing |
| P24 | B 19:13 | `` `docs/decisions.md` `` | mention of `doc-billing-decisions` |
| P25 | F 28:26 | P1 + markers `doc-billing-decisions` and `doc-decisions` | marked mention of `doc-billing-decisions`; marker `doc-decisions` unused (covers-nothing) |

## Rows (spec 008 US2 table)

M is `docs/missing.md`. U13 and U14 are rows U1 and P7 under `variants/strict.toml`; U15 is a
core test on an inline corpus.

| Row | Where | Written | Outcome |
|-----|-------|---------|---------|
| U1 | M 11:18 | `` `docs/retired.md` `` | unresolved, hint `null` |
| U2 | M 13:16 | `` `README.md` `` (the root `README.md` is excluded) | nothing |
| U3 | M 14:21 | `` `src/main.rs` `` | nothing (not `*.md`) |
| U4 | F 43:24 | `` `../../../../../x.md` `` | nothing (leaves the root) |
| U5 | M 15:17 | `` `Docs/Decisions.md` `` | unresolved, hint `docs/decisions.md` |
| U6 | M 16:13 | `` `100%25.md` `` | unresolved (decoded `100%.md`) |
| U7 | M 17:19 | `` `a%2Fb.md` `` | nothing (a decoded `/`) |
| U8 | F 44:29 | `` `./docs/policies.md` `` (only the root has it) | unresolved, hint `docs/policies.md` |
| U9 | M 24:8, 24:32 | U1 twice in section `twice` | two entries; one record dismisses both |
| U10 | M 19:12 | U1 + marker `doc-policies` | unresolved; marker unused (`not-a-candidate` since 0.1.10, 012 FR-033; covers-nothing in 0.1.9) |
| U11 | M 18:19 | `` `services/billing/docs/notes.md` `` (ID-less corpus file) | nothing |
| U12 | `services/billing/docs/notes.md` 5:18 | U1 in a file without an ID | nothing |
| U13 | as U1, strict | | `path.unresolved`; `plumb notlink` refuses (`notlink.strict-paths`) |
| U14 | as P7, strict | | `path.ambiguous` |
