# Contract: Command Line Interface

Binary: `plumb`. Every command accepts the global options below. Requirement IDs refer to
[spec.md](../spec.md).

## Global options

| Option | Default | Meaning |
|--------|---------|---------|
| `--root <dir>` | nearest ancestor of the working directory containing `plumb.toml` | Corpus root. All paths in output are relative to it. |
| `--format json\|text` | `text` | JSON output follows [output-json.md](output-json.md). Text is a rendering of the same result. |

## Commands

| Command | Purpose | Writes | Spec |
|---------|---------|--------|------|
| `validate` | Report every finding. | — | FR-009–FR-013b, FR-018a, FR-036 |
| `impact <target> [--soft] [--changed] [--baseline <lock>]` | Dependents of a file ID, file path or section address. `--changed` (path or ID only) restricts the changed items to the file's sections whose fingerprint differs from the baseline lock. | — | FR-014–FR-018b |
| `stale [--baseline <lock>]` | Stale dependents and their status. | — | FR-021–FR-023 |
| `lock [--check]` | Refuse on validation errors or unresolved stale dependents; otherwise write `plumb.lock`. `--check` only compares. | `plumb.lock` | FR-024–FR-025d |
| `ack <dependent> --on <dependency> --reason <text>` | Acknowledge one stale edge. | `plumb.acks` | FR-026–FR-029 |
| `ack --prune` | Remove acknowledgements whose fp differs from the current lock. | `plumb.acks` | FR-030 |
| `ack --normalize` | Rewrite `plumb.acks` in canonical form (after a union merge). Refuses on conflicting entries. | `plumb.acks` | FR-029 |
| `new <type> --title <text> [--id <id>]` | Create a file in the type's `dir` with an ID generated from the title. If that ID already exists, refuse and require `--id`; no automatic suffixes. | new `.md` | FR-034 |
| `link <source> <ref-type> <target>` | Insert a reference (frontmatter if source is a file, marker if a section). Idempotent. | one `.md` | FR-035 |
| `rename-id <old> <new>` | Rename an ID or section address everywhere, in one step. | `.md` files, lock, acks | FR-005a, FR-005b |
| `guide [--out <path>] [--check]` | Generate agent guidance (a Claude Code skill) from the schema. | guide file | FR-037, FR-038 |
| `graph` | Export the full graph. JSON only (text prints a summary). | — | FR-039 |
| `hook claude post-edit` | Claude Code PostToolUse adapter (below). | — | FR-031 |
| `hook claude stop` | Claude Code Stop adapter (below). | `plumb.lock` when passing | FR-032 |

`--baseline` reads a lock file from an explicit path. plumb never calls git (research R9).

## Exit codes (shared by all commands)

| Code | Meaning | Examples |
|------|---------|----------|
| 0 | Success; nothing to report. | Valid corpus; no unresolved stale dependents; lock written; check matches. |
| 1 | Negative result. Output lists why. | Findings; unresolved stale dependents; lock or guide check mismatch; `ack`/`link`/`new`/`rename-id` refused. |
| 2 | Usage error. | Unknown flag, missing argument (clap). |
| 3 | Schema error. | `plumb.toml` missing, unparsable, inconsistent, or missing a description. |
| 4 | No baseline. | `stale` or `impact --changed` with no lock and no `--baseline` (FR-023). |
| 5 | Input error; result incomplete. | Unreadable file, non-UTF-8 path, write failure, malformed lock or acks file. |

Any other code (for example 101 on panic) is a bug. JSON output, when requested, is written for
codes 0, 1, 3, 4 and 5, with `complete: false` whenever input could not be fully processed.

## Claude Code hook adapters

The adapters read the hook's JSON from stdin and write the JSON Claude Code expects, so hook
configuration needs no shell scripts or `jq` and works on Windows. Source: Claude Code hooks
reference (`code.claude.com/docs/en/hooks`), checked 2026-11-26; see research R11.

- **Translation only**: the adapters live in the CLI crate (`crates/plumb/src/hook.rs`) and contain no
  logic of their own. They parse stdin, call the same core operations as `impact --changed`,
  `validate`, `stale` and `lock`, and format the result. Every decision (what is affected, what is
  unresolved, whether to lock) comes from the core.
- **Minimum Claude Code version**: 2.1.143, the first version with the Stop-hook block cap that the
  stop adapter relies on. Documented in `docs/hooks.md` and the example settings.
- **Truncation is never silent** (Principle III): when the text would exceed the cap, the adapter
  cuts at a whole entry and MUST end with a line stating that the list is truncated, how many
  entries were omitted, and the exact command that shows the full list. Golden tests cover both the
  untruncated and the truncated output.

### `plumb hook claude post-edit`

- Reads `tool_input.file_path`; converts it to a corpus-relative path (backslashes accepted).
- Not a corpus file → exit 0, no output.
- Otherwise runs `impact --changed` on the file and prints:

  ```json
  {"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"plumb: …"}}
  ```

- `additionalContext` is plain text, capped at 9,000 characters (Claude Code caps it at 10,000),
  leaving room for the truncation notice, for example:
  `plumb: list truncated, 37 more entries omitted. Full list: plumb impact --changed rules/payment-terms.md`
- Validation findings in the edited file are included before the impact list.
- Exit 0 in all handled cases; the hook never blocks an edit.

### `plumb hook claude stop`

- Runs the completion check: validation plus `stale` against the committed lock.
- Unresolved dependents or findings → prints `{"decision":"block","reason":"…"}` (same cap and
  truncation notice as post-edit) and exits 0. Every `reason` MUST state the agent's three options
  explicitly:
  1. update the dependent;
  2. acknowledge it with a reason (`plumb ack <dependent> --on <dependency> --reason "…"`);
  3. report the unresolved dependents to the user.
- Passing → runs `lock`, prints nothing, exits 0.
- It blocks even when `stop_hook_active` is true: the spec requires that the agent cannot finish
  with unresolved dependents. Claude Code itself lets the agent stop after eight consecutive blocks
  without a tool call; CI's stale check against the target branch's lock (FR-025b) is the backstop
  for that case.

### Example `.claude/settings.json`

```json
{
  "hooks": {
    "PostToolUse": [
      { "matcher": "Edit|Write|MultiEdit",
        "hooks": [ { "type": "command", "command": "plumb hook claude post-edit", "timeout": 30 } ] }
    ],
    "Stop": [
      { "hooks": [ { "type": "command", "command": "plumb hook claude stop", "timeout": 60 } ] }
    ]
  }
}
```

The adapters use the corpus root found from the working directory, which Claude Code sets to the
project directory.
