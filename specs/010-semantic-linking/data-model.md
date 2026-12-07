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
| `within`, `anchor_command` | string? | only when `address` is `null` |
| `prose` | string | spec Terms (US4 only; US3 keeps words) |
| `signals` | Signals | refs out/in (address, type), mentions (kind, target, text), keys, terms |

Invariants: segments of one document partition its text blocks; order (path, line).

## RelatedEntry (US3)

Segment fields without `prose`/`signals`, plus `score` (6 decimals) and `families`: map
`lexical | mention | vocabulary | neighbourhood | schema` → `{score, rank, reasons[]}`, only
families with evidence.

## RelatedResult

`subject` (address, path), `entries` [RelatedEntry], `excluded` {linked, notlinked}, `omitted`,
`link_hint` {link, notlink}.

## SectionsResult

`segments` [Segment], `skipped` [path].

## Notlink record (extended, R9)

`{"from","to","kind":"related","reason"}`; key (from, to, kind). Mention records unchanged.

## Gold truth (US5)

`expected/gold.json`: `planted` [{subject, target, class E1|E2|E3}], `decoys` [{subject,
candidate, class E4|E5}].
