# Data model: 0.1.9 follow-ups

Fields are JSON members (contracts/json.md) unless marked internal; Rust types mirror them.
Existing types are named as in 003–010 data models; only what 011 adds or changes is listed.

## Excluded (US1, done)

| Field | Type | Notes |
|---|---|---|
| `linked`, `notlinked` | int | 010, unchanged |
| `mentioned` | int | always present; entries with evidence that an `unlinked` or `marked` mention kept out, counted after `linked` and `notlinked` (each entry once, in the first that applies); `--all` sums per subject |

`RelatedEntry.families` / `RelatedPair.families`: the key `mention` is never produced (kept as
an optional schema member, FR-003).

## UnresolvedPath (US2, extended)

| Field | Type | Notes |
|---|---|---|
| `path`, `line`, `column`, `source`, `text`, `status`, `notlink_command` | as 008 | unchanged |
| `hint` | string? | the single suffix match (research R2) when exactly one file matches; otherwise (none, 2–3 or more than 3 matches) 008's closest corpus path by edit distance, or `null`; `null` when the written path does not decode |
| `matches` | [string] | 2 or 3 corpus paths, sorted by path, each ending with the written path's components and none the mentioning file; omitted when empty (never 1 or more than 3 entries); additive to `hint` |

Invariants: `matches` never changes `hint` (both may be set: row P3); neither affects
`status`, counts, which findings exist or exit codes (FR-011). Strict mode: the
`path.unresolved` finding's `suggestion` is always `hint`, so no 0.1.8 hint is dropped in
either mode; `matches` never enter the finding (FR-011, research R2).

## SuffixIndex (US2, internal, `hints.rs`)

| Field | Type | Notes |
|---|---|---|
| `by_name` | BTreeMap<file name, [corpus path]> | every corpus file (`MentionIndex.corpus_files`, with or without ID), each list sorted |

Operation `matches(components, mentioning_path) -> [path]`: the paths under the last component
whose trailing components equal `components` byte for byte, excluding `mentioning_path`.
`components`: the decoded written path split on `/`, without empty and `.` components anywhere
(`x//Eis.md`, `x/./Eis.md`: row P13) and without leading `..` components (research R2). Built
once per run, at the first unresolved path.

## MentionsConfig (US3, schema, extended)

| Field | Type | Notes |
|---|---|---|
| `quiet_terms` | [string] | `[mentions] quiet_terms`, as written, in file order; default empty. A list of strings (`invalid-value`, row T21); requires `MentionsConfig.terms` (`quiet-terms-without-terms`); every entry non-empty after normalization (`invalid-value`, row T20); no two entries equal after `normalize_term` (`duplicate-quiet-term`) |

## MentionsConfigView (US3, extended)

| Field | Type | Notes |
|---|---|---|
| `quiet_terms` | [string] | `MentionsConfig.quiet_terms` as written; omitted when empty |

## CommonTerm (US3, new)

| Field | Type | Notes |
|---|---|---|
| `term` | string | the term as declared (the spelling of its one declaration) |
| `defined_in` | string | the declaring document's ID |
| `documents` | int | D: documents with a usable ID holding an `unlinked` mention of the term, whole corpus |
| `scanned` | int | N: the scanned documents (documents with a usable ID) the rule uses, whole corpus in every mode; the same value in every entry of a run |
| `mentions` | int | M: `unlinked` mentions of the term, whole corpus |

Rule: listed when `documents`·`documents` > `scanned` (D² > N, FR-020); never for a quiet term.
The text line (contracts/cli.md) is built from these four members and nothing else.

## MentionsResult (US3, extended)

| Field | Type | Notes |
|---|---|---|
| `common_terms` | [CommonTerm] | sorted by (`documents` descending, `term` byte order); in a narrowed or `--touched` run only terms with an `unlinked` mention in the scope; omitted when empty (always empty without `[mentions] terms`) |

## Finding `quiet-term.unknown` (US3, new rule code)

| Field | Value |
|---|---|
| `rule` | `quiet-term.unknown` (error) |
| `path`, `line` | `plumb.toml`, 1 (as `path-root.unknown`) |
| `value` | the `quiet_terms` entry as written |
| `message` | ``quiet term `<entry>` is declared by no document`` |
| `fix` | ``remove it from [mentions] quiet_terms in plumb.toml, or declare the term in a document's `<terms field>` `` |
| `suggestion` | the closest declared term (`hints::closest` over the normalized entry and declared terms), given in its declared spelling (the spelling of its declaration, as `CommonTerm.term`), or none |

## Gold and fixtures (US2, US3)

- `tests/fixtures/followups-paths/`: rows P1, P3, P3b, P9, P11 (CLI goldens); every P row (P1–P15,
  P3b, P3c) also has an in-memory test.
- `tests/fixtures/followups-terms/`: N = 9 documents with usable IDs, one term open-mentioned in
  4 documents (T1), one in 3 (T2), one with only linked and dismissed mentions (T3), two with
  equal D (T5); `expected/mentions.json`. Row T19's variant is a temporary copy with
  `[mentions] quiet_terms = ["Batch"]` (cli_common_terms.rs). No fixture term contains `"`: the
  setting line's TOML escaping (`"`, `\`, control characters) is a unit test of the renderer on
  an in-memory `MentionsResult` holding the term `Sluice "B"\2`.
- `tests/fixtures/followups-terms-errors/`: one directory per broken `plumb.toml`:
  `undeclared/` (T11, the finding), `without-terms/` (T12), `duplicate/` (T15), `empty-entry/`
  (T20) and `not-a-list/` (T21) (schema errors), each with `expected/errors.json` asserted
  exactly.
