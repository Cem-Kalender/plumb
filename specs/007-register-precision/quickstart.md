# Quickstart: register precision (007)

End-to-end check on the synthetic fixture `tests/fixtures/register-precision/` (copied to a
scratch directory first; every command runs with `--root <copy>`). Expected values are in
`tests/fixtures/register-precision/expected/`.

## 1. The 0.1.2 behaviour (baseline)

1. Copy `variants/none.toml` over `plumb.toml` (no `forms`, `sections`, `path_roots`).
2. `plumb validate --format json`: exit 1; the `numbering.duplicate` findings equal
   `expected/duplicates-0.1.2.json` (two per open-question row that cites a key).
3. `plumb lock`: refused (exit 1).
4. `plumb mentions --format json`: every `RFC-` citation is in `undefined`; path mentions from
   `services/billing/docs/guide/*.md` name the root `docs/decisions.md`.

## 2. US1: declared definition section

1. Copy `variants/us1.toml` (adds `sections = ["decisions#adr-log"]` and `forms = ["table-row"]`
   for `adr`).
2. `plumb validate`: no `numbering.duplicate` (SC-001); `plumb lock`: exit 0; `plumb lock
   --check`: matches (SC-002).
3. `plumb mentions`: the open-question rows' keys produce no mention; the `ADR-` undefined
   citations are the `adr` entries of `expected/undefined.json` (the planted ones and `ADR-40`).

## 3. US2: emphasis-line register

1. Copy `variants/us2.toml` (only the `rfc` numbering, with `forms = ["emphasis-line"]` and
   `entries = true`).
2. `plumb mentions`: `RFC-` undefined citations equal the `rfc` entries of
   `expected/undefined.json`; `key` mentions equal the `rfc` entries of `expected/key-mentions.json` (SC-003).
3. `plumb link <a policy> requires billing-decisions@RFC-12`, `plumb lock`; edit the text below
   `*RFC-13 · accepted*`: `plumb stale` reports nothing; edit the text of `RFC-12`: only the
   policy is stale (SC-005); `plumb requirements` of the policy shows only that entry's text.

## 4. US3: path roots

1. Copy `variants/us3.toml` (no numberings; `path_roots = [{ dir = "services/billing", … }]`).
2. `plumb mentions --format json`: path mentions equal `expected/path-mentions.json`; 0 name a
   root file where the truth set names a sub-project file (SC-004).

## 5. All together and the broken fixture

1. The fixture's own `plumb.toml` (all three): `validate` exit 0, `lock` exit 0.
2. `tests/fixtures/register-precision-errors/`: each schema under `schemas/` exits 3 with its
   expected code; the corpus reports exactly two `numbering.duplicate` pairs (`ADR-7`, `RFC-5`),
   `numbering.unknown-section`, `anchor.duplicate` and `path-root.unknown`.

## 6. No regression

`cargo test -p plumb --test guard_007`: every pre-007 fixture's outputs byte-identical (SC-006).
