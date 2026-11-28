# Contract: MCP changes in 003

Delta to [002's mcp.md](../../002-agent-context/contracts/mcp.md); protocol, lifecycle, results,
caps, argument errors and guidance rules are unchanged. Covers FR-013, FR-020, FR-025, FR-026,
FR-034.

## New tools (appended to `tools/list`, in this order)

| Tool | Equivalent CLI | Parameters (JSON Schema) | Writes |
|------|----------------|--------------------------|--------|
| `coverage` | `coverage` | `from`, `to`: `{ doc_types?: [enum of doc types], kind?: "file"\|"section"\|"any", where?: [{ field: string, op: "="\|"!=", value: string }] }`; `via?: [enum of ref types + "class:hard", "class:soft"]`; `direction?: "upstream"\|"downstream"`; `max_depth?: integer ≥ 1`; `covered?: bool`; `limit?` | — |
| `mentions` | `mentions` | `targets?: [string]`, `touched?: bool`, `all?: bool`, `limit?` | — |
| `ref_profile` | `ref-profile` | `ref_type?: enum of ref types` | — |

`from` and `to` are required for `coverage` (an empty object selects every node). Enum entries
carry the schema description (002 rule: `oneOf` of `{const, description}`; reference types with the
hard/soft sentence). `where.field` is a string without `=`; the command refuses unknown fields (exit 1,
`fix-error`). The tool passes each condition to the command as `--from-where-eq` /
`--from-where-ne` (or the `--to-` forms; contracts/cli.md), so a value may contain `=` or `!=`.
`via`, when given, must name at least one reference type or class: `via: []` is an argument
error (exit 2, `isError`, usage envelope with code `invalid-argument`), not the default; omit
`via` for `class:hard`.

**Descriptions** (fixed text plus schema-derived enums; golden-tested):

- `coverage`: "Answers 'which X have no path to (or from) any Y' in one call: X and Y by document
  type, node kind and frontmatter field values, over the reference types you choose. Use it for
  coverage questions (e.g. steps backed by no regulation, sections carried out by no procedure)
  instead of many impact or requirements calls. Covers declared references only."
- `mentions`: "Lists text that names a document, section, configured name or defined term without
  a declared reference. For each one: declare the reference with `link` when the text depends on or
  refers to it, or mark it as a plain mention with the given marker. Advisory: never blocks."
- `ref_profile`: "Shows which (source type → target type) pairs occur per reference type, with
  counts and examples, and suggests constraints to copy into plumb.toml. Use before writing or
  reviewing constraints, and after importing material. Never writes."

`initialize.instructions` gains one sentence: "For 'which X have no path to any Y' questions call
coverage; impact, requirements and stale cover declared references only."

## Changed tools

| Tool | Change |
|------|--------|
| `impact` | `structuredContent.result` gains `mentions` and `covers` (output-json.md). |
| `requirements` | Same. |
| `stale` | `covers`. |
| `status` | `mentions` counts; `guidance` may be `link-mentions`. |

## Guidance (additions to 002's table)

| Tool / outcome | `kind` | `message` (summary) | `command` |
|---|---|---|---|
| `coverage` refused | `fix-error` | correct the selector as `result.refused.fix` says | — |
| `coverage` uncovered > 0 / none | `none` / `none` | the uncovered items are the answer; covers declared references only | — |
| `mentions` unlinked > 0 | `link-mentions` | link each one when the text depends on or refers to the target, else mark it; advisory | `plumb mentions` |
| `mentions` none | `none` | no unlinked mentions | — |
| `ref_profile` suggestions > 0 / none | `none` | suggestions are text to propose to the user; plumb never applies them | — |
| `impact`, `requirements`, `stale` (every outcome that has a result; refusals and argument errors omit the sentence) | as 002 | 002's message + the declared-only sentence (+ "N unlinked mention(s) listed" when `mentions` is non-empty) | as 002 |
| `status` next step `link-mentions` | `link-mentions` | `result.next_step` | `plumb mentions --touched` |

## Size

`coverage.uncovered`, `coverage.covered`, `mentions.entries`, `impact.mentions`,
`requirements.mentions` and `ref_profile.ref_types[].pairs` are lists cut at whole entries under
002's 40,000-character rule, with per-list `omitted` and the `truncation` object; `limit` caps each.
Counts (`uncovered_count`, `counts`) always describe the whole result.

`ref_profile` is cut by its own rule: every reference type entry stays with its `total`; its
`pairs` are cut at whole pairs with `omitted: {"pairs": n}` in that entry; `suggestions` are cut
first (whole suggestions, `result.omitted.suggestions`): the budget goes to pairs, taken
round-robin over the reference types (the first pair of each, then the second, …), then to
suggestions in order. The text shows exactly the kept pairs and suggestions, cut again in the same
order to the 9,000-character text cap; the truncation notice counts every entry left out.

## Tests

Recorded sessions per new tool on the invoicing and NIST-like fixtures; `structuredContent` equals
the CLI's JSON (minus `exit_code`, `guidance`, `truncation`); tool-list golden with the new tools and
enums; a cut coverage result on the generated corpus with `limit`.
