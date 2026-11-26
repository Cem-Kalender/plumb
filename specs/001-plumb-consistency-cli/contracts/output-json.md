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

Each `errors` entry is an object with these fields, in this order. All are always present;
optional ones are `null` when not applicable (full definition: OutputError in
[data-model.md](../data-model.md)):

| Field | Required | Meaning |
|-------|----------|---------|
| `kind` | yes | `schema`, `no-corpus` (exit 3: no `plumb.toml` found); `input`, `lock` (exit 5). `usage` is reserved (exit 2). |
| `path` | no | Corpus-relative path; `null` for `no-corpus` and `usage`. |
| `line` | no | 1-based line, when known. |
| `key` | no | Dotted `plumb.toml` key (schema errors). |
| `code` | no | Stable machine-readable category (schema errors), e.g. `missing-key`. |
| `message` | yes | Human-readable, deterministic text without absolute paths. |

Object keys appear in a fixed order. Arrays are sorted as stated. No timestamps, absolute paths or
environment data.

## Results

| Command | `result` |
|---------|----------|
| `validate` | `{ "findings": [Finding], "cycles": [CycleComponent], "counts": { "<rule>": n }, "files": n }` — `files` is the number of corpus files validated; `cycles` lists every cyclic component, allowed ones included (`allowed: true`, no finding) |
| `impact` | `{ "changed": [Address], "direct": [ImpactEntry], "transitive": [ImpactEntry], "soft": [ImpactEntry], "cycles": [CycleComponent], "target": string, "soft_requested": bool, "validation_findings": n, "refused": TargetError \| null }` — `changed` holds the target, its enclosing sections and its file (for a file target, the file and all its sections), never listed as dependents; `soft` is empty unless `soft_requested`; `cycles` lists the components containing an affected address. Additive (format 1): `target` (as given, after a path relative to the working directory is made corpus-relative), `soft_requested`, `validation_findings` (findings in the corpus: references with findings are not in the graph, so dependents may be missing), `refused` (set when the target is unknown, ambiguous, deleted, malformed or a file without a usable ID; all lists are then empty). `TargetError` is `{ "rule", "value", "message", "fix", "suggestion"? }` with a finding's rule codes and meaning, without a location. With `--changed` (additive): `changed_against` = `committed`, `explicit` or `none` (the post-edit adapter's no-lock fallback); absent otherwise |
| `stale` | `{ "baseline": "committed" \| "explicit" \| null, "entries": [StaleEntry], "counts": { "unresolved": n, "updated": n, "acknowledged": n } }` — `baseline` is `null` without a baseline (exit 4). `StaleEntry` is `{ "dependent", "dependency", "baseline_fp", "current_fp", "status" }`; `current_fp` is the string `deleted` for a deleted dependency |
| `lock` | `{ "written": bool, "check": "match" \| "mismatch" \| null, "refused_by": { "findings": [Finding], "unresolved": [StaleEntry] }, "untouched_findings": n, "untouched": [Finding] }` — `refused_by.findings` are the findings in touched files; `untouched` (additive in format 1) lists the findings in untouched files that are reported without blocking (FR-024), `untouched_findings` is their number. With `--check`, `written` is false and the lists are empty |
| `ack` | `{ "added": [Ack], "pruned": [Ack], "normalized": bool, "refused": { "code", "message" } \| null }` — `Ack` is `{ "dependent", "dependency", "fp", "reason" }`; `normalized` is true when `--normalize` rewrote the file; `refused` is additive in format 1 (codes in contracts/cli.md) |
| `hook claude post-edit` / `hook claude stop` (`--format json`) | `{ "claude": object \| null, "truncated": bool, "omitted": n }` — `claude` is null when nothing would be printed |
| `new` / `link` / `rename-id` | `{ "edits": [{ "path": RelPath, "kind": "create" \| "modify" }], "refused": Refusal \| null }` — `edits` lists every written path, sorted, `plumb.lock` and `plumb.acks` included; it is empty when nothing changes (an existing link), when refused, and when the write failed (exit 5; nothing was written). If a rename fails partway (rare), `edits` lists exactly the paths that were replaced and `errors` names the rest. `Refusal` has a finding's fields (`rule`, `path`, `line`, `value`, `message`, `fix`, `suggestion`?, `related`); `path` and `line` are `null` when the problem is in a command argument rather than in a file. Additive for `new` (format 1): `id`, `fill_in` (required fields left empty for the user), `constraints` (descriptions of `min` constraints the new document does not meet yet). |
| `guide` | `{ "path": RelPath, "check": "match" \| "mismatch" \| null }`; `check` is `null` when the guide was written. `path` is relative to the corpus root, with leading `..` segments when an explicit `--out` lies outside it. |
| `graph` | `{ "nodes": [{ "address", "kind": "file" \| "section", "doc_type", "path", "line", "parent" }], "edges": [{ "from", "to", "type", "class", "path", "line" }], "cycles": [CycleComponent], "findings": [Finding] }` — exactly the graph's nodes and edges (GraphExport in data-model.md): files with a usable, unambiguous ID and sections with an unambiguous anchor; declared references with a known type and a resolvable, unambiguous, non-self target. References and documents with findings are not included, so whenever validation reports findings `complete` is `false` (FR-039) and they are listed in `findings`. `doc_type` is `null` when the type is missing or not declared; `line` is 1 for a file and the heading line for a section. Containment is not a declared reference and not an edge: `parent` names the containing node (enclosing section or file; `null` for a file). Additive (format 1): `parent`, `findings`. |

`CycleComponent` is `{ "members": [Address], "example": [CycleStep], "allowed": bool,
"disallowed": [CycleStep] }` and `CycleStep` is `{ "from": Address, "to": Address, "kind":
"ref" | "contains", "type": string | null, "path": RelPath | null, "line": n | null }` (`type`,
`path` and `line` are null for containment steps). `disallowed` lists the component's internal
hard references whose type does not allow cycles; it is empty exactly when `allowed` is true.

Type definitions (Finding, ImpactEntry, StaleEntry, CycleComponent) are in
[data-model.md](../data-model.md). Sort orders:

- findings: (`path`, `line`, `rule`, `value`)
- impact entries: (`distance`, `address`)
- stale entries: (`dependent`, `dependency`)
- graph nodes: address; edges: (`from`, `type`, `to`), then source location (`path`, `line`)
- cycle components: smallest member address
