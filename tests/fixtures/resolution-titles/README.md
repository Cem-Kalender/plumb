# Resolution: section titles, section numbers, code spans (spec 008 US4)

Synthetic corpus for spec 008 FR-030–FR-033 (rows H1–H14, S1–S10). Every name and sentence is
invented. `README.md`, `variants/`, `errors/` and `expected/` are not corpus files; tests copy
the corpus and put the chosen schema in place as `plumb.toml`.

## Schemas

| File | `[mentions] names` | `code_spans` |
|------|--------------------|--------------|
| `plumb.toml` | `["code", { headings = true, case = "ignore" }]` | `true` |
| `variants/no-spans.toml` | as `plumb.toml` | absent |
| `variants/none.toml` | `["code"]` (no new key) | absent |
| `errors/*.toml` | one schema error each (file name says which) | |

Numberings: `adr` (`ADR-[1-9][0-9]*`, register `register-decisions`, `forms = ["heading"]`) and
`section` (`[1-9][0-9]*\.[1-9][0-9]*`, every `spec` document, `forms = ["heading"]`).

## Items

| Document | Anchored sections (title) |
|----------|---------------------------|
| `specs/storage.md` `spec-storage` | `layout` (`8.1 Volume layout` → "Volume layout"), `limits` (`8.2 Storage limits` → "Storage limits") |
| `specs/network.md` `spec-network` | `caps` (`8.2 Throughput caps`) |
| `specs/backup.md` `spec-backup` | `schedule` (`8.2 Snapshot schedule`), `self-name` ("spec-backup") |
| `policies/retention.md` `policy-retention`, `code: Retention periods` | `retention` ("Retention periods"), `removal` |
| `policies/archive.md` `policy-archive` | `rules` ("Archive rules"); `## Background notes` has no anchor |
| `policies/ledger.md` `policy-ledger` | `rules` ("Archive rules"), `exceptions-intake` and `exceptions-close` (both "Exceptions"), `close` ("Month-end close") |
| `rules/close.md` `rule-close`, `code: Month-end close` | none |
| `registers/decisions.md` `register-decisions` | `adr-12` (`ADR-12: Use one database` → "Use one database"), `adr-13` (`ADR-13` → no name) |
| `docs/billing-api.md` `doc-billing-api`, `code: Billing API` | none |
| `docs/decisions.md` `doc-decisions`, `rules/payment-terms.md` `rule-payment-terms` | none |

## Rows

`expected/outcomes.json` gives each planted occurrence (file, line, column, row) and its outcome
per schema; `expected/ambiguous-names.json` the `ambiguous_names` list. Hand-written from the
spec's table, not produced by plumb.

| Row | Where |
|-----|-------|
| H1 | `notes/overview.md` 8 ("retention periods": only the case-`ignore` title matches) |
| H2 | `policies/retention.md` 19 |
| H3 | `policies/retention.md` 11 (the heading); `policies/ledger.md` 25 (the heading `Month-end close`, also the `code` value of `rule-close`: a name mention without `headings`, its own title with it) |
| H4 | `notes/overview.md` 10 (012 FR-010: the title of two sections is no name, so nothing; was ambiguous) |
| H5 | `policies/ledger.md` 8 (012 FR-010: as H4; was ambiguous) |
| H6 | `notes/overview.md` 11 |
| H7 | `notes/overview.md` 12 (title "Storage limits") |
| H8 | `notes/overview.md` 13 (title "Use one database") |
| H9 | `registers/decisions.md` 13 (no name): `notes/overview.md` 18 (`adr-13`, which only a title "ADR-13" under case `ignore` would match) is nothing; 17 cites `ADR-13` |
| H10 | `specs/storage.md` 16 (`§8.2`) |
| H11 | `notes/overview.md` 14 (three specs define `8.2`) |
| H12 | `notes/overview.md` 15 (title of `policy-ledger#close` and `code` of `rule-close`) |
| H13 | `notes/overview.md` 16 (`spec-backup`, also the title of `spec-backup#self-name`) |
| H14 | `notes/overview.md` 9 ("Retention periods": the `code` value and the title) |
| S1–S5, S7 | `notes/spans.md` 8–13 |
| S8 | S1–S4 under `variants/no-spans.toml` and `variants/none.toml` |
| S6, S9, S10 | core tests (inline corpora) |
