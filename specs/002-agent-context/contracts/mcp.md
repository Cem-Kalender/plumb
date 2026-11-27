# Contract: `plumb mcp`

Covers FR-040–FR-044. Implementation decision: research R1 (hand-written, no SDK). Protocol
facts used are from the MCP specification revisions `2025-06-18`/`2025-11-25` and Claude Code's
`mcp` documentation (checked 2026-11-27).

## Transport and lifecycle

- `plumb [--root <dir>] mcp`, started by the client; stdio; one JSON-RPC 2.0 message per line
  (UTF-8, `\n`). stdout carries protocol messages only; stderr carries diagnostics.
- The server exits 0 when stdin closes. It keeps no state across sessions and opens no port.
- Root: `--root` as given in the configuration; relative values resolve against
  `CLAUDE_PROJECT_DIR` when set, else the start directory (FR-044). A root that cannot be
  resolved does not stop the server: every tool result reports the error with `cwd` and
  `resolved` (FR-030).

## Methods

| Method | Behavior |
|--------|----------|
| `initialize` | Responds with `protocolVersion: "2025-11-25"` (pinned), `capabilities: {"tools": {"listChanged": true}}`, `serverInfo: {"name": "plumb", "version": <crate version>}`, and `instructions`: two fixed sentences (use `requirements` before changing an item; call `check` before finishing). |
| `notifications/initialized` | Accepted, no response. |
| `ping` | Empty result. |
| `tools/list` | The tool definitions below, in the order listed; no pagination. |
| `tools/call` | Runs the tool (below). |
| other requests | JSON-RPC error `-32601` (method not found), never a hang or an exit. This includes `server/discover`, which Claude Code 2.1.332 sends before `initialize` (a 2026-07-28 probe); the `-32601` reply makes it fall back to `initialize` with `2025-11-25` (research R1, spike T004). Malformed JSON: `-32700`; a message that is not a JSON-RPC request: `-32600`. `tools/call` with an unknown tool name or with `params` that are not `{name, arguments}`: `-32602`. **Argument errors are tool results**, not protocol errors (see "Argument errors"). |

Server → client: `notifications/tools/list_changed` when, at the start of a `tools/call`, the BLAKE3
hash of the normalized `plumb.toml` differs from the one the current tool list was built from; the
call itself then runs with the new schema (FR-043).

## Tools

| Tool | Equivalent CLI | Parameters (JSON Schema) | Writes |
|------|----------------|--------------------------|--------|
| `status` | `status` | `address?`, `limit?` | — |
| `check` | `check` | `address?`, `limit?` | — |
| `validate` | `validate` | `path?`, `limit?` | — |
| `impact` | `impact` | `target`, `changed?: bool`, `soft?: bool`, `limit?` | — |
| `requirements` | `requirements` | `target`, `soft?: bool`, `limit?` | — |
| `stale` | `stale` | `address?`, `limit?` | — |
| `ack` | `ack` | `dependent`, `dependency`, `origin?`, `reason`, `caveat?` | `plumb.acks`, `plumb.escalations` |
| `escalate` | `escalate` | either {`dependent`, `dependency`, `origin?`} or {`finding`: {`path`, `rule`, `value`}}; `question` | `plumb.escalations` |
| `new` | `new` | `doc_type` (enum from schema), `title`, `id?` | new `.md` |
| `link` | `link` | `source`, `ref_type` (enum from schema), `target` | one `.md` |
| `rename_id` | `rename-id` | `old`, `new` | as CLI |
| `lock` | `lock` | — | `plumb.lock`, `plumb.snapshot` |

`address` narrows a result to entries whose dependent, dependency or address equals the address
or lies inside it (a file ID includes its sections); entries without an address (findings) are
kept. `path` (validate) keeps findings in that file or below that directory. Narrowing is not
truncation: counts, `exit_code` and `guidance` describe the whole result. `limit` caps each list
(entries beyond it are counted in `omitted`, with `truncation`).

`escalate` takes either `dependent` + `dependency` (+ `origin` for a passed-on pair) or
`finding: {path, rule, value}`, and always `question`; its input schema lists all of them as
optional properties except `question` (a top-level `oneOf` is not accepted by every client), and
the server checks the combination.

### Argument errors (US6b, lead decision)

MCP `2025-11-25` recommends reporting input validation errors as tool execution errors, so the
model sees them and can correct the call (it reads tool results, not JSON-RPC errors). An
unknown argument, a wrong type, a missing required argument, `limit < 1`, a malformed `finding`
or a wrong `escalate` combination is a tool result with `isError: true`:
`structuredContent` = the envelope of a usage error (`command` = the CLI command, `complete:
false`, `result: null`, one error `{kind: "usage", code: "invalid-argument", message}` whose
message names the argument), `exit_code: 2`, `guidance` (`fix-error`: correct the arguments as
`errors` says, then call the tool again); `content[0]` = `error (usage): <message>` and the
next-step line. Values are not checked against the schema's enums: the command refuses an
unknown document or reference type itself, with a suggestion (exit 1).

**Descriptions** (research R12): fixed text per tool saying what it does and when to call it
(e.g. `requirements`: "Call before changing a section: lists what it must stay consistent with,
with the text of each direct requirement."; `ack`: "Only when the dependent still holds as
written. Never to get past `check`."; `escalate`: "When the decision belongs to the user: a change
contradicts a requirement, a dependency change looks wrong, or it would revert someone else's
change."). Schema-derived parts: `doc_type` and `ref_type` are `oneOf` of
`{"const": <name>, "description": <schema description> (+ " Hard: changes to the target must be
reviewed." / " Soft: informational.")}`. Byte-identical for the same schema and plumb version.

## Results

Claude Code (2.1.332) passes **only `structuredContent`** to the model, serialized as JSON text; the
`content` blocks are not shown to it (research R11, spike T004). So `structuredContent` carries
everything the agent needs, and `content` repeats it as text for clients that read `content`.
Nothing may exist only in `content`.

```json
{
  "content": [
    { "type": "text", "text": "<the CLI's text output, capped at 9,000 characters>" },
    { "type": "text", "text": "<structuredContent, serialized>" }
  ],
  "structuredContent": {
    "plumb_format": 1, "command": "status", "complete": true, "result": {}, "errors": [],
    "exit_code": 0,
    "guidance": { "kind": "review", "message": "…", "command": "…" },
    "truncation": { "truncated": true, "omitted": 12, "full_command": "plumb stale" }
  },
  "isError": false
}
```

- `structuredContent` is the CLI's `--format json` envelope plus:
  - `exit_code`: the code the CLI would return;
  - `guidance`: the next step / decision guidance the text rendering shows (`{kind, message,
    command|null}`, the `NextStep` shape of data-model.md; for `status` equal to
    `result.next_step`), present on every tool result;
  - `truncation` (only when the result was capped): `truncated: true`, `omitted` (number of entries
    left out, also per list inside `result` as `omitted`) and `full_command` (the CLI command that
    returns everything, or the narrowing hint).
  The envelope's `result` already carries the old → new texts (stale, status, requirements), so
  they reach the model; the text rendering may shorten them, `structuredContent` does not (except
  by whole-entry truncation below).
  - `version_mismatch` (only with `--expect-version` differing from the running binary, FR-046):
    `{message, expected, running}`, the **first** field of `structuredContent` (the model reads
    it before the result); the rest of `structuredContent` is unchanged.
- `outputSchema` in `tools/list` is the command's committed JSON Schema extended by `exit_code`,
  `guidance`, `truncation` and `version_mismatch`; its `result` also admits `null` (a run that
  produced no result: exit 2 or 3).
- `content[0]` is the CLI's text output for the entries `structuredContent` keeps, then 001's
  truncation notice when entries were left out (`plumb: list truncated, <n> more entries omitted.
  Full list: <full_command>`), then the next-step line `plumb: next step (<kind>): <message>`
  (and `` (`<command>`) `` when there is one); with a version mismatch the mismatch line comes
  first. Capped at 9,000 characters (lines clipped at 500 characters, whole entries dropped from
  the end and counted in the notice). Entries are the CLI's entry lines with their continuation
  lines (indented by two spaces); for `status` and `check`, whose text is not entries-first, a
  narrowed or cut result drops every entry line that names an address or path the cut
  `structuredContent` lacks. Nothing is in `content[0]` that `structuredContent` lacks.
  `content[1]` is `structuredContent` serialized, for clients that ignore `structuredContent`.
- `isError` is `true` only for exit codes 2, 3 and 5. Negative results (1), no baseline (4) and
  waiting on the user (6) are ordinary results.
- Size (FR-042a, research R11): the **40,000-character cap applies to the serialized
  `structuredContent`**. Above it, `result` lists are cut at whole entries (never inside an entry)
  until the serialized form fits, with per-list `omitted` counts and the `truncation` object;
  `truncation.full_command` and `guidance` say how to narrow the call (`address`, `limit`).
  `content[1]` is the same cut object. Never silent.
- Write tools write exactly what the CLI writes (same `EditPlan`, same atomic writes).

### Guidance (fixed rule, from the exit code and the result)

| Tool / outcome | `kind` | `message` (summary) | `command` |
|---|---|---|---|
| any, exit 2 | `fix-error` | correct the arguments as `errors` says, call again | — |
| any, exit 3 | `fix-error` | fix the schema or corpus-root error, call again | — |
| any, exit 5 | `fix-error` | fix the input errors, call again | — |
| any, exit 4 | `lock` | no baseline: call `lock` | `plumb lock` |
| `status` | `result.next_step` | | |
| `check` complete / waiting (6) / blocked (1) | `lock` / `wait-on-user` / `review` | lock / finish and tell the user, do not lock / resolve the listed items | `plumb lock` / — / `plumb check` |
| `validate` findings / none | `fix-findings` / `none` | fix each finding as its `fix` says | `plumb validate` / — |
| `impact`, `requirements` refused | `fix-error` | correct the target as `result.refused.fix` says | — |
| `impact` dependents / none | `review` / `none` | after changing the target, review each dependent | — |
| `requirements` entries / none | `review` / `none` | keep the change consistent; if it contradicts one, ask the user first | — |
| `stale` unresolved / none | `review` / `none` | update, or ack when it still holds | `plumb stale` / — |
| `ack`, `escalate`, `new`, `link`, `rename_id` refused | `fix-error` | see `result.refused` | — |
| `ack` done | `none` | acknowledged | — |
| `escalate` done | `wait-on-user` | tell the user the question when finishing; nothing is locked until the user decides | — |
| `new` with `fill_in`/`constraints` | `fix-findings` | fill in, then validate | `plumb validate` |
| `new`, `link`, `rename_id` done | `none` | written / nothing to change | — |
| `lock` refused / refused only by escalated items / written | `review` / `wait-on-user` / `none` | review the unresolved dependents, fix the findings / every open item is escalated: finish and tell the user the questions, do not lock / locked | `plumb stale` / — / — |

When lists were cut, the message adds how to narrow the call (`address`, `path`, `limit`) and
the command that returns everything. The exact texts are in `crates/plumb/src/mcp/tools.rs`
and the session goldens (`tests/fixtures/mcp/`).

## Tests

A recorded session (requests in, responses out) per tool on fixture corpora, compared byte for
byte; equality of `structuredContent` (minus `exit_code`, `guidance`, `truncation`) with the CLI's
JSON for the same input (SC-017); every fact in `content[0]` also present in `structuredContent`;
a `server/discover` request answered with `-32601`; a schema change mid-session producing
`notifications/tools/list_changed`; a root error reported in every tool result; argument errors
as `isError` results; `--expect-version` (crates/plumb/tests/cli_version.rs).
