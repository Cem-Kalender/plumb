# Contract: JSON Output

Covers FR-040, FR-041 and Principle IV. JSON Schema files for every command's output are generated
from the Rust output types (schemars) into `schemas/` and committed; a test fails if the committed
files differ from the generated ones (research R12).

## Envelope (all commands)

```json
{
  "plumb_format": 1,
  "command": "impact",
  "complete": true,
  "result": { },
  "errors": [ ]
}
```

| Field | Meaning |
|-------|---------|
| `plumb_format` | Major format version. Changes within a version are additive only. |
| `command` | Subcommand name. |
| `complete` | `false` if any input could not be processed (Principle III). |
| `result` | Command-specific object (below). |
| `errors` | Input and schema errors that are not findings (exit codes 3–5). |

Object keys appear in a fixed order. Arrays are sorted as stated. No timestamps, absolute paths or
environment data.

## Results

| Command | `result` |
|---------|----------|
| `validate` | `{ "findings": [Finding], "cycles": [CycleComponent], "counts": { "<rule>": n } }` |
| `impact` | `{ "changed": [Address], "direct": [ImpactEntry], "transitive": [ImpactEntry], "soft": [ImpactEntry], "cycles": [CycleComponent] }` |
| `stale` | `{ "baseline": "committed" \| "explicit", "entries": [StaleEntry], "counts": { "unresolved": n, "updated": n, "acknowledged": n } }` |
| `lock` | `{ "written": bool, "check": "match" \| "mismatch" \| null, "refused_by": { "findings": [...], "unresolved": [StaleEntry] }, "untouched_findings": n }` |
| `ack` | `{ "added": [Ack], "pruned": [Ack], "normalized": bool }` |
| `hook claude post-edit` / `hook claude stop` (`--format json`) | `{ "claude": object, "truncated": bool, "omitted": n }` |
| `new` / `link` / `rename-id` | `{ "edits": [{ "path": RelPath, "kind": "create" \| "modify" }], "refused": Finding \| null }` |
| `guide` | `{ "path": RelPath, "check": "match" \| "mismatch" \| null }` |
| `graph` | `{ "nodes": [{ "address", "kind": "file" \| "section", "doc_type", "path", "line" }], "edges": [{ "from", "to", "type", "class", "path", "line" }], "cycles": [CycleComponent] }` |

Type definitions (Finding, ImpactEntry, StaleEntry, CycleComponent) are in
[data-model.md](../data-model.md). Sort orders:

- findings: (`path`, `line`, `rule`, `value`)
- impact entries: (`distance`, `address`)
- stale entries: (`dependent`, `dependency`)
- graph nodes: address; edges: (`from`, `type`, `to`)
- cycle components: smallest member address
