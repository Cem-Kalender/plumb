# Contract: MCP tools and guide additions (006)

Delta to 002's and 003's [mcp.md](../../003-agent-knowledge-access/contracts/mcp.md) and
[guide.md](../../003-agent-knowledge-access/contracts/guide.md). Caps, `limit`, the 40,000-character
JSON cap with whole-entry cuts and `omitted` counts apply unchanged (`crates/plumb/src/mcp/tools.rs`).

## Tools

| Tool | CLI | Parameters | Change |
|------|-----|------------|--------|
| `mentions` | `mentions` / `mentions --review` | `targets?`, `touched?`, `all?`, `review?: bool`, `limit?` | new `review`; `all` with `review` is an argument error, as the CLI's exit 2; results gain the fields of contracts/cli.md; capped lists add `undefined`, `ambiguous_keys`, `unused_notlinks`, `lines` |
| `mentions_apply` (new) | `mentions --apply -` | `decisions: [{ from, to, text, decision: "accept"\|"reject", type?, reason? }]` (min 1) | builds the review file (header + one line per item, in the given order) and runs apply; result as the CLI's |
| `notlink` (new) | `notlink` | `from`, `to`, `text`, `reason`; or `prune: true`; or `normalize: true` | as the CLI |
| `link`, `impact`, `requirements`, `stale`, `ack`, `escalate`, `coverage` | as before | addresses may be entry addresses (US6) | descriptions mention `<doc-id>@<key>` only when the schema enables entries |

The MCP `impact` and `requirements` tools follow spec FR-025 (b): a malformed `plumb.notlinks`
line sets `complete: false` and appears in `notlinks_problems`; the tool result is not an error.
The MCP `mentions`, `status` and `mentions_apply` tools follow FR-025 (a): the input error
`notlinks` is reported as for other input errors, with the result still included.

`mentions_apply` never fills a decision: an item without `decision` is a JSON-schema validation
error of the tool input; `decision: null` is not allowed by the input schema.

Descriptions (fixed text plus schema names, Principle II):
- `mentions_apply`: "Applies your reviewed decisions on suggestions from `mentions` with
  `review: true`: each `accept` (with a reference type) declares the reference, each `reject`
  (with a reason) records that the text is not a link. Nothing is linked without an accept.
  Refused as a whole when any item is invalid or out of date."
- `notlink`: "Records that one mention is not a link, with a reason, so it is no longer
  suggested."

Guidance (`guidance` field, 002 rules): `mentions` with unlinked > 0 or open undefined
citations of advisory numberings → `link-mentions` (this is the MCP tool's guidance, not
`plumb status`'s next step, which ignores undefined citations, FR-036), message names the review workflow (`mentions` with `review`, then
`mentions_apply`); `mentions_apply` refused → `fix-review` with the refused lines.

## Guide sections (FR-047)

Added to the generated guide (`plumb guide`, the skill, the host-neutral copy), schema-derived
parts in angle brackets:

1. **Onboarding an existing knowledge base**: include the instruction files (they need
   frontmatter, ID and type, like every document); run `plumb mentions --review > review.jsonl`; decide
   every line: `accept` with a type when the text depends on or refers to the item (hard or soft
   by 002's rule), `reject` with a reason otherwise; never reject to silence a real dependency;
   `plumb mentions --apply review.jsonl`; `plumb validate`; `plumb lock`.
2. **Not a link**: `plumb notlink …` for one mention; records apply while the mention exists;
   `plumb notlink --prune` after edits.
3. **Numbered items** (only when `[numberings]` exist): per numbering its description, pattern,
   registers and whether undefined citations are findings; how to cite (`ADR-12`) and, with
   entries, how to address (`decisions@ADR-12`).
4. **plumb's block in instruction files**: never edit between plumb's markers; write your text
   above it; keep frontmatter first.

`guide --check` and `plugin --check` cover the new text; byte-identical for the same inputs.
