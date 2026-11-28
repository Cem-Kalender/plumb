# Data Model: plumb works with any agent host

Entities are in-memory types (no new persisted state). "Core" = `plumb-core` (IO-free); "CLI" =
the `plumb` crate.

## HostId (core)

`claude-code | codex | gemini | copilot | cursor`. CLI names: `--host claude-code|codex|gemini|
copilot|cursor|all`; hook subcommand names `claude|codex|gemini|copilot|cursor` (`claude` is
002's and stays). Order everywhere: the order listed here.

## HostDefinition (core, `hosts.rs`, static)

| Field | Type | Meaning |
|-------|------|---------|
| `id` | HostId | |
| `display` | str | "Codex CLI", "Gemini CLI", "GitHub Copilot (Copilot CLI, VS Code agent mode)", "Cursor" |
| `cap` | `Chars(n)` \| `Bytes(n)` | text cap (research R7): 9,000 characters; Copilot 9,000 bytes |
| `post_edit_route` | `Confirmed` \| `Unconfirmed` | C1 route; `Unconfirmed` enables the digest rules (FR-041, FR-042) |
| `user_route` | `Confirmed` \| `Unconfirmed` \| `None` | C3 route; not `Confirmed` enables relaying (FR-043) |
| `continued_flag` | `StopHookActive` \| `LoopCount` \| `NotUsed` | the documented field that marks a continued stop (R9); Claude `NotUsed` |
| `marker` | `Option<&str>` | payload field that identifies this host in a Claude-format payload (R10): Cursor `cursor_version`, Copilot `timestamp`; others `None` |
| `own_hook_probe` | `Option<(path, needle)>` | how the Claude adapter detects this host's plumb hooks (R10) |
| `project_dir_env` | `Option<&str>` | `GEMINI_PROJECT_DIR`, `CURSOR_PROJECT_DIR`; Claude `CLAUDE_PROJECT_DIR` |
| `files` | list of FileSpec | generated files (R13) |
| `min_versions` | list of (surface, version or "not stated", source) | R19 |
| `parity` | list of ParityEntry, one per capability C1–C7 | FR-002 |

Validation (unit test): every host has exactly seven parity entries, C1–C7 in order; `Unconfirmed`
/ `None` routes have a gap text and a fallback; every `Confirmed` entry names at least one contract
test and one source URL with a date.

## ParityEntry (core)

| Field | Type | Meaning |
|-------|------|---------|
| `capability` | `C1`…`C7` | spec FR-001 |
| `route` | str | e.g. "`AfterTool` `hookSpecificOutput.additionalContext`, appended to the tool result" |
| `level` | `Confirmed` \| `Unverified` \| `VerifiedE2e` \| `Gap` | spec terms |
| `tests` | list of str | contract test names (`host_gemini::post_edit_changed_section`) |
| `sources` | list of (URL, "2026-11-28") | research.md |
| `gap` | Option<str> | e.g. "post-edit feedback delayed to stop: the PostToolUse hook is documented for apply_patch, but open reports say it does not fire" |
| `fallback` | Option<str> | e.g. "digest in every stop block reason and one delivery continuation; pre-commit check; CI" |

## HookRequest (CLI)

| Field | Type | Meaning |
|-------|------|---------|
| `host` | HostId | the adapter that parsed it |
| `event` | `PostEdit` \| `Stop` | |
| `edited` | `Paths(Vec<String>)` \| `Unknown` | from documented fields (R8); `Unknown` → FR-012 fallback |
| `cwd` | path | payload `cwd` where documented, else the process working directory |
| `continued` | bool | value of `continued_flag` (`stop_hook_active == true`, `loop_count > 0`); false when `NotUsed` |
| `foreign_marker` | Option<HostId> | Claude adapter only: a host whose marker is present |
| `status` | Option<str> | Cursor `stop` `status` (`completed`/`aborted`/`error`) |

Parse errors are not a request: they become a HookResult with errors (FR-010).

## HookResult (CLI, `hook/core.rs`)

| Field | Type | Meaning |
|-------|------|---------|
| `agent_text` | Option<String> | post-edit context, or the block reason (already capped) |
| `user_text` | Option<String> | waiting-on-user message / caveats (capped) |
| `block` | bool | finishing is refused (block reason in `agent_text`) |
| `outcome` | Option<Outcome> | `complete` / `waiting-on-user` / `blocked` (stop; `None` on errors) |
| `digest` | Option<String> | the post-edit digest (stop, gap hosts only; included in `agent_text` when blocking) |
| `deliver` | bool | one delivery continuation is due (FR-042, FR-043) |
| `truncated`, `omitted` | bool, usize | as 002 |
| `complete` | bool | envelope `complete` |
| `errors` | Vec<OutputError> | |
| `silent` | bool | Claude adapter FR-015 no-op: print nothing, write nothing |

Rules:
- `block` ⇒ `agent_text` is `Some`, and on gap hosts it ends with the digest (FR-041).
- `deliver` ⇔ gap host ∧ ¬`block` ∧ ¬`continued` ∧ (digest non-empty ∨ (user route not
  confirmed ∧ `user_text` non-empty)) ∧ ¬(Cursor `status` ≠ `completed`).
- The lock is written ⇔ outcome `complete` ∧ ¬`deliver` ∧ ¬`silent` (written on the deciding
  attempt, R9).
- The version notice is prepended to `agent_text`, else `user_text`, else (gap hosts) carried by
  the delivery continuation, else stated as a gap (FR-009).

## PostEditDigest (CLI, `hook/digest.rs`)

Ordered list of (path, post-edit text) for every corpus file whose content differs from
`plumb.lock` (same changed-file rule as `plumb stale`), path order; rendered as entries under the
host cap with 002's truncation line naming `plumb impact --changed <file>` per cut file. Empty when
nothing changed since the lock.

## FileSpec and edits (core, `plugin.rs`)

| Kind | Applies to | Operations |
|------|------------|------------|
| `Owned` | `.github/hooks/plumb.json`, `.agents/skills/plumb/SKILL.md` | whole file |
| `SharedJson` | `.codex/hooks.json`, `.gemini/settings.json`, `.github/mcp.json`, `.cursor/hooks.json`, `.cursor/mcp.json` | 002's `JsonOp` (Set, Default, UpsertHook) + `UpsertEntry` (array entry identified by a command containing a marker, for Cursor/Gemini-shaped arrays) |
| `ManagedBlock` | `AGENTS.md`, `GEMINI.md` (Markdown markers), `.codex/config.toml` (TOML markers), `.git/hooks/pre-commit` (shell markers) | insert at end or replace the block |

A generated path carries the list of hosts that need it (FR-019); a path selected by several hosts
is generated once, from the union (the pointer block lists every selected host's gap lines).

## ManagedBlock (core, `managed_block.rs`)

| Field | Meaning |
|-------|---------|
| `style` | `Markdown` (`<!-- >>> plumb … >>> -->` / `<!-- <<< plumb <<< -->`), `Hash` (`# >>> plumb … >>>` / `# <<< plumb <<<`) |
| `content` | the lines between the markers |

States of a file: `absent` → created (`Hash` shell files start with `#!/bin/sh`); `no-block` →
appended after one blank line; `block` → replaced; `damaged` (begin without end, end without
begin, two begins, end before begin) → refused with `managed-block` (exit 5). Bytes outside the
block never change (golden-tested with CRLF files, no final newline, non-ASCII text).

## PluginResult (core output, additive to 002)

002's fields plus:
- `paths[].hosts`: list of HostId (new; `["claude-code"]` for the Claude paths);
- `hosts`: list of `{host, gaps: [{capability, level, gap, fallback}]}` for the selected hosts;
- `refused.code` gains `managed-block`, `git-hook-location`, `host-options` (exit 2 is used for
  `host-options`, as 002's usage errors).

Without `--host`, the result is byte-identical to today's: the new fields are omitted when only
the default Claude Code generation runs (FR-016).

## Hook envelope (`--format json`, additive)

`{"plumb_format":1,"command":"hook <host> <event>","complete":…,"result":{"output":<the host
payload or null>,"truncated":…,"omitted":…,"outcome":…,"deliver":…,"silent":…},"errors":[…]}`.
`hook claude …` keeps `result.claude` (002) and adds `silent` only when true.
