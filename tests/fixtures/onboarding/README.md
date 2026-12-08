# Synthetic onboarding fixture (006)

An existing knowledge base as an agent finds it before onboarding: instruction files that point
to documents by backticked paths and markdown links, registers with numbered keys, policies citing
those keys, a glossary whose label is a common word, and no declared reference for any of it.
Every name and sentence is invented (research R15). `README.md` is excluded from the corpus by
the schema.

Regenerate (byte-identical; everything except `expected/` and this file):

```sh
cargo run -p plumb-fixtures -- generate --seed 6 --files 300 --onboarding --out tests/fixtures/onboarding
```

`cargo run -p plumb-fixtures -- planted --seed 6 --files 300` prints every planted occurrence
(path, line, column, mentioning item, text, intended target) to check the truth set against.

## Contents

- `CLAUDE.md`, `AGENTS.md`, `GEMINI.md` and nested `rules/CLAUDE.md`, `procedures/AGENTS.md`,
  `policies/GEMINI.md` (type `instructions`): a `layout` section with hub links, a `workflow`
  section with distractors (glob, `:12` suffix, path outside the root, missing file, trailing
  `/`, case mismatch, backslash, a sentence in a code span, a URL, the file itself, a fenced
  block).
- Regulation articles and definitions pointing to rules, procedures and policies by path or link
  (none of them declares a reference to those, so every one is an unlinked suggestion).
- `docs/decisions.md` (`register-decisions`): 10,000 lines, table rows `ADR-1` … `ADR-1999`;
  rows 12 and 40 cite another key.
- `docs/policy-checks.md` (list, `B1` … `B40`) and `docs/procedure-checks.md` (table,
  `B1` … `B30`): two registers reusing the `B` keys.
- `policies/*.md`: `scope` sections citing defined `ADR` keys, planted undefined ones (above
  `ADR-1999`), `ADR-7a` once (no token boundary: no citation), and the labels `Glossary` and
  `Ledger` (genuine and false); `controls` sections citing `B` keys (some undefined).
- Procedures: some steps cite `B` keys of the procedure register (some undefined).

## Numberings (added with US5)

`plumb.toml` declares these three numberings (added to the generator's schema with T055;
`expected/` assumes them):

| Name | Pattern | Registers | Scope |
|------|---------|-----------|-------|
| `adr` | `ADR-[1-9][0-9]*` | `register-decisions` | whole corpus |
| `b-policies` | `B[1-9][0-9]*` | `register-policy-checks` | `policies/**` |
| `b-procedures` | `B[1-9][0-9]*` | `register-procedure-checks` | `procedures/**` |

## Truth set (`expected/`)

Written from the corpus text by the rules of contracts/syntax.md and contracts/schema-toml.md,
checked line by line against the generator's planted list; not produced by plumb.

| File | Content | Used by |
|------|---------|---------|
| `hub-links.txt` | path mentions from instruction files: `<path>:<line>:<column>`, mentioning item, mentioned item, text (a link's destination without its fragment), tab-separated | SC-001 (T028) |
| `path-negatives.txt` | candidates in instruction files that are no mention, with the reason | SC-001 (T028) |
| `false-suggestions.jsonl` | the planted false name suggestions as `plumb notlink` arguments (`from`, `to`, `text`, `reason`) | SC-002 (T035a) |
| `undefined.json` | every undefined citation (fields of contracts/cli.md `UndefinedCitation` except `notlink_command`), sorted by path, line, column | SC-005 (T053) |
| `b-numbering.json` | every defined `B` citation with the register it resolves to | SC-003 (T053) |
| `decisions.jsonl` | a review file (contracts/files.md) deciding every suggestion: paths and genuine names accepted as `see-also`, `ADR` keys as `requires`, `B` keys as `see-also`; false names, undefined citations and (008) the six unresolved `Docs/Decisions.md` paths (kind `unresolved`) rejected. Each line carries `kind`; lines of kind `key` and `undefined` exist only once the numberings above are declared (US5) | SC-004 (T043), quickstart |
