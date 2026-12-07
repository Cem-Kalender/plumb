# Research (008)

## R1. Survey: which pre-008 fixtures change (spec FR-040)

A script over every `tests/fixtures/*/plumb.toml` corpus (code spans and link destinations outside
fenced code, 006 path grammar, each schema's include/exclude and roots) compared 0.1.4's steps with
US1's readings and US2's domain test:

| Fixture | File | Path | 0.1.4 (= 0.1.6) | 0.1.7 | Class |
|---------|------|------|-------|-------|-------|
| `mentions-basic` | `procedures/one.md` | link `rule-alpha.md` (no file) | silence | unresolved | C4 |
| `onboarding` | 6 instruction files | `` `Docs/Decisions.md` `` (planted case difference) | silence | unresolved | C4 |
| `onboarding` | `policies/GEMINI.md`, `procedures/AGENTS.md`, `rules/CLAUDE.md` | their own file name, which the root also has | dropped self mention | ambiguity | C3 |
| `path-mentions` | `CLAUDE.md` | `` `Docs/Decisions.md` `` | silence | unresolved | C4 |
| `path-mentions` | `docs/overview.md` | `` `missing.md` `` | silence | unresolved | C4 |
| `path-mentions` | `CLAUDE.md` | `[encoded](docs/my%20file.md)` | silence | mention of `docs/my file.md` | C1 |

13 occurrences in 3 fixtures (9 C4, 3 C3, 1 C1). `register-precision` (the only clean fixture with
path roots) does not change: its 10 sub-project paths that also exist at the root keep their 0.1.4
targets. No fixture has nested roots (C6), a falling-back `./` path (C2) or an occurrence marker
naming another candidate (C5). The nested `guide/*` corpora's paths sit in files without a usable
ID and produce nothing. 009's fixtures (refresh 2026-12-02): `draft-schema/*` write no path;
`agent-ready/repo` has no `plumb.toml` and becomes a corpus only inside `agent_ready_e2e.rs`
(init plus `judgments/`), so T002 surveys it there. No fixture uses a new key; the guide is unchanged for every fixture. T002
repeats the survey on parsed corpora and records derived differences (counts, `next_step`,
`impact`/`requirements` lists).

T002 (2026-12-07, on 0.1.6 code, parsed corpora): the table is confirmed, 13 occurrences, no
other; the list with sources, hints and derived counts is `crates/plumb/tests/guard_008.expected`
(`mentions-basic`'s hint is `rules/alpha.md`, every `Docs/Decisions.md` hint `docs/decisions.md`,
`missing.md`'s none; no `next_step` changes). `agent-ready`, surveyed at every `mentions` and
`status` call of `agent_ready_e2e.rs`, has one C4 occurrence: `services/billing/docs/api.md`
`` `docs/runbook.md` `` in the relate scenario before it adds `path_roots` (the `before`
listing, whose assertion checks only the absence of four mentions and still holds). Every
asserted mention summary and `judgments/review.jsonl` are unchanged.

**Alternatives**: unranked readings (undo 007's declared roots; rejected); literal `%` matching (a
link that works in every renderer would be unresolved); link destinations read file-relative only
(root-relative destinations in instruction files would become unresolved).

## R2. US1 design

`path_resolution.rs` computes readings once per occurrence (at most `2 + roots` lookups; 0.1.4: up
to 3). The occurrence marker test reuses 003's marked relation restricted to markers inline in the
occurrence's block; no other mention kind changes. Alternatives: a marker anywhere in the section
(too broad: a section marker would redirect every path in it); references selecting (rejected,
spec Clarifications).

## R3. US2 design

`scope::CorpusPatterns` moves the include/exclude matching from `plumb/src/fs.rs` into core so
discovery and the domain test cannot drift. Existence uses all corpus files (with or without a
usable ID). Hint: the existing closest-name rule over corpus paths, after the result.
Alternatives: probing the file system (non-deterministic across checkouts; rejected).

## R4. US3 design

Regions compile once per index as a document bit set plus an optional byte range; "inner" is a
strict-subset test. `key_candidates` adds the numberings that bind a region containing the token (also outside their
`scope`), and `resolve_key` asks `Bindings::read_at` first and otherwise runs unchanged, so
schemas without `binds` are byte-identical by construction. Alternatives: binding registers instead
of numberings (rejected by the lead); `scope` changes (would hide keys elsewhere).

## R5. US4 design

Heading carriers become `(doc, source, section)`; titles are computed after numbering definitions
(to strip a defining key). Code spans ask the path resolver first (whatever rule is in force), then
call the existing matcher once on the trimmed content and keep only whole-content matches. Alternatives: heading slugs (out of scope); unanchored headings
(no address to mention).

## R6. Tests that change

| Test | Change | Story |
|------|--------|-------|
| `guard_006.golden` (`mentions-basic`), `guard_007.golden` (3 fixtures) | re-blessed for the R1 `mentions --all` and `status` hashes only | US1 (C1, C3), US2 (C4) |
| `crates/plumb-core/tests/path_mentions.rs` | `my%20file.md` decoded; `..`-leading fallbacks (`../shared.md`, `../../docs/policies.md`) name nothing (C2); nested-root assertions resolve through the outer root, incl. `services/billing/docs/x.md` `shared.md` → `Some(9)` (C6); `dot_segments_and_the_inbound_scan`: 2 rows, 2 inbound, 2 unlinked | US1 |
| `crates/plumb/tests/cli_mentions.rs` | the `my%20file.md` case; `path_mentions_fixture` `counts.unlinked` 13 → 14 (C1) | US1 |
| `crates/plumb/tests/cli_mentions.rs` `path_mentions_fixture` | `counts` gains `unresolved_paths: 2` | US2 |
| `tests/fixtures/onboarding/expected/path-negatives.txt` | 3 self-mention rows become ambiguities | US1 |
| `crates/plumb/tests/guard_006.rs` `sc010_only_additive_differences_from_0_1_1` | `ADDED_KEYS` gains the US2 members | US2 |
| `crates/plumb/tests/review_apply_equivalence.rs` (two onboarding tests), `tests/fixtures/onboarding/expected/decisions.jsonl` | 6 `unresolved` reject lines | US2 |
| `crates/plumb/tests/onboarding_paths.rs` | expected to pass unchanged; re-checked | US1, US2 |

Every other existing test passes unchanged.

## R7. Performance

No spike: US1 at most `2 + roots` lookups per path; US2 one domain test per occurrence without a
candidate; US3 a region test per key token only for numberings with `binds`; US4 work only when
declared. Gungraun cases: `resolution_paths` (2,000-file onboarding corpus, two roots, 1,000 paths,
5% unresolved), `resolution_binds`, `resolution_titles_spans`.

## R8. Fixtures

Synthetic, per story, each with `expected/outcomes.json` (one entry per planted row: file, line,
column, row, outcome per variant) and a `README.md` locating each row; `resolution-keys` and
`resolution-titles` also have `variants/none.toml` (their schema without the new keys; the paths
fixture's main schema has no new key). `errors/` directories hold schema files only (`*.toml`,
outside `include`), each run against a copy of the fixture's corpus. The new fixture names are
added to the prefix skip list of `impact.rs` `default_filter_keeps_every_impact_result` and
`requirements.rs` `default_filter_keeps_every_requirements_result` in the commit that adds them:

- `tests/fixtures/resolution-paths/` (US1, US2): root `CLAUDE.md`, `README.md` (excluded),
  `docs/{decisions,policies,common,shared}.md`, `docs/guide/invoicing.md`, `docs/CLAUDE.md`,
  `src/main.rs`; `errors/` schemas for the `unresolved_paths` schema errors; roots `services`, `services/billing`; `services/docs/{shared,common}.md`;
  `services/billing/{CLAUDE.md,docs/decisions.md,docs/common.md,docs/guide/invoicing.md,docs/guide/my notes.md}`;
  an ID-less file; `variants/strict.toml` (`unresolved_paths = "finding"`) with
  `expected/findings-strict.json`.
- `tests/fixtures/resolution-keys/` (US3): `registers/{exceptions,billing-b-log,ops-b-log}.md`,
  `procedures/intake.md` (local `E1`–`E6`, `E6` inside `#external-references`), citing policies,
  `policies/escalation.md` (K12); `variants/strict.toml` (`ambiguous = "finding"` on `ops-b`);
  `errors/` schemas for every US3 schema error. The sibling fixture
  `tests/fixtures/resolution-keys-errors/` is a corpus producing exactly `numbering.unknown-bind`
  (K13, K14) and `citation.ambiguous` (`expected/findings.json`).
- `tests/fixtures/resolution-titles/` (US4): `specs/*.md` with numbered anchored headings,
  `policies/{retention,archive,ledger}.md` (`policy-retention` also carries the `names` value
  "Retention periods" for H14), `docs/decisions.md` (S5), `rules/payment-terms.md` (ID
  `rule-payment-terms`, S1), a document with the `names` value `Billing API` (S4) and one whose
  `names` value equals another document's title (H12), citing documents; schema `names = ["code",
  { headings = true, case = "ignore" }]` (`code` the field source); `variants/no-spans.toml`; `errors/`
  schemas for the `headings` and `code_spans` schema errors.
