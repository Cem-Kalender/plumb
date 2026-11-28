# Contract: CLI changes (spec 005)

Covers FR-004, FR-014–FR-023. Everything not named here is unchanged from 001–004 (002
contracts/cli.md and contracts/plugin.md). No new global option.

## `plumb hook <host> <event>` (new hosts)

`plumb [global options] hook codex post-edit|stop`, `hook gemini post-edit|stop`,
`hook copilot stop`, `hook cursor stop`

- Reads the host's hook payload from stdin; writes exactly the host's documented output to stdout
  (contracts/hosts/<host>.md): one JSON object, `{}` when there is nothing to say; diagnostics never
  on stdout.
- Exit code always 0; errors inside the output with 002's texts (`plumb: ERROR — impact could not
  be computed: …` as post-edit context; `plumb could not check completion: … Fix the error; the
  stop stays blocked until plumb can check completion.` as a block).
- Project directory and relative `--root`: the existing rules (`--project-dir`, else
  `CLAUDE_PROJECT_DIR`, else the working directory; 002/FR-029, FR-030).
- `--expect-version`: the existing notice, first line of the delivered text.
- `--format json`: the hook envelope (data-model.md "Unchanged").
- An event a host does not have (`hook copilot post-edit`): clap usage error, exit 2.

`plumb hook claude …`: unchanged (002), plus the guard of contracts/hosts/claude-code.md.

## `plumb plugin` (changed)

`plumb [--root <corpus>] [--project-dir <dir>] plugin [--host <list>] [--layout plugin|project] [--project] [--out <dir>] [--check]`

- `--host <list>`: comma-separated, any of `claude-code`, `codex`, `gemini`, `copilot`, `cursor`,
  or `all` (all five). Duplicates merged; output in HostId order. Unknown name → exit 2 naming the
  valid ones.
- **No `--host`**: exactly today's behaviour and bytes.
- `--layout`, `--project`, `--out` are Claude Code options: given without `claude-code` selected →
  exit 2; otherwise they apply to Claude Code only.
- Each selected host's files (contracts/hosts/<host>.md) are planned; a shared path once. Everything
  is read, parsed and checked before anything is written; one failing path → nothing written.
- Refusals (exit 1): 002's `root-outside-project`, `plugin-in-corpus` (checked for every planned
  path, including `AGENTS.md`, `GEMINI.md` and `.agents/skills/plumb/SKILL.md`),
  `marketplace-name`.
- Input errors (exit 5): 002's (symlink, unparseable JSON, unwritable) plus damaged managed-block
  markers, an unparseable `.codex/config.toml`, `mcp_servers.plumb` defined outside plumb's block,
  and a `.cursor/hooks.json` whose `version` is not 1.
- `--check`: writes nothing; 002's per-path states (`match`, `missing`, `differs`; managed blocks
  compared by block text, JSON keys by value, owned files byte for byte); exit 1 on any mismatch.
- Result and text output: 002's format, unchanged (FR-023).

## Exit codes

Unchanged table (001 contracts/cli.md).
