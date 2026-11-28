# Data Model: plumb works with any agent host

In-memory types only; no new persisted state and no new output fields beyond the hook envelope
of the new commands (which mirrors 002's). "Core" = `plumb-core` (IO-free); "CLI" = `plumb`.

## HostId

`claude-code | codex | gemini | copilot | cursor` (this order everywhere). `--host` names as
listed plus `all`; hook subcommand names `claude` (002, unchanged), `codex`, `gemini`, `copilot`,
`cursor`.

## Host registry (CLI, `hook/hosts/mod.rs`)

`HOSTS`: the one ordered list of host modules (HostId order). Everything host-dependent iterates it:
the `--host` value parser (plus `all`), the `plumb hook <host> <event>` dispatch (events a host does
not list → usage error), the file planning of `plumb plugin`, the parity table renderer, and the
guard's marker/probe scan. Under `#[cfg(test)]` the registry also holds `test_host`, a dummy module
used only by the FR-033 structural test.

## Host module (CLI, `hook/hosts/<host>.rs`, one per host)

| Field | Meaning |
|-------|---------|
| `events` | the plumb events it handles: Codex and Gemini `post-edit` + `stop`; Copilot and Cursor `stop` only (research R8) |
| `parse` | stdin → `HookInput` (below) or an input error |
| `render` | `HookOutput` → the host's stdout (one JSON object; `{}` when silent), per contracts/hosts/<host>.md |
| `marker` | Claude-format payload field identifying the host (R10): Cursor `cursor_version`, Copilot `timestamp`; others none |
| `own_stop_probe` | Cursor: `.cursor/hooks.json` `stop` entry with `hook cursor stop`; Copilot: `.github/hooks/plumb.json` `agentStop` with `hook copilot stop` |
| `parity` | seven `ParityEntry` (C1–C7) |
| `min_versions` | per surface, version or "not stated", with source (R17) |

## HookInput (CLI)

| Field | Meaning |
|-------|---------|
| `edited` | post-edit only: the edited paths from documented fields (Gemini one path; Codex the patch's added/updated/move-target paths in order, R8); empty → silent (`{}`) |
| `cwd` | payload `cwd` where documented, else the process working directory — used exactly as today's `cwd` for relative edited paths |

Not read: continued-stop flags (`stop_hook_active`, `loop_count`) and Cursor `status` — the
existing check decides alone (FR-012).

## HookOutput (CLI; what the existing logic returns, R5)

| Field | Meaning |
|-------|---------|
| `agent_text` | post-edit context, or the block reason (capped, existing truncation) |
| `user_text` | waiting-on-user message / caveats |
| `block` | finishing refused |
| `outcome` | `complete` / `waiting-on-user` / `blocked` (stop; none on errors) |
| `truncated`, `omitted`, `complete`, `errors` | as 002's `Reply` |

The Claude renderer maps it to today's JSON exactly (contracts/hosts/claude-code.md). The version
notice is prepended to `agent_text`, else `user_text`, else rendered in the host's user-message
field, else not shown (stated gap: Copilot, Cursor silent stops).

## Guard state (Claude adapter, R10)

`silent` ⇔ payload has a host `marker` ∧ that host's `own_stop_probe` (stop) is present and parses.
For post-edit no host has an own plumb hook, so `silent` is always false there. Silent: no stdout,
no lock write. `--format json`: `result.silent: true` (field present only when true).

## ParityEntry

| Field | Meaning |
|-------|---------|
| `capability` | `C1`…`C7` (spec FR-001) |
| `route` | e.g. "`AfterTool` `hookSpecificOutput.additionalContext`, appended to the tool result" |
| `level` | `Confirmed` / `Unverified` / `VerifiedE2e` / `Gap` |
| `tests` | contract test names |
| `sources` | (URL, "2026-11-28") from research.md |
| `gap` | text when not confirmed |
| `fallback` | the existing CI check that stands in (docs/ci.md) |

Validation (test): seven entries per host in order; every non-confirmed entry has `gap` and
`fallback`; every confirmed one has a test and a source.

## Generated files (specs in each host module; generic bundle helpers in core `plugin.rs`)

| Kind | Paths | Operations |
|------|-------|------------|
| owned | `.github/hooks/plumb.json`, `.agents/skills/plumb/SKILL.md` | whole file |
| shared JSON | `.codex/hooks.json`, `.gemini/settings.json`, `.github/mcp.json`, `.cursor/hooks.json`, `.cursor/mcp.json` | 002's key ops (Set, Default, UpsertHook) plus an entry upsert for Cursor's flat hook arrays (an entry is plumb's when its `command` starts with `plumb ` and contains `hook cursor `) |
| managed block | `AGENTS.md`, `GEMINI.md` (Markdown markers), `.codex/config.toml` (TOML markers) | insert at end or replace the block |

A path needed by several selected hosts is planned once; the `AGENTS.md` block holds the lines of
every selected host that uses it, in HostId order.

## ManagedBlock (core, `managed_block.rs`)

| Field | Meaning |
|-------|---------|
| `style` | `Markdown` (`<!-- >>> plumb … >>> -->` / `<!-- <<< plumb <<< -->`) or `Hash` (`# >>> plumb … >>>` / `# <<< plumb <<<`) |
| `content` | the lines between the markers |

File states: absent → created with the block; no block → appended after one blank line; block →
replaced; damaged (begin without end, end without begin, two begins, end before begin) → refused
(`managed-block`, exit 5). Bytes outside the block never change (tested with CRLF, no final
newline, non-ASCII text).

## Unchanged

`PluginResult` (002): paths with kind and state; refusal codes gain only `managed-block` as an
input error (exit 5, like 002's unparseable-file errors). Hook envelope for new commands:
`{"plumb_format":1,"command":"hook <host> <event>","complete":…,"result":{"output":<the host
payload or null>,"truncated":…,"omitted":…,"outcome":…},"errors":[…]}`, the same shape as 002's
with `output` in place of `claude`.
