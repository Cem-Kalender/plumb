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
| other requests | JSON-RPC error `-32601` (method not found), never a hang or an exit. This includes `server/discover`, which Claude Code 2.1.332 sends before `initialize` (a 2026-07-28 probe); the `-32601` reply makes it fall back to `initialize` with `2025-11-25` (research R1, spike T004). Malformed JSON: `-32700`; invalid params: `-32602` with the offending parameter. |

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

`address` narrows a result to entries whose dependent, dependency or target equals the address or
lies inside it; `limit` caps each list (entries beyond it are counted in `omitted`).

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
- `outputSchema` in `tools/list` is the command's committed JSON Schema extended by `exit_code`,
  `guidance` and `truncation`.
- `content[0]` is the CLI's text rendering (9,000-character cap with 001's truncation notice); it
  says the same as `structuredContent` (guidance, truncation, how to get the rest) in text.
  `content[1]` is `structuredContent` serialized, for clients that ignore `structuredContent`.
- `isError` is `true` only for exit codes 2, 3 and 5. Negative results (1), no baseline (4) and
  waiting on the user (6) are ordinary results.
- Size (FR-042a, research R11): the **40,000-character cap applies to the serialized
  `structuredContent`**. Above it, `result` lists are cut at whole entries (never inside an entry)
  until the serialized form fits, with per-list `omitted` counts and the `truncation` object;
  `truncation.full_command` and `guidance` say how to narrow the call (`address`, `limit`).
  `content[1]` is the same cut object. Never silent.
- Write tools write exactly what the CLI writes (same `EditPlan`, same atomic writes).

## Tests

A recorded session (requests in, responses out) per tool on fixture corpora, compared byte for
byte; equality of `structuredContent` (minus `exit_code`, `guidance`, `truncation`) with the CLI's
JSON for the same input (SC-017); every fact in `content[0]` also present in `structuredContent`;
a `server/discover` request answered with `-32601`; a schema change mid-session producing
`notifications/tools/list_changed`; a root error reported in every tool result.
