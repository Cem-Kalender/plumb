# Contract: CLI changes in 002

Delta to [001's CLI contract](../../001-plumb-consistency-cli/contracts/cli.md); everything not
mentioned here is unchanged. Requirement IDs refer to [spec.md](../spec.md).

## Global options

| Option | Default | Meaning |
|--------|---------|---------|
| `--root <dir>` | as 001 | Relative values resolve against `--cwd`, except in `hook` and `mcp`, where they resolve against `CLAUDE_PROJECT_DIR` when set (FR-029, research R7). |
| `--cwd <dir>` | process working directory | New. The working directory for resolving relative paths and for path errors (FR-030, R9). |
| `--project-dir <dir>` | `CLAUDE_PROJECT_DIR` (hook and mcp only) | New. Explicit project directory for root resolution; pinned in tests (FR-029, R9). |
| `--expect-version <version>` | none | New. Written by `plumb plugin` into every hook and MCP command. If it differs from the binary's version, every hook output (post-edit `additionalContext`, stop `reason` or `systemMessage`) and every MCP tool result starts with `plumb: version mismatch — plugin generated for <v1>, running <v2>; install <v1> or run plumb plugin again.` The command otherwise runs normally (FR-046). |
| `--format json\|text` | `text` | Unchanged. |

## New commands

| Command | Purpose | Writes | Exit | Spec |
|---------|---------|--------|------|------|
| `escalate <dependent> --on <dependency> [--origin <address>] --question <text>` | Escalate an unresolved stale pair. `--origin` selects a passed-on pair when the dependent has several origins on that dependency. | `plumb.escalations` | 0; 1 refused | FR-001–FR-003 |
| `escalate --finding <path> --rule <rule> --value <value> --question <text>` | Escalate a finding in a touched file; `<path>` is corpus-relative or relative to `--cwd`. | `plumb.escalations` | 0; 1 refused | FR-004a |
| `escalate --prune` | Remove escalations that no longer apply. | `plumb.escalations` | 0; 1 refused (`no-lock`) | FR-006 |
| `escalate --normalize` | Canonical form after a union merge. | `plumb.escalations` | 0; 1 refused (`conflict`) | FR-006 |
| `requirements <target> [--soft]` | Upstream view (file ID, path or section address). | — | 0; 1 target refused | FR-025, FR-026 |
| `check` | The completion check by hand; read-only. | — | 0 complete, 6 waiting on the user, 1 blocked | FR-010, FR-034 |
| `status` | Plain-language overview with next step. | — | 0; 3, 5 on errors | FR-035, FR-036 |
| `mcp` | MCP server on stdio ([mcp.md](mcp.md)). Runs until stdin closes. | as the tools | 0 on clean shutdown | FR-040–FR-044 |
| `plugin [--layout plugin\|project] [--project] [--out <dir>] [--check]` | Generate the Claude Code plugin or the FR-045b project files ([plugin.md](plugin.md)). | plugin files; with `--project` the marketplace and settings keys; `--layout project`: project settings hooks, `.mcp.json`, skill | 0; 1 refused or check mismatch; 2 wrong options; 3 schema; 5 unreadable, invalid JSON, symbolic link or write failure | FR-045–FR-045c |

Escalate refusal codes (`result.refused.code`): `question` (empty), `not-stale`,
`not-unresolved` (acknowledged, updated or already escalated), `deleted-dependency`,
`ambiguous-origin` (several origins, no `--origin`), `no-finding`, `untouched` (finding in an
untouched file), `already-escalated`, `no-lock`, `conflict`, `malformed`.

## Changed commands

| Command | Change | Spec |
|---------|--------|------|
| `ack <dependent> --on <dependency> --reason <text>` | New options `--caveat <text>` (non-empty) and `--origin <address>` (as escalate). Removes the matching escalation entry in the same write (`edits` lists `plumb.escalations`). | FR-007, FR-022, FR-039 |
| `ack --prune` | Also compares `origin_fp`. | FR-024 |
| `stale [--baseline <lock>] [--baseline-snapshot <file>]` | Reports `escalated`, passed-on pairs, old/new text and requirements (text: one indented `direct <distance> <address> …` line per requirement, as `plumb requirements` prints it). Old text comes from `--baseline-snapshot`, else `plumb.snapshot` next to the baseline lock (`--baseline`'s directory), else the committed one. Exit: 1 if any unresolved; else 6 if any escalated; else 0 (4 as before). | FR-008, FR-016, FR-017 |
| `lock [--check]` | Also refuses on escalated pairs and lists questions. The refusal summary uses the counts and words of `stale`: `plumb lock: refused (<n> unresolved, <m> escalated, <k> finding(s) in touched files[, <j> escalated finding(s)])`; an escalated pair is never counted as unresolved. Writes `plumb.snapshot` with `plumb.lock`; `--check` compares both. | FR-009, FR-014, FR-015 |
| `impact <target> …` | Text output without `--changed` uses "Queried" and "Review if this changes"; the warning counts declared documents, sections and references missing from the graph (`validation_findings` keeps its meaning, new `graph_findings` holds that count and drives the warning). Post-edit output adds requirements. | FR-037, FR-038 |
| `validate` | Shows the question of escalated findings; reports `escalations.*` file rules. Exit unchanged. | FR-004b, FR-013 |
| `rename-id` | Also rewrites `plumb.escalations` and re-keys `plumb.snapshot`. | FR-055 |
| `guide` | Adds the corpus root (relative to the project directory, i.e. the parent of the guide's `.claude` directory, else the guide file's directory) and the decision rules. | FR-031, FR-048–FR-051 |

## Exit codes (addition)

| Code | Meaning | Used by |
|------|---------|---------|
| 6 | Waiting on the user: nothing is unresolved, at least one open item is escalated. | `stale`, `check` |

Precedence: 3, then 5, then 1, then 6, then 0. `lock` refusals stay 1.

## Hook adapters (changed)

### `plumb hook claude post-edit`

As 001, plus: root resolution per FR-029; one block after the dependents lists the direct
requirements, with text, of the innermost changed items (changed addresses that contain no other
changed address; a frontmatter-only change is the file, so all of its requirements) (FR-028), one `direct <distance> <address> (<class>) via … — text: …` line each, as `plumb requirements` prints its direct entries (the distance is always 1; the label is `direct`, as in the dependents block, never a running number). A whole-document requirement's text is the document without its frontmatter (data-model `RequirementEntry.text`). Errors show `cwd` and the resolved root (FR-030).

### `plumb hook claude stop`

| Completion outcome | Output (exit 0 always) |
|--------------------|------------------------|
| complete | Runs `lock`. Prints nothing, or `{"systemMessage":"plumb: …caveats…"}` when new caveats exist (research R8). |
| waiting on the user | No lock. `{"systemMessage":"plumb: waiting on your decision — …questions…; caveats…"}`; no `decision`, so the stop proceeds and the agent's final message is kept (FR-012). |
| blocked | `{"decision":"block","reason":"…"}`. The reason starts with the options (pairs: update; acknowledge only if it still holds, `plumb ack … --reason "…"`; escalate, `plumb escalate … --question "…"`. Findings: fix; or escalate with `plumb escalate --finding …`), then the unresolved pairs with old → new diff, then one block with the direct requirements of each changed address (the dependency, or the origin of a passed-on pair), listed once per address, then the findings, then one line naming escalated items as waiting on the user (FR-011). |
| error | As 001: block with the error, now including `cwd` and the resolved root. |

Caps and truncation exactly as 001 (9,000 characters; whole entries; announced). The `stop_hook_active`
behavior of 001 is unchanged.
