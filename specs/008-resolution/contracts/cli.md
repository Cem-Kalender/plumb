# Contract: commands, output, findings, refusal codes, guide text

Delta to 006's and 007's cli contracts. No command, argument or exit code is added.

## US1: ambiguous paths

`mentions` (all modes, MCP) result member, omitted when empty, sorted by (`path`, `line`,
`column`); candidates sorted by `path`:

```json
"ambiguous_paths": [
  { "path": "services/billing/CLAUDE.md", "line": 7, "column": 12,
    "source": "billing-instructions#layout", "text": "CLAUDE.md",
    "candidates": [
      { "path": "CLAUDE.md", "address": "agent-claude",
        "link_command": "plumb link billing-instructions#layout see-also agent-claude" },
      { "path": "services/billing/CLAUDE.md", "address": "billing-instructions", "link_command": null } ] }
]
```

`counts.ambiguous_paths` counted over the request's scope, like `counts.undefined`. Narrowing (`<target>…`, `--touched`) by mentioning item.
Text: `Ambiguous path <path>:<line>:<column> <text> (<source>): <candidate paths, comma-separated>`.

## US2: unresolved paths

```json
"unresolved_paths": [
  { "path": "CLAUDE.md", "line": 14, "column": 4, "source": "agent-claude#layout",
    "text": "Docs/Decisions.md", "status": "open", "hint": "docs/decisions.md",
    "notlink_command": "plumb notlink agent-claude#layout path: --text Docs/Decisions.md --reason '<why>'" }
]
```

Sorted by (`path`, `line`, `column`); open ones (`--all` adds dismissed); narrowing by mentioning item; never in `impact`/`requirements`
lists; `counts.unresolved_paths` (open), `counts.unresolved_dismissed`, counted like `counts.undefined`;
`notlink_command` `null` under `"finding"`. Text: `Unresolved path <path>:<line>:<column> <text>
(<source>)[; closest: <hint>]`.

- **`plumb.notlinks` / `plumb notlink`**: `to` may be `path:`; key (`from`, `path:`, `text`). Refused
  with 006's "not a current unlinked mention" code when no such unresolved path exists; under
  `"finding"` with `notlink.strict-paths` (exit 1).
- **Review**: per open unresolved key one line `{"from", "to": "path:", "text", "kind":
  "unresolved", "locations", "decision": null}` (advisory only); `--apply`: reject records it,
  accept is `review.accept-unresolved`, any such line under `"finding"` is `review.strict-paths`.
  Precedence: `review.header`, `review.malformed`, `review.strict-numbering`, `review.strict-paths`,
  then 006's order with `review.accept-unresolved` directly after `review.accept-undefined`.

## US1 and US2: `status` and post-edit hook

`status` `result.mentions.ambiguous_paths` and `.unresolved_paths`, each `{ "touched", "corpus" }`,
omitted when both zero; text line `Paths: <u> unresolved and <a> ambiguous in touched files, <U>
and <A> in the corpus` after the undefined-citations line, only when non-zero; never `next_step`.
The post-edit hook lists the edited file's unresolved, then ambiguous paths after its undefined
citations, under the same cap. Each story adds its own member and count.

## US3, US4: mentions output

Ambiguous keys stay in `ambiguous` (006). `ambiguous_names` keeps one entry per source (spec
FR-031); the heading source's entry has `field` `#heading`, `documents` `[]` and `sections`:

```json
{ "name": "Archive rules", "field": "#heading", "documents": [],
  "sections": ["policy-archive#rules", "policy-ledger#rules"] }
```

## Findings

| Rule | Story | When | Path, line | Value |
|------|-------|------|------------|-------|
| `path.unresolved` | US2 | unresolved path, `unresolved_paths = "finding"` | occurrence | path as written |
| `path.ambiguous` | US2 | ambiguous path, same | occurrence | path as written |
| `numbering.unknown-bind` | US3 | empty `binds` region | `plumb.toml`, 1 | entry |
| `citation.ambiguous` | US3 | ambiguous key of an `ambiguous = "finding"` numbering | occurrence | key as written |

All errors, sorted with other findings, escalatable. `path.unresolved`: "`<path>` names no file of
the corpus" (+ hint), fix "correct the path, or create the file". `path.ambiguous`: "`<path>` names
this file first and another file further out: <path>" (several: "other files further out:
<paths>"), fix "write the path from the corpus root
with `/` or relative to this file with `./`, or name the meant document with a mention marker in
the same block". US3 texts: contracts/schema-toml.md.

## JSON Schemas

Rule-code enumerations gain the four codes; `mentions`, `mentions-review`, `mentions-apply`,
`status`, `notlink` and hook schemas gain the optional members, kind `unresolved` and the refusal
codes; format 1. Each story regenerates the schemas for what it adds.

## Guide text (only for declared keys)

- `path_roots`: 007's "Paths in sub-projects" unchanged.
- `unresolved_paths = "finding"` (US2): `## File paths` directly after "Unlinked mentions" (always
  present; so before "Paths in sub-projects" when that exists): "A file path that names no file of the knowledge base (`path.unresolved`),
  or that names this file itself first and another file further out (`path.ambiguous`), is a
  validation error. Correct the path, write it from the root with `/` or relative to the file with
  `./`, or name the meant document with a mention marker in the same block: `<!-- plumb:mention
  <id> -->`."
- `binds` (US3, as the numbering's last line, after `- Definitions only in:` when present): `- Binds: <entries as code spans,
  sorted>. In these regions this numbering's keys are the ones meant; the nearest binding wins.`
- `ambiguous = "finding"` (US3, directly after the numbering's `- Undefined citations:` line): `- A
  citation that matches several definitions is a validation error; write the entry or section
  address.`
- `{ headings = true }` (US4): `mention_kinds` lists `configured name`, and the "usually `<type>`
  for IDs" text adds " and names", only when a `field` source exists; `mention_kinds` adds `section title` after it (e.g. "a
  document, section, section title or numbered key"); unchanged without a headings entry.
- `code_spans = true` (US4): "What plumb's results cover" adds "A code span that holds exactly an
  ID, a key, a name or a term counts as text naming it."

## Version

0.1.7; generated hook and MCP commands carry `--expect-version 0.1.7`.
