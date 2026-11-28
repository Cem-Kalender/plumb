# Contract: parity table (capability × host)

Covers FR-001, FR-002, FR-025–FR-027. Each host module carries these entries (research R11);
`docs/hosts.md` shows the same table between `<!-- plumb:parity:begin -->` and
`<!-- plumb:parity:end -->`, and `parity_doc.rs` fails on any difference. Sources and dates:
research.md R0–R4 (checked 2026-11-28).

**Levels**: **confirmed** = official source + contract test against it; **unverified** = not
stated, unclear, or contradicted by open reports — counts as a gap; **gap** = no route; **verified
e2e** = an end-to-end run passed (none yet: every e2e script is "not yet run",
tests/e2e/hosts/STATUS.md). "Confirmed" is **not** a run in the real host.

**Fallback for every gap**: the existing CI checks (docs/ci.md, `examples/github-actions/plumb.yml`):
`plumb validate` (findings), `plumb stale --baseline <target branch lock>` (unresolved and escalated
dependents), `plumb lock --check` (the lock matches the reviewed state). They catch at review time
what a missing hook would have caught during the session; they are not equivalent.

**Not measured**: how well non-Anthropic models act on plumb's feedback (decision 4, FR-027).

## Summary

| Capability | Claude Code (reference) | Codex CLI | Gemini CLI | GitHub Copilot | Cursor |
|------------|-------------------------|-----------|------------|----------------|--------|
| C1 post-edit feedback | confirmed | **unverified** (`apply_patch` reports) | confirmed | **gap** (edited file not in the hook input) | **gap** (edit hook cannot reach the agent) |
| C2 completion check / block | confirmed | confirmed (no cap documented) | confirmed (no cap documented) | confirmed (cap 8) | confirmed (`loop_limit` 5) |
| C3 message to the user | confirmed | **unverified** (`systemMessage` display) | confirmed | **gap** | **gap** |
| C4 MCP tools | confirmed | confirmed; server working directory **unverified** | confirmed; server working directory **unverified** | CLI confirmed (≥ 1.0.61); VS Code **unverified**; server working directory **unverified** | confirmed |
| C5 skill | confirmed | confirmed | confirmed (trusted folder) | CLI confirmed; VS Code **unverified** | confirmed |
| C6 guide | confirmed | confirmed (skill + `AGENTS.md`) | confirmed (skill + `GEMINI.md`) | confirmed (skill + `AGENTS.md`) | confirmed (skill + `AGENTS.md`) |
| C7 status / next step / version notice | confirmed | confirmed | confirmed | MCP and block texts confirmed; notice on a silent stop **gap** | MCP and follow-up texts confirmed; notice on a silent stop **gap** |

## Entries

Each row: route → evidence (contract tests; sources) → gap and fallback.

### Claude Code (reference, research R0; minimum 2.1.143)

| Cap. | Route | Evidence | Gap |
|------|-------|----------|-----|
| C1 | `PostToolUse` `hookSpecificOutput.additionalContext` | `hooks.rs`, `hook_cap.rs`; 002 R7/R11 | — |
| C2 | `Stop` `decision: block` + `reason`; host cap on consecutive blocks | `hooks.rs` | host cap (docs/hooks.md) |
| C3 | `Stop` `systemMessage` | `hooks.rs` | interactive rendering unverified (002) |
| C4 | `.mcp.json` / plugin `.mcp.json` | `mcp.rs` | — |
| C5 | `.claude/skills/plumb/SKILL.md` / plugin skill | `cli_plugin.rs` | — |
| C6 | the skill | `cli_guide.rs` | — |
| C7 | MCP `status`, `guidance`; notice in every hook text | `mcp.rs`, `hooks.rs` | — |

### Codex CLI (research R1; minimum 0.124.0)

| Cap. | Route | Evidence | Gap / fallback |
|------|-------|----------|----------------|
| C1 | `PostToolUse` (`apply_patch\|Edit\|Write`) `additionalContext`, `additionalContextLimit: 9000` | `host_codex::post_edit_*`; learn.chatgpt.com/docs/hooks; codex-rs/apply-patch/src/parser.rs | **unverified**: issues 26751 (open) and 26729 report the hook not firing for `apply_patch`; when it does not fire the agent gets no feedback after edits. Fallback: the guide's own steps (`plumb impact`, `plumb requirements`), the stop check, CI |
| C2 | `Stop` `decision: block` → continuation prompt | `host_codex::stop_*`; hooks docs | no documented cap; the user can interrupt; CI |
| C3 | `systemMessage` | `host_codex::stop_waiting_on_user`, `stop_caveat` | **unverified** whether it is shown to the user; CI (`plumb stale` exit 6) |
| C4 | `.codex/config.toml` `[mcp_servers.plumb]` | `cli_plugin_hosts::codex_*`; learn.chatgpt.com/docs/extend/mcp | server working directory not documented (relative `--root`, **unverified**); trusted project only |
| C5 | `.agents/skills/plumb/SKILL.md` | `cli_plugin_hosts::codex_*`; learn.chatgpt.com/docs/build-skills | — |
| C6 | skill + `AGENTS.md` block | `cli_plugin_hosts::codex_*`; learn.chatgpt.com/docs/agent-configuration/agents-md | 32 KiB combined `AGENTS.md` cap |
| C7 | MCP; notice in hook texts and `systemMessage` | `host_codex::version_mismatch_*` | — |
| — | conditions | hooks docs | hooks need git and a POSIX shell (R9); each plumb hook must be re-trusted after regeneration |

### Gemini CLI (research R2; minimum not stated by the sources)

| Cap. | Route | Evidence | Gap / fallback |
|------|-------|----------|----------------|
| C1 | `AfterTool` (`write_file\|replace`) `hookSpecificOutput.additionalContext`, appended to the tool result | `host_gemini::post_edit_*`; docs/hooks/reference.md | — |
| C2 | `AfterAgent` `decision: deny` + `reason` → new prompt | `host_gemini::stop_*` | no documented cap |
| C3 | `systemMessage` (user only) | `host_gemini::stop_waiting_on_user`, `stop_caveat` | — |
| C4 | `.gemini/settings.json` `mcpServers.plumb` | `cli_plugin_hosts::gemini_*`; docs/reference/configuration.md | server working directory **unverified**; folder trust |
| C5 | `.agents/skills/plumb/SKILL.md` | `cli_plugin_hosts::gemini_*`; docs/cli/skills.md | folder trust; activation asks the user |
| C6 | skill + `GEMINI.md` block | `cli_plugin_hosts::gemini_*`; docs/cli/gemini-md.md | — |
| C7 | MCP; notice in hook texts / `systemMessage` | `host_gemini::version_mismatch_*` | — |

### GitHub Copilot (research R3; CLI ≥ 1.0.72; VS Code ≥ 1.143, unverified for hooks)

| Cap. | Route | Evidence | Gap / fallback |
|------|-------|----------|----------------|
| C1 | none | hooks-reference (the `edit`/`create` arguments are not documented) | **gap**: no feedback after edits. Fallback: the guide's steps, the stop check, CI. The Claude Code post-edit hook in `.claude/settings.json`, if present, is also run by Copilot; whether its text reaches the agent is unverified |
| C2 | `agentStop` `decision: block` → new turn | `host_copilot::stop_*` | cap 8 consecutive blocks |
| C3 | none | hooks-reference | **gap**: the waiting-on-user message and caveats are not shown; the guide tells the agent to tell the user the questions; CI (`plumb stale` exit 6) |
| C4 | `.github/mcp.json` | `cli_plugin_hosts::copilot_*`; add-mcp-servers | VS Code: `.github/mcp.json` **unverified**; server working directory **unverified**; folder trust |
| C5 | `.agents/skills/plumb/SKILL.md` | `cli_plugin_hosts::copilot_*`; create-skills | VS Code: `.agents/skills` **unverified** |
| C6 | skill + `AGENTS.md` block | `cli_plugin_hosts::copilot_*`; add-custom-instructions | — |
| C7 | MCP; notice in block texts | `host_copilot::version_mismatch_*` | notice on a silent stop not shown |
| — | double run, Windows | `claude_guard::copilot_*` | guard FR-013 (marker `timestamp`; risk if Claude Code adds one); no `powershell` command generated |

### Cursor (research R4; minimum 2.4)

| Cap. | Route | Evidence | Gap / fallback |
|------|-------|----------|----------------|
| C1 | none | cursor.com/docs/hooks (`afterFileEdit` has no output; `postToolUse` documents no edited path) | **gap**: no feedback after edits. Fallback as Copilot; the Claude Code post-edit hook in `.claude/settings.json`, if present, is also run by Cursor (unverified whether its text reaches the agent) |
| C2 | `stop` `followup_message` | `host_cursor::stop_*` | `loop_limit` 5; `aborted`/`error` behaviour unverified; `cursor-agent` CLI per-event support unverified |
| C3 | none | cursor.com/docs/hooks | **gap**, as Copilot |
| C4 | `.cursor/mcp.json` with `${workspaceFolder}` | `cli_plugin_hosts::cursor_*`; cursor.com/docs/context/mcp | CLI asks to approve project servers |
| C5 | `.agents/skills/plumb/SKILL.md` | `cli_plugin_hosts::cursor_*`; cursor.com/docs/context/skills | with Claude Code's project layout also present, Cursor sees two `plumb` skills (behaviour unverified) |
| C6 | skill + `AGENTS.md` block | `cli_plugin_hosts::cursor_*`; cursor.com/docs/context/rules | — |
| C7 | MCP; notice in follow-up texts | `host_cursor::version_mismatch_*` | notice on a silent stop not shown |
| — | double run | `claude_guard::cursor_*` | guard FR-013 (marker `cursor_version`) |

## Changing an entry

An entry moves to verified e2e only by a passing e2e run recorded in tests/e2e/hosts/STATUS.md
(host version, date, transcript excerpt), in the same commit as the entry change. A gap that a
later host version closes (for example a documented edited path for Copilot) is a new spec, not a
silent change.
