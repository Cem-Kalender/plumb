# Data model: semantic linking

Fields are JSON members (contracts/json.md); Rust types mirror them.

## AnchorResult (US1)

| Field | Type | Notes |
|---|---|---|
| `address` | string | `<id>#<anchor>`; on refusal `null` |
| `path`, `line` | string, int | the file and the marker line |
| `created` | bool | `false` when the heading was already anchored |
| `refused` | Refusal? | `rule`, `path`, `line`, `value`, `hint`, `candidates` (for `anchor.ambiguous-heading`: line and command each) |

## Segment (US3, US4)

| Field | Type | Notes |
|---|---|---|
| `path`, `id`, `type` | string | the document |
| `level` | int | 0 head segment, else 2–6 |
| `heading`, `heading_path` | string?, [string] | `null` for a head segment |
| `lines` | [int, int] | first and last line |
| `address` | string? | anchored section or document ID; `null` otherwise |
| `within`, `anchor_command` | string? | only when `address` is `null`; `anchor_command` is `null` when the heading has no derived name (D1 or empty) |
| `anchor_name_required` | bool | only when `address` is `null` and the heading has no derived name (`true`; absent otherwise): run `plumb anchor --anchor <name>` with a chosen name |
| `prose` | string | spec Terms (US4 only; US3 keeps words) |
| `signals` | Signals | refs out/in (address, type; out on the smallest segment holding the declaration line, in on the one holding the target node, as US3's evidence, FR-033), mentions (kind, target, text), keys (as defined), terms (as declared) |

Invariants: segments of one document partition its text blocks; order (path, line).

## RelatedEntry (US3)

Segment fields (including `heading_path`) without `prose`/`signals`, plus `score` (6 decimals) and `families`: map
`lexical | mention | vocabulary | neighbourhood | schema` → `{score, rank, reasons[]}`, only
families with evidence.

## RelatedResult

`subject` (address, path), `entries` [RelatedEntry], `excluded` {linked, notlinked}, `omitted`,
`link_hint` {link, notlink}.

## RelatedPair (US3, `--all`, FR-037, research R12)

| Field | Type | Notes |
|---|---|---|
| `score` | string | the winning entry's score (6 decimals) |
| `subject` | object | the end that was the subject of the winning entry: its document's `path`, `id`, `type`, `address` (the document ID), `lines` |
| `candidate` | RelatedEntry without `score`/`families` | the other end, a segment (FR-035 fields) |
| `families` | as RelatedEntry | the winning entry's families and reasons |

Invariants: each unordered document pair at most once; `subject.path` ≠ `candidate.path`.

## RelatedAllResult

`all: true`, `pairs` [RelatedPair], `excluded` {linked, notlinked} (summed over subjects),
`omitted` (pairs not shown), `link_hint` {link, notlink}. No `subject` member.

## SectionsResult

`segments` [Segment], `skipped` [path], `refused` {rule, value, hint}? (`sections.unknown`).

## Notlink record (extended, R9)

`{"from","to","kind":"related","reason"}`; key (from, to, kind). Mention records unchanged.

## Gold truth (US5)

`expected/gold.json`: `planted` [{subject, target, class E1|E2|E3}], `decoys` [{subject,
candidate, class E4|E5}].
