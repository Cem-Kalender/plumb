# Contract: JSON output changes in 002

Delta to [001's output-json.md](../../001-plumb-consistency-cli/contracts/output-json.md). All
changes are additive within `plumb_format: 1` (Principle IV): new commands, new fields, the new
status value `escalated` and the new exit code 6. Consumers that switch exhaustively on `status`
must handle `escalated`; this is documented in the changelog. JSON Schema files for every new and
changed result are generated into `schemas/` and checked by the existing test (FR-052).
Type definitions: [data-model.md](../data-model.md).

## Envelope

`errors[]` entries gain `cwd` and `resolved` (string or `null`), set only for `no-corpus` and
path errors of kind `input` or `lock` (a file that cannot be found or read; data-model.md
`OutputError`) (FR-030, research R9). Field order: `kind`, `path`, `line`, `key`,
`code`, `message`, `cwd`, `resolved`.

## New results

| Command | `result` |
|---------|----------|
| `escalate` | `{ "added": [Escalation], "pruned": [Escalation], "normalized": bool, "refused": { "code", "message" } \| null }` |
| `requirements` | `{ "target": string, "items": [Address], "direct": [RequirementEntry], "transitive": [RequirementEntry], "soft": [RequirementEntry], "cycles": [CycleComponent], "soft_requested": bool, "refused": TargetError \| null }` — `items` = the target, its subsections, its enclosing sections and its file (for a file: the file and all its sections) |
| `check` | `Completion` (data-model): `{ "outcome", "unresolved", "findings", "escalated_pairs", "escalated_findings", "new_caveats", "untouched_findings" }` |
| `status` | `StatusReport`: `{ "baseline", "changed", "review", "escalated_pairs", "escalated_findings", "caveats", "inert_escalations", "touched_findings", "next_step": { "kind", "message", "command" \| null } }` — full `StaleEntry` objects including texts (the text rendering omits texts); `caveats` lists every acknowledgement with a caveat while it is in `plumb.acks` |
| `plugin` | `{ "layout": "plugin" \| "project", "check": "match" \| "mismatch" \| null, "paths": [{ "path", "kind": "file" \| "keys", "state": "written" \| "unchanged" \| "not-written" \| "match" \| "missing" \| "differs" }], "refused": { "code", "message", "fix" } \| null }` (`schemas/plugin.schema.json`) |

## Changed results (additive fields)

| Command | Added |
|---------|-------|
| `stale` | `StaleEntry`: `status` may be `escalated`; `passed_on` (`{ "reviewed", "origin", "origin_fp" }` \| null), `question` \| null, `caveat` \| null, `change` (`TextChange`), `requirements` ([RequirementEntry], direct only, with text). `counts.escalated`. `snapshot`: `"committed"` \| `"explicit"` \| `"none"`. |
| `lock` | `refused_by.escalated` ([StaleEntry]); `refused_by.escalated_findings`; `snapshot_written: bool`; with `--check`, `snapshot_check`: `"match"` \| `"mismatch"`. |
| `ack` | `Ack` gains `origin`?, `origin_fp`?, `caveat`?; `removed_escalations` ([Escalation]). |
| `impact` | `graph_findings` (FR-038): despite its name, the number of declared documents, sections and references missing from the graph, counted from what parsing declared and the graph holds, not from findings (a document: a corpus file with a frontmatter block but no node, or a corpus file whose content or path is not valid UTF-8 (`file.encoding`); files that cannot be opened or have an invalid corpus path are input errors and not counted; a section: a heading's anchor that is not a section node; a reference: a frontmatter `refs` item or reference marker that is not an edge, matched one by one on location, type and target, including ignored ones: misplaced or level-1 markers, markers malformed only in layout, items under a dropped duplicate key); it drives the text warning. `queried` (bool, true without `--changed`, FR-037). |
| `validate` | `Finding` gains `escalation_question` (string \| null). Counts unchanged. |
| `hook claude stop` (`--format json`) | `result.outcome` (as `check`). |
| `new`, `link`, `rename-id` | `edits` may list `plumb.escalations` and `plumb.snapshot`. |

`TextChange`: `{ "address", "old": { "text": string } | { "unavailable": "no-snapshot" | "no-entry" | "fingerprint-mismatch" | "malformed", "fix": string }, "new": { "text": string } | { "deleted": true } }`.

`RequirementEntry`: `{ "address", "distance", "class", "via": [{ "from", "type", "path", "line" }], "text": string | null }`.

## Sort orders (additions)

- escalations: pair entries by (dependent, dependency, fp, origin, origin_fp), then finding
  entries by (path, rule, value)
- stale entries: (dependent, dependency, origin) — direct pairs (no origin) first; for direct pairs
  this is exactly 001's order (dependent, dependency)
- requirement entries: (distance, address)
- status `changed`: address
