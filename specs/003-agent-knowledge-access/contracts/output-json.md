# Contract: JSON output changes in 003

Delta to [001's](../../001-plumb-consistency-cli/contracts/output-json.md) and
[002's](../../002-agent-context/contracts/output-json.md) output-json contracts. All changes are
additive within `plumb_format: 1` (Principle IV): three new commands, new fields, a new next-step
kind `link-mentions`. Consumers that switch exhaustively on `next_step.kind` must handle it
(changelog). JSON Schema files are generated into `schemas/` and checked by the existing test
(FR-035). Type definitions: [data-model.md](../data-model.md).

## New results

| Command | Schema file | `result` |
|---------|-------------|----------|
| `mentions` | `schemas/mentions.schema.json` | `MentionsResult`: `{ "scope", "entries": [Mention], "unused_markers": [UnusedMarker], "ambiguous_names": [AmbiguousName], "counts": { "unlinked", "linked", "marked" }, "config": { "addresses", "terms", "names" }, "graph_findings", "refused" }` |
| `coverage` | `schemas/coverage.schema.json` | `CoverageResult`: `{ "request", "from_count", "to_count", "covered_count", "uncovered_count", "uncovered": [CoverageEntry], "covered": [CoveredEntry] \| null, "graph_findings", "covers": "declared", "refused" }` |
| `ref-profile` | `schemas/ref-profile.schema.json` | `ProfileResult`: `{ "ref_types": [RefTypeProfile], "suggestions": [ConstraintSuggestion], "graph_findings", "refused" }` |

`Mention`: `{ "path", "line", "column", "source", "target", "kind": "address" | "name" | "term",
"text", "status": "unlinked" | "linked" | "marked", "ref_type": string | null, "link_command",
"marker" }`.

Example (`plumb mentions --format json` on the invoicing fixture with the naming text):

```json
{
  "plumb_format": 1,
  "command": "mentions",
  "complete": true,
  "result": {
    "scope": { "targets": [], "touched": false, "all": false },
    "entries": [
      {
        "path": "procedures/dunning.md", "line": 24, "column": 18,
        "source": "proc-dunning#step-2", "target": "rule-payment-terms#standard-term",
        "kind": "address", "text": "rule-payment-terms#standard-term", "status": "unlinked",
        "ref_type": null,
        "link_command": "plumb link proc-dunning#step-2 '<requires|uses-term|see-also>' rule-payment-terms#standard-term",
        "marker": "<!-- plumb:mention rule-payment-terms#standard-term -->"
      }
    ],
    "unused_markers": [],
    "ambiguous_names": [],
    "counts": { "unlinked": 1, "linked": 0, "marked": 0 },
    "config": { "addresses": null, "terms": null, "names": [] },
    "graph_findings": 0,
    "refused": null
  },
  "errors": []
}
```

`complete` is `false` when `graph_findings > 0` (declared items are missing from the graph, so
mentions of them or paths through them may be missing; Principle III), as for `graph`.

## Changed results (additive fields)

| Command | Added |
|---------|-------|
| `impact` | `mentions: [Mention]` — unlinked mentions, in other documents, of the queried items and of every listed dependent (`target` names the item; empty when none); `covers: "declared"`. |
| `requirements` | `mentions: [Mention]` — unlinked mentions in the queried items' own text; `covers: "declared"`. |
| `stale` | `covers: "declared-hard"`. |
| `status` | `mentions: { "touched": n, "corpus": n }`; `next_step.kind` may be `link-mentions`. |
| `graph` | nodes: `fields` — object of declared field values (string or array of strings) for file nodes, `null` for sections. |
| `hook claude post-edit` | unchanged shape; the text in `claude.hookSpecificOutput.additionalContext` gains the mention block. |

## Sort orders (additions)

- mentions: (`path`, `line`, `column`, `target`)
- unused markers: (`path`, `line`)
- ambiguous names: (`name`, `field`)
- coverage `uncovered` / `covered`: `address`
- profile: reference types by name; pairs by (`from_type`, `to_type`); examples by (`from`, `to`);
  suggestions by (`ref_type`, `from`, `to`, `rule`) with `rule` order `forbid`, `min`, `max`
- graph `fields` keys: field name, byte order
