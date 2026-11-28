# Contract: CLI changes (spec 005)

Covers FR-005, FR-011, FR-016–FR-024, FR-030, FR-031. Everything not named here is unchanged
from 001–004 (002 contracts/cli.md and contracts/plugin.md).

## Global option `--git-project-dir` (new; research R11)

`plumb [--git-project-dir] …`: the project directory is the top level of the git work tree that
contains the working directory: the nearest ancestor (the working directory included) with a
`.git` entry (directory or file). A relative `--root` then resolves against it, as with
`--project-dir` (002/FR-029).

- Mutually exclusive with `--project-dir` (exit 2).
- No `.git` entry up to the filesystem root: the command's usual root error (002/FR-030) with
  `no git work tree above the working directory <cwd> (--git-project-dir)`; hooks report it inside
  their output (stop blocks).
- Only plumb's generated non-Claude hook and MCP commands pass it; never needed by hand.

## `plumb hook <host> post-edit` and `plumb hook <host> stop` (new hosts)

`plumb [global options] hook codex|gemini|copilot|cursor post-edit|stop`

- Reads the host's hook payload from stdin; writes exactly the host's documented output to stdout
  (contracts/hosts/<host>.md), nothing else; diagnostics never go to stdout.
- Exit code always 0 (FR-007). Errors are reported inside the output: post-edit → context for the
  agent starting `plumb: ERROR — impact could not be computed:`; stop → a block with
  `plumb could not check completion: … Fix the error; the stop stays blocked until plumb can check
  completion.` (002 texts).
- Project directory: `--git-project-dir` / `--project-dir`, else the host's variable
  (`GEMINI_PROJECT_DIR`, `CURSOR_PROJECT_DIR`), else `CLAUDE_PROJECT_DIR` if set (Gemini and Cursor
  set it for compatibility), else the working directory (FR-011).
- `--expect-version`: the notice is the first line of the delivered text (FR-009).
- `--format json`: the hook envelope (data-model.md); `command` is `hook <host> <event>`.
- An unknown host or event: clap usage error (exit 2) — the host is never left without a
  generated config pointing to a missing command, because generation and commands ship together.

`plumb hook claude …`: unchanged (002), plus the FR-015 no-op (contracts/hosts/claude-code.md).

## `plumb plugin` (changed)

`plumb [--root <corpus>] [--project-dir <dir>] plugin [--host <list>] [--git-hook] [--layout plugin|project] [--project] [--out <dir>] [--check]`

- `--host <list>`: comma-separated, any of `claude-code`, `codex`, `gemini`, `copilot`, `cursor`,
  or `all` (= all five, in that order). Repeats and duplicates are merged; order of output is the
  HostId order. An unknown name: exit 2 naming the valid ones.
- **No `--host`**: exactly today's behaviour and bytes (Claude Code, 002 layouts). FR-016.
- `--layout`, `--project`, `--out` are Claude Code options: given while `claude-code` is not
  selected → exit 2 (`host-options`); with `claude-code` selected they apply to it only.
- For each selected host the files of contracts/hosts/<host>.md are planned; a path needed by
  several hosts is planned once (FR-019). Everything is read, parsed and checked before anything
  is written (002); one failing path → nothing written, exit 5.
- Refusals (exit 1, `refused`): 002's `root-outside-project`, `plugin-in-corpus` (now checked for
  every planned path, including `AGENTS.md`, `GEMINI.md` and `.agents/skills/plumb/SKILL.md`),
  `marketplace-name`; new `git-hook-location` (below).
- Input errors (exit 5): 002's (symlink on the path, unparseable JSON, unwritable), plus
  `managed-block` (damaged markers), an unparseable `.codex/config.toml`, and `mcp_servers.plumb`
  defined in `.codex/config.toml` outside plumb's block.
- `--check`: writes nothing; per path `match` / `missing` / `differs` (managed blocks compared by
  block text, JSON keys as values, owned files byte for byte); exit 1 on any mismatch (FR-020).
- Text output: 002's lines per path, each followed by its hosts in brackets when `--host` is
  given, then one line per selected host with a gap: `<host>: gap <capability>: <gap>; fallback:
  <fallback>` (from the parity source, FR-024, FR-027).
- JSON: 002's `plugin` result plus `paths[].hosts` and `hosts[]` (data-model.md), only when
  `--host` or `--git-hook` is given.

### `--git-hook` (new; FR-030, FR-031, research R15)

- Writes (or with `--check` compares) plumb's managed block in `.git/hooks/pre-commit` below the
  project directory. Works with or without `--host` (without `--host` only the git hook is
  written; the Claude Code default files are not touched).
- Refused (`git-hook-location`, exit 1, nothing written) when `<project>/.git` is not a directory
  (worktree, submodule) or `<project>/.git/config` sets `hooksPath` in `[core]`; the fix names the
  manual installation section of docs/hosts.md.
- An absent file is created with `#!/bin/sh`, the block, and mode 0755; an existing file keeps its
  bytes outside the block and gains the executable bits for the owner if missing (reported as
  `written`).
- Block text: research R15. Behaviour at commit time: `plumb check` exit 0 → `plumb lock --check`
  must pass, else refuse with the instruction; exit 6 → allow (the items and questions were
  printed by `plumb check`); any other exit → refuse.

## Exit codes

Unchanged table (001 contracts/cli.md); `plugin` uses 0/1/2/3/5 as in 002.
