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
| `impact <target> [--soft] [--changed] [--baseline <lock>]` | Dependents of a file ID, file path or section address. `--changed` (path or ID only) restricts the changed items to the file and those of its sections whose fingerprint differs from the baseline lock (`--baseline`, else the committed lock), or that the baseline lacks (a new file counts entirely); a section address is refused (`ref.malformed`). `--baseline` without `--changed` is a usage error (exit 2). A target that names an existing file relative to the working directory is taken as that file's corpus path. | — | FR-014–FR-018b |
| `stale [--baseline <lock>]` | Stale dependents and their status. | — | FR-021–FR-023 |
| `lock [--check]` | Refuse while unresolved stale dependents exist or while validation findings exist in touched files (below); otherwise write `plumb.lock`. Findings in untouched files are listed but do not prevent locking. `--check` only compares. | `plumb.lock` | FR-024–FR-025d |
| `ack <dependent> --on <dependency> --reason <text>` | Acknowledge one stale edge. | `plumb.acks` | FR-026–FR-029 |
| `ack --prune` | Remove acknowledgements whose fp differs from the current lock. | `plumb.acks` | FR-030 |
| `ack --normalize` | Rewrite `plumb.acks` in canonical form (after a union merge). Refuses on conflicting entries. | `plumb.acks` | FR-029 |
| `new <type> --title <text> [--id <id>]` | Create a file in the type's `dir` (`<dir>/<slug>.md`) with an ID generated from the title (research R6: lowercase ASCII letters and digits kept, other runs one hyphen, cut at a hyphen within `slug_max_len`) and every required field (`title` holds the title; the others are left empty and listed as `fill_in`). Refused (exit 1, nothing written) when the type is unknown, the slug is empty, `--id` is not valid for the type, or the ID already exists (the colliding file is named); no automatic suffixes. | new `.md` | FR-034 |
| `link <source> <ref-type> <target>` | Insert a reference: in the frontmatter `refs` if the source is a file (the list written to is sorted), as a marker at the end of the heading's marker block if it is a section. Idempotent. Refused (exit 1) with the finding and suggestion validation would give for the new reference (unknown type, target or anchor, self reference, ambiguity, a `forbid` constraint, a disallowed cycle); an unknown source is refused like an unknown target. Refused when `refs` cannot be rewritten without loss (a flow map, comments or blank lines inside it). | one `.md` | FR-035 |
| `rename-id <old> <new>` | Rename an ID or section address everywhere, in one step: an ID to an ID (valid for the type, not existing), an anchor within its file (rewriting the anchor marker), or an address that no longer exists but is in the lock to an existing one (after a section was moved by hand). Rewrites every reference, the acknowledgements and the lock (same fingerprints under the new addresses; `src` updated only for files that were untouched). Refused (exit 1, nothing written) when the new address exists or is not valid; a malformed or conflicting `plumb.acks` is an input error (exit 5, nothing written). | `.md` files, lock, acks | FR-005a, FR-005b |
| `guide [--out <path>] [--check]` | Generate agent guidance (a Claude Code skill) from the schema only; the corpus is not read. Default file: `.claude/skills/plumb/SKILL.md` below the corpus root, refused (exit 5) if any part of it below the root is a symbolic link. `--out` is relative to the working directory and may lie outside the root. `--check` writes nothing and exits 1 when the file is missing or differs (ignoring line endings and a byte-order mark). | guide file and its missing parent directories | FR-037, FR-038 |
| `graph` | Export the full graph. JSON only (text prints a summary: node, edge and cycle counts, then every finding that makes the export incomplete). | — | FR-039 |
| `hook claude post-edit` | Claude Code PostToolUse adapter (below). | — | FR-031 |
| `hook claude stop` | Claude Code Stop adapter (below). | `plumb.lock` when passing | FR-032 |

**`ack`**: exactly one form per call — `<dependent> --on <dependency> --reason <text>`, `--prune`
or `--normalize`; any other combination (a missing `--on` or `--reason` included) is a usage
error (exit 2). A refusal exits 1 with `result.refused` (`code`, `message`): an empty or
whitespace reason (`reason`), a pair that is not currently unresolved-stale against the committed
lock (`not-stale`, also without a lock), a deleted dependency (`deleted-dependency`), an existing
acknowledgement for that version (`already-acknowledged`), `--prune` without a lock (`no-lock`) or
while an entry it would remove still applies, i.e. the lock is out of date (`active-entry`), and
any write while `plumb.acks` has conflicting (`conflict`) or malformed (`malformed`) lines. A
malformed `plumb.acks` line is an input error for every command (exit 5, error kind `acks`) and
is reported by `validate` as `acks.malformed`. `plumb.acks` and `plumb.lock` are written
atomically (a new temporary file, then a rename) and never through a symbolic link: if either is
a link, the write is refused (exit 5).

`--baseline` reads a lock file from an explicit path, relative to the working directory. plumb
never calls git (research R9). A `--baseline` that is missing or malformed is an input error
(exit 5); plumb never falls back to the committed lock in that case.

**Writes** (`new`, `link`, `rename-id`, `lock`, `ack`, `guide` without `--out`): plumb never writes
through a symbolic link below the corpus root, at the file or at any directory on the way (an
in-root link could redirect a write onto `plumb.toml` or out of the corpus); such a write is
refused (exit 5) and nothing is written. Only a path the user names (`guide --out`) is written
where it points. Edits are applied as in research R15: every file is first written to a
temporary file next to it, then all are renamed; a failure before the renames writes nothing, and
a failed rename is reported path by path (exit 5). Files keep their CRLF line endings and
byte-order mark.

**`stale` without a baseline** (no `plumb.lock`, no `--baseline`): exit 4, `result.baseline` is
`null` and `errors` holds one entry of kind `no-baseline`.

**`lock` and an unreadable input**: `lock` writes nothing and exits 5 when any input could not
be read — an unreadable corpus file, or a committed `plumb.lock` that is empty, has no header or
has malformed lines (for example conflict markers). A lock written from partial input would
drop entries, and a partially read committed lock would hide staleness and touches. The error
says how to recover: after a merge conflict take either side and run `plumb lock` again
(FR-025c); to start over, delete `plumb.lock` and run `plumb lock` (every file then counts as
touched). `lock --check` compares the regenerated lock with the committed file after the same
normalization as corpus files (`\r\n` → `\n`, BOM removed); without a committed lock it is a
mismatch.

**Staleness status**: a stale entry is `updated` when its dependent (the reference's source: a
section, or the file for a frontmatter reference) has a different fingerprint than in the
baseline or is not in the baseline; otherwise `acknowledged` when an acknowledgement for the
pair records the dependency's current fingerprint (FR-022, FR-027); otherwise `unresolved`.

**Touched file**: a corpus file that is absent from the committed lock, or whose source hash
differs from the `src` recorded for it there. A file with a usable ID (valid and unambiguous) is
looked up by its ID's file node, so moving a file without changing it does not touch it
(FR-025d); a file without a usable ID is looked up by the file node with its path (contracts/lock-format.md). The source hash covers the
normalized content including markers and frontmatter, so marker-only and frontmatter-`refs`-only
edits count as touches, while line-ending and byte-order-mark differences do not. It
scopes which findings block `lock` and the stop hook (FR-024, FR-032). `plumb validate` always
reports and fails on every finding in the corpus.

## Discovery

How the CLI finds corpus files under the corpus root (the directory holding `plumb.toml`):

- Every file below the root is a candidate; it belongs to the corpus if its corpus-relative
  path (with `/` separators) matches `corpus.include` and not `corpus.exclude`
  (contracts/schema-toml.md). There are no built-in exclusions.
- Symbolic links are followed, to files and to directories; a corpus file reached through a
  link keeps the link's path. Following has no boundary: a link to `/` or to a large tree
  outside the corpus walks all of it (and matching files join the corpus). Do not point links
  outside intentionally included trees, or exclude them.
- A directory is not read at all when an exclude pattern `P/**` covers it; errors inside such a
  directory are not reported.
- Everything else that cannot be discovered or read is an input error with its corpus-relative
  path (exit 5, `complete: false`): a dangling link, a link loop, an unreadable directory or
  file, an entry that is not a regular file (a FIFO, socket or device, directly or through a
  link — never opened), a path that is not valid UTF-8 or not a valid corpus path, content
  that is not UTF-8.
- An error is reported only if something at or below its path could be a corpus file:
  - A path positively known not to be a directory (a FIFO, socket or device; a dangling link)
    is reported only if it matches `include` and not `exclude`.
  - Any other path (a directory, or one whose type cannot be determined: a permission error,
    a link whose target cannot be stat-ed, a link loop) is reported unless an exclude pattern
    `P/**` covers it. An excluded directory that is not covered this way (e.g.
    `exclude = ["secret"]`) may still hold corpus files (`secret/s.md`), so its error is
    reported.
- Error messages contain no absolute paths.
- Files are processed in byte order of their corpus-relative paths, whatever order the
  filesystem lists them in.

## Exit codes (shared by all commands)

| Code | Meaning | Examples |
|------|---------|----------|
| 0 | Success; nothing to report. | Valid corpus; no unresolved stale dependents; lock written; check matches. |
| 1 | Negative result. Output lists why. | Findings; unresolved stale dependents; lock or guide check mismatch; `ack`/`link`/`new`/`rename-id` refused; `impact` target refused (unknown, ambiguous, deleted, malformed). `impact` on a valid target exits 0 even when the corpus has findings; it reports their number (`validation_findings`). `graph` exits 1 when findings make the export incomplete (`complete: false`, FR-039); the export is still written. |
| 2 | Usage error. | Unknown flag, missing argument (clap). |
| 3 | Schema error. | `plumb.toml` missing, unparsable, inconsistent, or missing a description. |
| 4 | No baseline. | `stale` or `impact --changed` with no lock and no `--baseline` (FR-023). |
| 5 | Input error; result incomplete. | Unreadable file, non-UTF-8 path, write failure, malformed lock or acks file. |

Precedence when several apply: 3 (schema) before anything else; then 5 whenever any input could
not be read (non-UTF-8 content or path, unreadable file, malformed lock or acks file) — such
content is also reported as `file.encoding` findings where it has a path; otherwise 1 whenever
findings exist, even if `complete` is false because malformed or unsupported frontmatter left
references unprocessed (that is a finding, not an input error); otherwise 0.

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
- **What is capped**: every variable-length list — the edited file's findings, the dependents,
  the unresolved dependents, the findings in touched files, and input errors — is a list of
  entries cut at a whole entry; only fixed short lines (the three options, the no-lock line, the
  error prefix, list headings) are always kept, and every line is clipped to 500 characters
  (ending in `…`). The truncation line names the command that lists each cut list in full
  (`plumb validate`, `plumb impact --changed <file>`, `plumb stale`), joined with `; `. One short
  error is reported in the single-line form below; several errors as a count line followed by
  the list.
- **Output formats** (Principle IV): by default the adapters print Claude Code's hook JSON. With
  `--format json` they print the plumb envelope (`plumb_format`, `command: "hook claude post-edit"`
  or `"hook claude stop"`, `complete`, `errors`), with `result` =
  `{ "claude": <the Claude payload>, "truncated": bool, "omitted": n }`; `claude` is `null` when
  the adapter prints nothing in Claude mode (a file outside the corpus, a passing stop). Both
  outputs are part of the contract and golden-tested.
- **Never fail open** (Principle III): the adapters always exit 0, because Claude Code treats any
  exit code other than 0 or 2 as a non-blocking error and would let the agent finish. Errors are
  reported inside the payload instead (below).
- **Project-level settings only**: the hooks belong in the corpus repository's
  `.claude/settings.json`, never in user-level settings. Outside a plumb corpus they report an
  error by design. Documented in `docs/hooks.md`.

### `plumb hook claude post-edit`

- Reads `tool_input.file_path`; converts it to a corpus-relative path (backslashes accepted).
- No `plumb.toml` found, schema error or unreadable input → `additionalContext` starts with
  `plumb: ERROR — impact could not be computed:` followed by the error. Never silent.
- A file outside the corpus root (for example source code), or inside it but not a corpus file
  (excluded or not markdown) → no output.
- No lock yet → every section of the edited file counts as changed, and the text starts with
  `plumb: no lock yet — showing all dependents of this file.`
- Otherwise runs `impact --changed` on the file and prints:

  ```json
  {"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"plumb: …"}}
  ```

- `additionalContext` is plain text, capped at 9,000 characters (Claude Code caps it at 10,000),
  leaving room for the truncation notice, for example:
  `plumb: list truncated, 37 more entries omitted. Full list: plumb impact --changed rules/payment-terms.md`
- Validation findings in the edited file are included before the impact list.
- Any input error (an unreadable or non-UTF-8 corpus file, a malformed lock or acks file) and
  hook input that is not JSON or has no `tool_input.file_path` are reported like a missing
  `plumb.toml`: `plumb: ERROR — impact could not be computed: …`.
- A file whose content did not change since the lock (formatting, markers or frontmatter
  references only) reports that no dependents are affected. A corpus file that cannot be
  resolved (no or duplicate ID) reports why instead of an impact list.
- Always exit 0; the hook never blocks an edit.

### `plumb hook claude stop`

- Runs the completion check, the same check `lock` applies (FR-024): unresolved stale dependents
  against the committed lock (whole corpus), plus validation findings in touched files.
- Unresolved dependents or findings in touched files → prints `{"decision":"block","reason":"…"}`
  (same cap and truncation notice as post-edit) and exits 0. Every `reason` MUST state the agent's
  three options explicitly:
  1. update the dependent;
  2. acknowledge it with a reason (`plumb ack <dependent> --on <dependency> --reason "…"`);
  3. report the unresolved dependents to the user.
  Findings in touched files are listed with the instruction to fix them.
- No `plumb.toml` found, schema error or unreadable input (also hook input that is not a JSON
  object, and a failed lock write) →
  `{"decision":"block","reason":"plumb could not check completion: <error>. Fix the error or report it to the user."}`,
  exit 0.
- The three options come first in the reason, so truncation never cuts them; the entries are
  the unresolved dependents, then the findings. The truncation line's command is `plumb stale`,
  `plumb validate`, or `plumb stale; plumb validate`, depending on what was cut.
- Passing → runs `lock` (which succeeds under the same rule), prints nothing, exits 0. Findings in
  untouched files never block the agent or the lock; `plumb validate` in CI reports them.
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
        "hooks": [ { "type": "command", "command": "plumb --root kb hook claude post-edit", "timeout": 30 } ] }
    ],
    "Stop": [
      { "hooks": [ { "type": "command", "command": "plumb --root kb hook claude stop", "timeout": 60 } ] }
    ]
  }
}
```

Set `--root` (relative to the project directory, where Claude Code runs hooks) whenever the corpus
is not the project root; `kb` above is an example. Without `--root`, the adapters search upward from
the working directory, and finding no `plumb.toml` is reported as an error, never ignored.
