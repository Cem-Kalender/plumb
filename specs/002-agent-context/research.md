# Research: 002 agent context

Each entry: Decision, Rationale, Alternatives considered. 001's research (R1–R17 in
[../001-plumb-consistency-cli/research.md](../001-plumb-consistency-cli/research.md)) stays in
force; numbering here is new (R1–R14 of 002). Claude Code facts were checked against
code.claude.com on 2026-11-27 (pages: `hooks`, `plugins-reference`, `plugin-marketplaces`, `mcp`,
`settings-reference`, `permissions`); items marked **unverified** were not stated on those pages
and get a verification task. Local Claude Code: 2.1.332.

## R1. MCP server: hand-written JSON-RPC over stdio

- **Decision**: implement the MCP server by hand in the CLI crate (`crates/plumb/src/mcp/`):
  newline-delimited JSON-RPC 2.0 on stdin/stdout, synchronous, one request at a time, using the
  existing `serde_json`. Methods: `initialize`, `notifications/initialized`, `ping`, `tools/list`,
  `tools/call`; the server sends `notifications/tools/list_changed` (FR-043). Unknown methods get
  JSON-RPC error `-32601`. Nothing is written to stdout except protocol messages; diagnostics go
  to stderr.
- **Protocol version**: pinned to **`2025-11-25`**. `initialize` answers with `2025-11-25` whatever
  the client requests (the MCP version negotiation lets the client disconnect if it cannot use it).
  Claude Code supports `2025-11-25` and the newer `2026-07-28` (docs, `mcp` page). The tool-result
  fields used (`content`, `structuredContent`, `isError`, `outputSchema`) exist since `2025-06-18`.
  Bumping the pinned version is a deliberate change with golden updates.
- **Rationale**: the server needs five methods, no transport other than stdio, no sampling,
  resources or prompts. About 300 lines with serde types, fully deterministic and golden-testable
  as a byte stream. Principle VIII: no new dependency.
- **Spike T004, headless part (2026-11-27, Claude Code 2.1.332, stdio server from a `--plugin-dir`
  plugin)**: the client first sends a `server/discover` request (2026-07-28 probe, id
  `"server-discover-probe-1"`); our `-32601` reply makes it fall back to `initialize` with
  `protocolVersion "2025-11-25"`. Answering `2025-11-25` is accepted: server `connected`, then
  `notifications/initialized`, `tools/list`, tool listed as `mcp__plugin_<plugin>_<server>__<tool>`
  and callable. The 2025-06-18 fallback was not needed. Consequence for the server: unknown
  methods, including `server/discover`, MUST get `-32601` (a hang or a crash would break the
  fallback; product lead); the recorded-session goldens include this probe. Plugin MCP tools were deferred (the model
  loaded the tool with ToolSearch before calling it).
- **Alternatives**: the official Rust SDK `rmcp` 3.12 (default features pull `tokio`,
  `tokio-util`, `futures`, `uuid`, `chrono`, `base64`, `pastey`, `rmcp-macros`, plus `schemars`):
  an async runtime and roughly ten crates for a synchronous stdio loop, IDs and timestamps we
  must not emit, and API churn across majors. Rejected under Principle VIII; worth revisiting only
  if plumb ever needs HTTP transport or sampling.

## R2. Snapshot file format (`plumb.snapshot`)

- **Decision**: a line-oriented block format (contract: [contracts/files.md](contracts/files.md)):
  header line `plumb-snapshot 1`; per address, sorted by address in byte order, one line
  `@ <address> <fp>` followed by the text, every text line prefixed with `| ` (an empty line is
  written as `|`). Final newline; no other content.
- **Rationale**: a one-word change in a section becomes a one-line change in `git diff`, which a
  JSON-string-per-entry format cannot offer (it would replace a long escaped line). The `| `
  prefix makes parsing unambiguous for any text (including lines that start with `@`). Entries are
  regenerated, never hand-merged: conflicts are resolved by taking either side and re-running
  `plumb lock` (FR-015), so union-merge friendliness is not needed. Byte-identical regeneration
  follows from sorted addresses and normalized text.
- **Size**: estimated on the seed-1, 2,000-file generated corpus (001 R13) with plumb 001's graph
  export: 8,331 hard edges, **2,547** hard-target addresses (all sections; no file-level hard
  targets in the generator), **≈1.1 MB** of snapshot text with headers, next to a 1.96 MB
  `plumb.lock` and a 9.7 MB corpus. Overlap (nested targets, file targets) is accepted (spec
  clarification). The exact size is recorded in `docs/benchmarks.md` by the task that adds the
  snapshot benchmark.
- **Missing entries**: a hard reference added after the lock can point at an address without a
  snapshot entry; its old text is `Unavailable { no-entry }` (FR-018). **Confirmed** (clarify note):
  storing every node instead would roughly double the file for text nobody needs.
- **Alternatives**: JSON Lines with `text` as a JSON string (consistent with lock/acks but
  unreadable diffs); one file per address under a directory (thousands of files, noisy diffs);
  storing only fingerprints plus reading old text from git (forbidden: no git, Principle VIII).

## R3. Escalations file (`plumb.escalations`)

- **Decision**: JSON Lines exactly like `plumb.acks` (001 R4): header `{"plumb_escalations":1}`,
  one entry per line, fixed key order, canonical sort, `merge=union` recommended in
  `.gitattributes`. Pair entries:
  `{"dependent","dependency","fp","origin"?,"origin_fp"?,"question"}`; finding entries:
  `{"finding":{"path","rule","value"},"question"}`. Sort: pair entries first by
  (dependent, dependency, fp, origin, origin_fp), then finding entries by (path, rule, value).
- **Rationale**: identical merge and review properties to acknowledgements (FR-005); a reviewer
  sees each question as one diff line.
- **Alternatives**: storing escalations inside `plumb.acks` with a `kind` field (mixes two
  lifecycles; an ack is a claim, an escalation is a question); markers in the dependent file
  (would change source hashes and touch files).

## R4. Acknowledgements format version 2

- **Decision**: new optional keys `origin`, `origin_fp` (passed-on pairs) and `caveat`. Key order:
  `dependent`, `dependency`, `fp`, `origin`, `origin_fp`, `reason`, `caveat`; absent keys are
  omitted. The header is `{"plumb_acks":2}` exactly when at least one entry uses a new key,
  otherwise `{"plumb_acks":1}` (FR-053). Readers accept both; a version-1 header with a new key is
  `acks.malformed`. plumb 001 binaries reject version 2 files as malformed, which is loud
  (exit 5), not silent.
- **Rationale**: existing repositories see no diff until they use a new field.
- **Alternatives**: always writing version 2 (one-time header churn in every repo).

## R5. Passed-on review (FR-020–FR-024)

- **Decision**: computed in `plumb-core/src/stale.rs` after 001's direct pairs, with a worklist
  over `(intermediate, origin)` (algorithm in [data-model.md](data-model.md#passedon)). The
  recorded `dependency` of a passed-on pair is the address the dependent actually references
  (I, an enclosing section of I, or I's file), with `passed_on.reviewed = I`, so
  `plumb ack X --on <what X references>` works unchanged; `--origin <address>` selects among
  several origins and is required only when more than one exists.
- **Rationale**: matches the spec's scope decision (001/FR-015 scope); linear per origin; uses
  the existing reverse hard-edge index of impact.
- **Alternatives**: recording I itself as the dependency even when X references I's file (the
  ack command would name an address X never declared).

## R6. Old/new text rendering

- **Decision**: JSON carries both texts in full. Text output (`stale`, `check`, hooks) shows a
  line diff computed with a small in-house Myers diff over lines (O((N+M)·D)), with two lines of
  context, `-`/`+` prefixes, deterministic tie-breaking (deletions before insertions). Hook output
  applies 001's caps; a cut diff ends with the truncation notice naming `plumb stale --format json`.
- **Rationale**: advisory rendering only (Principle I allows it since it never affects a result);
  about 80 lines, no dependency.
- **Alternatives**: the `similar` crate (good, but a dependency for one function); showing both
  full texts (floods the 9,000-character hook budget).

## R7. Claude Code hooks: project directory, user-facing message

- **Facts** (verified, `hooks` page): command hooks get `CLAUDE_PROJECT_DIR` ("the project root
  where the session started", does not follow `cd`); hook input `cwd` follows `cd`; Stop input has
  `stop_hook_active` and `last_assistant_message`; Stop blocks with `decision: "block"` + `reason`;
  `systemMessage` is the universal "message shown to the user" field and arrives as an
  informational message in `--output-format stream-json`; consecutive Stop blocks are capped at 8
  (`CLAUDE_CODE_STOP_HOOK_BLOCK_CAP`), reset when a tool is called; PostToolUse
  `additionalContext` is capped at 10,000 characters per value (longer values are saved to a file
  and only 2,000 characters are shown).
- **Decision**:
  - Root resolution in `hook` adapters: a relative `--root` is resolved against
    `CLAUDE_PROJECT_DIR` when set, else against the process working directory, and errors say
    which (FR-029). Generated configurations pass `--root "${CLAUDE_PROJECT_DIR}/<corpus>"`
    explicitly, which also works for older plumb versions.
  - Stop outcome "complete": run lock; print `{"systemMessage": …}` only when there are new
    caveats, otherwise nothing. "Waiting on the user": print `{"systemMessage": "<questions and
    caveats>"}` with no `decision`, so the stop proceeds and the agent's final message stays
    (FR-012). "Blocked": `{"decision":"block","reason":…}` (+ `systemMessage` for new caveats is not
    sent while blocked).
  - Keep the 001 caps (9,000 characters of text per field, whole-entry truncation).
- **Spike T003, headless part (2026-11-27, Claude Code 2.1.332, plugin via `--plugin-dir`, agent
  ran `cd sub && pwd`)**: (a) the stop proceeds: one Stop invocation (`stop_hook_active: false`),
  result `success`, 2 turns. (c) the `systemMessage` appears in `stream-json` as
  `{"type":"system","subtype":"informational","level":"notice","content":"Stop says: <message>"}`
  (plus the raw stdout in the Stop `hook_response` event); the final `result` stays the agent's
  final message. (d) after the `cd`, `CLAUDE_PROJECT_DIR` is still the project root in both the
  PostToolUse and the Stop hook; hook input `cwd` is `<root>/sub`, and the hook process's own
  working directory is also `<root>/sub` (so a relative `--root` without `CLAUDE_PROJECT_DIR`
  would resolve wrongly — FR-029 confirmed necessary). **Still open**: (b) how the message is
  shown in an interactive session (needs a person at the terminal).
- **Unverified**: how a Stop hook's `systemMessage` is rendered in the interactive UI next to the
  final message (task: manual check with Claude Code 2.1.332, recorded in `docs/hooks.md`); whether
  the hook process's own working directory equals the post-`cd` `cwd` (irrelevant once the root is
  absolute via `CLAUDE_PROJECT_DIR`).
- **Alternatives**: `continue: false` + `stopReason` (also user-visible, but ends the turn hard and
  is documented as stopping Claude, not as a message alongside the final report).

## R8. "New" caveats

- **Decision**: a caveat is "new since the baseline" when its acknowledgement's `fp` differs from
  the baseline lock's fingerprint of its dependency (an acknowledgement can only be created for a
  changed dependency, so this identifies acknowledgements made for the current, not yet locked
  changes). After the stop hook locks on "complete", they are no longer new, but `status` keeps
  listing them until `ack --prune` (FR-039).
- **Rationale**: no timestamps or extra state; deterministic.

## R9. Working directory as an explicit input (FR-030)

- **Project directory**: a global `--project-dir <dir>` option overrides `CLAUDE_PROJECT_DIR`
  (used only by `hook` and `mcp`), so tests pin it like `--cwd`.
- **Decision**: a global `--cwd <dir>` option (default: the process working directory) defines
  the directory against which relative paths are resolved and which path errors display. Tests
  pin it. JSON `errors` entries gain `cwd` and `resolved` (absolute) on every path error: kind
  `no-corpus`, and `input` or `lock` errors about a path that cannot be found or read (a corpus
  file or directory, `plumb.acks`, `plumb.escalations`, `plumb.lock`, `plumb.snapshot`, an
  explicit `--baseline` or baseline snapshot); every other output keeps 001's "no absolute
  paths" rule. Messages show paths relative to the working directory or the corpus root where
  possible. A target that is a file outside the corpus root (`impact`, `requirements`) is a
  refusal in the result, not an error: its message names the corpus root relative to the
  working directory and gives the fix, without absolute paths.
- **Rationale**: Principle I ("environment enters only through an explicit, overridable input");
  the amendment to 001's contract is limited to the errors that need it.

## R10. Generated Claude Code plugin

- **Facts** (verified, `plugins-reference`, `plugin-marketplaces`, `settings-reference`,
  `permissions`, `mcp`): manifest `.claude-plugin/plugin.json` (only `name` required); hooks in
  `hooks/hooks.json`, skills in `skills/<name>/SKILL.md`, MCP servers in `.mcp.json` at the plugin
  root; `${CLAUDE_PROJECT_DIR}` and `${CLAUDE_PLUGIN_ROOT}` resolve in hook commands and in MCP stdio
  `command`/`args`/`env`; a marketplace (`.claude-plugin/marketplace.json`) may list a plugin with a
  relative `source` (`./…`); settings keys `extraKnownMarketplaces` (name → `{source: {source:
  "directory", path}}` among others) and `enabledPlugins` (`"plugin@marketplace": true`);
  repository-supplied marketplaces apply only after the developer accepts the folder trust dialog;
  `claude -p` never shows that dialog and **does not** use `extraKnownMarketplaces` from the
  repository; project MCP servers need approval interactively (`enabledMcpjsonServers`), while
  `claude -p` loads them without asking. `claude plugin validate <path>` and `--plugin-dir <path>`
  exist in 2.1.332.
- **Decision**: `plumb plugin [--project <dir>] [--out <dir>] [--check]` writes (contract:
  [contracts/plugin.md](contracts/plugin.md)):
  - the plugin directory (default `.claude/plumb/` under the project directory) with
    `.claude-plugin/plugin.json`, `hooks/hooks.json`, `skills/plumb/SKILL.md` (the guide), `.mcp.json`;
  - `.claude-plugin/marketplace.json` at the project directory listing it with a relative source;
  - the two settings keys in `.claude/settings.json` (created if absent as 2-space pretty JSON;
    if present, only plumb's keys are inserted or replaced in the text and every other byte is
    kept — the user's formatting, key order, numbers and non-ASCII text (FR-045c). New entries
    follow their neighbours' layout (one line or several, the file's indentation unit and line
    break). The result is checked against the value-level edit (serde_json `preserve_order`);
    only if they ever differ is the file pretty-printed with key order kept.)
  All hook and MCP commands use `--root "${CLAUDE_PROJECT_DIR}/<corpus rel>"`, never
  `${CLAUDE_PLUGIN_ROOT}`, because an installed plugin may run from Claude Code's plugin cache
  rather than the repository (**unverified** whether repository-local plugins are copied).
  `--check` compares every generated file byte for byte and the two settings keys by value.
- **Unverified**: whether `extraKnownMarketplaces` accepts a relative `directory` path (the docs
  describe `strictKnownMarketplaces` paths as absolute). Task: verify with Claude Code 2.1.332
  before implementing; fallback if not accepted: write the same hooks into `.claude/settings.json`,
  the MCP server into the project `.mcp.json` and the guide into `.claude/skills/plumb/SKILL.md`
  (no plugin wrapper; still one generated, checked, committed step). See plan "Open questions".
- **Spike T002 (2026-11-27, Claude Code 2.1.332, headless)**: `claude --plugin-dir <dir> -p` loads
  the plugin (`system/init.plugins` entry with source `plumb@inline`), its skill (`plumb:plumb`),
  its MCP server (`plugin:plumb:spike`, connected) and its hooks (PostToolUse and Stop both ran).
  `${CLAUDE_PROJECT_DIR}` is substituted in hook commands in both forms: shell form (inside the
  quoted `command` string, as contracts/plugin.md writes it) and exec form (`args` elements), and
  in MCP stdio `args`. With `--plugin-dir`, `CLAUDE_PLUGIN_ROOT` is the directory given (no copy).
  `claude plugin validate` passes for the plugin (only plugin-directory submission notes: README,
  LICENSE, icon) and for the marketplace (warning: no marketplace `description`).
- **Spike T001, headless part only**: in a folder that has not been trusted, `claude -p
  --setting-sources project` ignores the repository `extraKnownMarketplaces`/`enabledPlugins`
  silently (no plugin, no `plugin_errors`), as documented. The interactive part (trust, then is the
  relative `"path": "."` marketplace accepted and the plugin active) is **still open**.
- **Spike outcome**: pending — recorded here by the first task (T001–T003 in tasks.md): relative
  `directory` marketplace accepted yes/no; repository `enabledPlugins` honored after trust yes/no;
  chosen layout (plugin or FR-045b fallback). The product lead accepted the fallback in advance.
- **Settings edits** (FR-045c): only the project `.claude/settings.json`; only plumb's keys; other
  bytes preserved where possible (top-level key insertion keeps existing text untouched); invalid
  JSON and symbolic links refused; atomic write; `--check` reports drift.
- **Docs**: `docs/claude-code.md` states that Claude Code asks each developer to trust the folder
  (plugins) and approve project MCP servers (FR-045a), and how headless runs load the plugin
  (`--plugin-dir`).
- **Alternatives**: a published generic plugin (cannot carry the schema-derived guide;
  rejected in clarification); asking users to edit settings by hand (two steps).

## R11. MCP tool results and size limits (FR-042, FR-042a)

- **Facts** (verified, `mcp` page): `MAX_MCP_OUTPUT_TOKENS` defaults to 25,000 tokens; text
  results over 50,000 characters are saved to a file and replaced by a path; a warning shows above
  10,000 tokens. Claude Code 2.1.332 passes **only `structuredContent`** to the model (spike T004,
  below).
- **Decision** (product lead, after spike T004): `structuredContent` carries everything the agent
  needs: the CLI JSON envelope plus `exit_code`, `guidance` (the next step / decision guidance,
  `NextStep` shape) and, when capped, `truncation: {truncated, omitted, full_command}`; the old →
  new texts are in the envelope's `result`. The 40,000-character cap and whole-entry cutting apply
  to the serialized `structuredContent`. `content` is still returned for spec-compliant clients:
  [text rendering (9,000-character cap with 001's truncation notice), serialized
  `structuredContent`], and says the same in text; nothing may exist only in `content`.
  `outputSchema` = the command's committed JSON Schema extended by the three fields. `isError` is
  true only for exit codes 2, 3 and 5; negative results (1, 4, 6) are normal results with
  `exit_code`. Contract: [contracts/mcp.md](contracts/mcp.md) "Results".
- **Narrowing parameters**: `address` (status, check, stale), `path` (validate), the target
  itself (impact, requirements) and `limit` (maximum entries per list).
- **Argument errors** (US6b, lead decision): MCP `2025-11-25` recommends input validation
  errors as tool execution errors, which the model sees, rather than JSON-RPC errors, which it
  does not. Unknown or mistyped arguments, missing required ones and a wrong `escalate`
  combination are therefore tool results with `isError: true` and a usage-error envelope
  (`exit_code` 2, error code `invalid-argument`, the argument named in the message). An unknown
  tool name and malformed `tools/call` params stay `-32602`; unknown methods `-32601`, bad JSON
  `-32700`, non-requests `-32600` (contracts/mcp.md).
- **Rationale**: Principle III (never silent), stays below every documented Claude Code threshold.
- **Spike T004 outcome (2026-11-27, Claude Code 2.1.332, headless)**: when a `tools/call` result
  has both `content` (a text block) and `structuredContent`, the model receives **only
  `structuredContent`, serialized as compact JSON text**; the `content` text block does not appear
  anywhere in the stream (checked with and without an `outputSchema` on the tool). For plumb this
  means the text rendering in `content[0]` and the JSON text block in `content[1]` are not what the
  model reads in Claude Code; it reads the envelope. Evidence: the stream-json `tool_result` for
  the call is exactly `{"marker":"STRUCTURED-ONLY omega-9999","n":42}`, and the content marker
  `alpha-1111` occurs nowhere in the stream. Decided as above (product lead).

## R12. Tool descriptions from the schema (FR-041)

- **Decision**: `plumb-core/src/mcp_tools.rs` builds tool definitions from fixed text plus the
  schema: `new.doc_type` and `link.ref_type` are `oneOf` lists of `{const, description}` (ref types
  add "hard"/"soft" to the description); the descriptions of `requirements`, `check`, `ack` and
  `escalate` include the decision rule they serve (FR-050). Golden-tested on the example schema.
  `tools/list` is regenerated when the BLAKE3 hash of `plumb.toml` changes (FR-043).

## R13. Performance (FR-019, SC-016)

- **Decision**: new gungraun benchmarks on the 2,000-file corpus: post-edit hook with snapshot
  (< 200 ms), `status`, `check`, `stale` with passed-on pairs and texts (< 2 s), `lock` writing
  the snapshot, and an MCP `tools/call status` round trip. The snapshot is parsed lazily: only
  entries for addresses that appear in stale pairs are materialized (header scan by `@` lines).
  Same gate and threshold as 001 (`docs/benchmarks.md`).

## R14. Dependencies (Principle VIII)

| Change | Where | Reason |
|--------|-------|--------|
| `serde_json` feature `preserve_order` | cli | Edit `.claude/settings.json` without reordering the user's keys (R10). Pulls `indexmap` (deterministic, insertion-ordered). Cargo unifies features, so `serde_json::Map` becomes insertion-ordered in every crate: the task first audits every `serde_json::Value` map that reaches output (all must be built in sorted order or be structs). If the audit finds risk, the fallback is a 60-line order-preserving edit of the top-level settings object without the feature. |

No other new crate: MCP (R1), line diff (R6) and snapshot (R2) are in-house.

**Audit (T005, 2026-11-27) — decision: use the feature.** Every `serde_json::Value`/`json!` use
was checked for order-dependence under `preserve_order` (which makes `serde_json::Map`
insertion-ordered instead of sorted, in every crate, because Cargo unifies features):

| Use | Order-dependent? |
|-----|------------------|
| `output.rs` `HookResult.claude: Option<Value>` | Carries the two `hook.rs` payloads below; no other source. |
| `output.rs` test `Envelope::new(…, Value::Null, …)` | No: `null`, no map. The envelope itself is a struct (field order fixed). |
| `lib.rs` `emit_errors` `Envelope::new(…, Value::Null, …)` | No: `null`, no map. |
| `hook.rs` `block()` `json!({"decision", "reason"})` | No: insertion order equals sorted order. |
| `hook.rs` `post_context()` `json!({"hookSpecificOutput": {"hookEventName", "additionalContext"}})` | **Yes, bytes change**: sorted gave `additionalContext` before `hookEventName`; insertion order gives `hookEventName` first. Still deterministic (fixed by the source), now matches the example in 001 contracts/cli.md, and key order has no meaning to Claude Code. No golden compares these bytes (the hook tests parse the JSON). Accepted. |
| `schemars` (feature `json-schema`): builds every schema in a `serde_json::Map` | **Yes, bytes change** (missed in the first audit, found in Phase 1 review): `schemas/*.schema.json` keys go from alphabetical to declaration order (schemars' insertion order). All 13 files regenerated with `PLUMB_UPDATE_SCHEMAS=1`; old and new parse to equal JSON (key order only). Still deterministic. The MCP `outputSchema` (built from the same schemas) inherits declaration order. Accepted (product lead). |
| `hook.rs` parsing hook stdin into `Value` (post-edit, stop) | No: read by key only, never re-serialized. |
| Also checked: `lockfile.rs`, `acks.rs` (parse, `get`/`len`/`keys().all`), `plumb-fixtures` `mutate.rs` (parse, read by key) | No: order-insensitive. |

Byte changes, both accepted: the post-edit payload key order (`hookEventName` first) and the
`schemas/` key order (declaration order). The first audit wrongly recorded the `json-schema` drift
test as passing unchanged; it fails until `schemas/` is regenerated. After regeneration the full
gate passes: fmt, clippy `-D warnings`, `cargo test --workspace`, `cargo test -p plumb-core
--features json-schema`.
`Cargo.lock` gains `foldhash 0.2.0` (serde_json's `IndexMap` hasher; affects lookup only, never
iteration order); `indexmap` was already in the tree. The feature line in `Cargo.toml` carries a
one-line reason. Rule for new code: any `Value` map that reaches output must be built in the
intended order (or be a struct); do not rely on sorting.
