# Contract: parity table (capability × host)

Covers FR-001–FR-003, FR-027, FR-028, FR-041–FR-044. The implementation keeps these entries in
`plumb_core::hosts` (research R12); `docs/hosts.md` shows the same table between generated markers
and `parity_doc.rs` fails on any difference. Sources and dates: research.md R0–R4 (checked
2026-11-28).

**Levels**: **confirmed** = official source + contract test against it; **unverified** = not
stated, unclear, or contradicted by open reports — counts as a gap; **gap** = no route;
**verified e2e** = an end-to-end run passed (none yet: every e2e script is "not yet run",
tests/e2e/hosts/STATUS.md). "Confirmed" is **not** a run in the real host.

**Gap names** (never "equivalent"): **delayed to stop** — the post-edit information reaches the
agent only at the end of the turn, in the stop output (FR-041, FR-042); **relayed by the agent** —
a message for the user reaches the agent, which is told to relay it (FR-043).

**Fallbacks for every host**: the pre-commit check (`plumb plugin --git-hook`) and CI
(`plumb validate`, `plumb lock --check`, `plumb stale --baseline …`), docs/ci.md.

**Not measured**: how well non-Anthropic models act on plumb's feedback (decision 4, FR-029).

## Summary

| Capability | Claude Code (reference) | Codex CLI | Gemini CLI | GitHub Copilot | Cursor |
|------------|-------------------------|-----------|------------|----------------|--------|
| C1 post-edit feedback | confirmed | **gap: delayed to stop** (route unverified) | confirmed | **gap: delayed to stop** (unnamed file, unverified) | **gap: delayed to stop** (route unverified) |
| C2 completion check / block | confirmed | confirmed (no cap documented) | confirmed (no cap documented) | confirmed (cap 8) | confirmed (`loop_limit` 5; `aborted`/`error` unchecked) |
| C3 message to the user | confirmed | **gap: relayed by the agent** (+ `systemMessage`, unverified) | confirmed | **gap: relayed by the agent** | **gap: relayed by the agent** |
| C4 MCP tools | confirmed | confirmed (trusted project) | confirmed (trusted folder) | CLI confirmed (≥ 1.0.61); **VS Code unverified** | confirmed |
| C5 skill | confirmed | confirmed | confirmed (trusted folder) | CLI confirmed; **VS Code unverified** | confirmed |
| C6 guide | confirmed | confirmed (skill + `AGENTS.md`) | confirmed (skill + `GEMINI.md`) | confirmed (skill + `AGENTS.md`) | confirmed (skill + `AGENTS.md`) |
| C7 status / next step / version notice | confirmed | MCP + hook texts confirmed; **silent-outcome notice relayed** | confirmed | MCP + hook texts confirmed; **silent-outcome notice relayed** | MCP + hook texts confirmed; **silent-outcome notice relayed** |

## Entries

Each row: route → evidence (contract tests; sources) → gap / fallback.

### Claude Code (reference, research R0)

| Cap. | Route | Evidence | Gap |
|------|-------|----------|-----|
| C1 | `PostToolUse` `hookSpecificOutput.additionalContext` | `hooks.rs`, `hook_cap.rs`; 002 R7/R11 | — |
| C2 | `Stop` `decision: block` + `reason`; host cap on consecutive blocks | `hooks.rs`; 002 R7 | host cap (002 docs/hooks.md) |
| C3 | `Stop` `systemMessage` | `hooks.rs` | interactive rendering unverified (002) |
| C4 | `.mcp.json` / plugin `.mcp.json` | `mcp.rs` | — |
| C5 | `.claude/skills/plumb/SKILL.md` / plugin skill | `cli_plugin.rs` | — |
| C6 | the skill | `cli_guide.rs` | — |
| C7 | MCP `status`, `guidance`; notice in every hook text | `mcp.rs`, `hooks.rs` | — |

### Codex CLI (research R1; minimum 0.124.0)

| Cap. | Route | Evidence | Gap / fallback |
|------|-------|----------|----------------|
| C1 | `PostToolUse` (`apply_patch\|Edit\|Write`) `additionalContext`, limit raised to 9000 | `host_codex::post_edit_*`; learn.chatgpt.com/docs/hooks | **delayed to stop**: docs say it fires for `apply_patch`; issues 26751 (open) and 26729 say it does not → digest in every block and one delivery continuation (`host_codex::stop_blocks_with_digest`, `stop_deliver_first_attempt_complete`) |
| C2 | `Stop` `decision: block` → continuation prompt | `host_codex::stop_*`; hooks docs | no documented cap: plumb keeps blocking; the user can interrupt; CI |
| C3 | delivery continuation + `systemMessage` | `host_codex::stop_deliver_waiting_on_user_relay`, `stop_continued_waiting_on_user_system_message` | **relayed by the agent**; `systemMessage` display unverified |
| C4 | `.codex/config.toml` `[mcp_servers.plumb]` | `cli_plugin_hosts::codex_*`; MCP docs | project must be trusted (user action) |
| C5 | `.agents/skills/plumb/SKILL.md` | `cli_plugin_hosts::codex_*`; skills docs | — |
| C6 | skill + `AGENTS.md` block | `cli_plugin_hosts::codex_*`; AGENTS.md docs | 32 KiB combined `AGENTS.md` cap (the block is short) |
| C7 | MCP; notice first in hook texts | `host_codex::version_mismatch_*` | silent-outcome notice relayed |
| — | hook trust | hooks docs | each plumb hook must be re-trusted after regeneration (hash includes `--expect-version`) |

### Gemini CLI (research R2; minimum not stated by the sources)

| Cap. | Route | Evidence | Gap / fallback |
|------|-------|----------|----------------|
| C1 | `AfterTool` (`write_file\|replace`) `hookSpecificOutput.additionalContext`, appended to the tool result | `host_gemini::post_edit_*`; docs/hooks/reference.md | — |
| C2 | `AfterAgent` `decision: deny` + `reason` → new prompt | `host_gemini::stop_*` | no documented cap |
| C3 | `systemMessage` (user only) | `host_gemini::stop_waiting_on_user`, `stop_caveat` | — |
| C4 | `.gemini/settings.json` `mcpServers.plumb` | `cli_plugin_hosts::gemini_*` | folder trust |
| C5 | `.agents/skills/plumb/SKILL.md` | `cli_plugin_hosts::gemini_*`; docs/cli/skills.md | folder trust; activation asks the user |
| C6 | skill + `GEMINI.md` block | `cli_plugin_hosts::gemini_*`; docs/cli/gemini-md.md | — |
| C7 | MCP; notice in hook texts / `systemMessage` | `host_gemini::version_mismatch_*` | — |

### GitHub Copilot (research R3; CLI ≥ 1.0.72; VS Code ≥ 1.143, unverified for hooks)

| Cap. | Route | Evidence | Gap / fallback |
|------|-------|----------|----------------|
| C1 | `postToolUse` top-level `additionalContext`, appended to the tool result; edited file unnamed → every file changed since the lock | `host_copilot::post_edit_*`; hooks-reference | **delayed to stop** (the per-edit text is the changed-since-lock list, unverified; the full digest is repeated at stop) |
| C2 | `agentStop` `decision: block` → new turn | `host_copilot::stop_*` | cap 8 consecutive blocks |
| C3 | delivery continuation | `host_copilot::stop_deliver_waiting_on_user_relay`, `stop_caveat_relayed` | **relayed by the agent**: no user-message route |
| C4 | `.github/mcp.json` | `cli_plugin_hosts::copilot_*`; add-mcp-servers | VS Code: `.github/mcp.json` **unverified** (only `.mcp.json` documented, which is Claude Code's); folder trust |
| C5 | `.agents/skills/plumb/SKILL.md` | `cli_plugin_hosts::copilot_*`; create-skills | VS Code: `.agents/skills` **unverified** |
| C6 | skill + `AGENTS.md` block | `cli_plugin_hosts::copilot_*`; add-custom-instructions | — |
| C7 | MCP; notice in hook texts | `host_copilot::version_mismatch_*` | silent-outcome notice relayed |
| — | Claude-file hooks | `claude_guard::copilot_*` | double run prevented by FR-015 (marker `timestamp`; risk if Claude Code adds one) |

### Cursor (research R4; minimum 2.4)

| Cap. | Route | Evidence | Gap / fallback |
|------|-------|----------|----------------|
| C1 | `postToolUse` (`Write`) `additional_context`; file unnamed → changed since the lock | `host_cursor::post_edit_*`; cursor.com/docs/hooks | **delayed to stop**: `afterFileEdit` cannot reach the agent; `postToolUse` for edits unverified |
| C2 | `stop` `followup_message` | `host_cursor::stop_*` | `loop_limit` 5; `aborted`/`error` stops are not checked (pre-commit, CI); `cursor-agent` CLI per-event support unverified |
| C3 | delivery continuation (`followup_message`) | `host_cursor::stop_deliver_waiting_on_user_relay` | **relayed by the agent**: no user-message route |
| C4 | `.cursor/mcp.json` | `cli_plugin_hosts::cursor_*`; cursor.com/docs/context/mcp | CLI asks to approve project servers |
| C5 | `.agents/skills/plumb/SKILL.md` | `cli_plugin_hosts::cursor_*`; cursor.com/docs/context/skills | a Claude `.claude/skills/plumb` (project layout) is also visible: two `plumb` skills (behaviour unverified) |
| C6 | skill + `AGENTS.md` block | `cli_plugin_hosts::cursor_*`; cursor.com/docs/context/rules | — |
| C7 | MCP; notice in hook texts | `host_cursor::version_mismatch_*` | silent-outcome notice relayed |
| — | Claude-file hooks | `claude_guard::cursor_*` | double run prevented by FR-015 (marker `cursor_version`) |

## Changing an entry

An entry moves from unverified to verified e2e only by a passing e2e run recorded in
tests/e2e/hosts/STATUS.md (host version, date, transcript excerpt); the host definition then
switches the route to `Confirmed`, which turns FR-041–FR-043 off for that host, and its goldens and
pointer lines change in the same commit.
