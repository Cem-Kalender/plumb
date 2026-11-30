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

1. Copy `variants/us1.toml` (adds `sections = ["decisions-log#adr-log"]` and `forms = ["table-row"]`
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

## Outcome (T034, 2026-11-30)

Run on scratch copies of both fixtures with the debug binary built from the feature branch
(Setup to US3 merged); every expected value compared with `expected/` by script.

1. `none.toml`: `validate` exit 1, the findings equal `expected/duplicates-0.1.2.json` (10
   `numbering.duplicate`, no other rule); `lock` exit 1; `mentions --all`: the 62 `rfc` undefined
   citations and the 23 path mentions equal the truth set's `none` items (the guides' path
   mentions that write `docs/decisions.md` name the root's `decisions-log`). **Pass.**
2. `us1.toml`: `validate` exit 0 with no finding; `lock` exit 0; `lock --check` exit 0; the 7
   `adr` undefined citations equal the truth set (`ADR-40` 4 times and the three planted keys);
   no `key` mention in the register. **Pass.**
3. `us2.toml`: the 3 `rfc` undefined citations and the 19 `rfc` `key` mentions equal the truth
   set; `link policy-retention requires billing-decisions@RFC-12` and `lock` exit 0; editing the
   text below `*RFC-13 · accepted*` makes nothing stale; editing `RFC-12`'s text makes exactly
   `policy-retention` stale against `billing-decisions@RFC-12`; `requirements policy-retention`
   shows only that entry's text (the emphasized line and its text). **Pass.**
4. `us3.toml`: `mentions --all` path mentions equal `target_with_root` of
   `expected/path-mentions.json` (25); 0 name a root file where the truth set names a
   sub-project file. **Pass.**
5. The fixture's own `plumb.toml`: `validate` exit 0 with no finding, `lock` exit 0. The 30 error
   schemas of `register-precision-errors/schemas/` exit 3, each with the key and code of
   `expected/schema-errors.json` (`forms-unknown.toml` with the hint `emphasis-line`);
   `valid.toml` has no schema error and exits 1 with the corpus findings (the step's "each schema
   exits 3" means the error schemas). The corpus: `validate` exit 1 with exactly the 10 findings
   of `expected/findings.json`, in order (pinned by `errors_fixture_full_findings`, T035).
   **Pass.**
6. `cargo test -p plumb --test guard_007`: pass (part of the full suite run in Polish). **Pass.**
