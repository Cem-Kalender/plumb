# plumb in Claude Code: plugin, MCP tools and guide

`plumb plugin` generates everything an agent in Claude Code needs to work with a plumb corpus:
the post-edit and stop hooks ([hooks.md](hooks.md)), the schema guide as a skill, and the
`plumb` MCP server with one tool per command (`status`, `check`, `validate`, `impact`,
`requirements`, `stale`, `ack`, `escalate`, `new`, `link`, `rename_id`, `lock`, from 003
`coverage`, `mentions`, `ref_profile`, from 009 `skill`, which returns plumb's workflow
skills and works without a corpus, and from 010 `anchor`, which gives a section an anchor,
`related`, which lists the sections of other documents most related to a subject (advisory,
never writes), and `sections`, which exports every section with its address, prose and
signals for an external retriever (never writes; [semantic-linking.md](semantic-linking.md))).
The files are
generated from `plumb.toml`, the corpus root and the plumb version only, committed with the
repository, and checked in CI with `--check` (spec FR-045–FR-047, contracts/plugin.md).

Other agent hosts (Codex CLI, Gemini CLI, GitHub Copilot, Cursor): [hosts.md](hosts.md).

## Install the plumb binary first

The plugin does not contain plumb. Install the binary separately on every machine that runs
Claude Code for this repository (one binary per platform; see the README), at the version the
plugin was generated with. Every generated command passes `--expect-version <version>`:

- if `plumb` is not installed, Claude Code shows its own command error for the hook or the MCP
  server ("command not found");
- if another version is installed, every hook output and every MCP tool result starts with
  `plumb: version mismatch — plugin generated for <v1>, running <v2>; install <v1> or run plumb
  plugin again.`, and plumb otherwise works normally.

Minimum versions: Claude Code 2.1.332 (the version the plugin layout, the MCP protocol version
`2025-11-25` and the hooks were checked with; the stop hook needs at least 2.1.143) and the plumb
version that wrote the plugin.

## One step: generate and commit

Two layouts. Which one Claude Code accepts for everyone who opens the repository depends on
whether it honors a repository-local marketplace after the folder is trusted; that interactive
check is still open (spike T001), so plumb writes both, and **the default may change** once the
check is done.

### Plugin (default)

From the project directory (the directory Claude Code is started in), with the corpus at `kb/`:

```sh
plumb --root kb plugin --project
git add .claude .claude-plugin && git commit -m "Add the plumb plugin"
```

This writes the plugin directory `.claude/plumb/` (`.claude-plugin/plugin.json`,
`hooks/hooks.json`, `.mcp.json`, `skills/plumb/SKILL.md`), the repository marketplace
`.claude-plugin/marketplace.json` (`plumb-local`) and two keys in the project
`.claude/settings.json`: `extraKnownMarketplaces.plumb-local` and
`enabledPlugins["plumb@plumb-local"]`. Without `--project`, only the plugin directory is written.
Example output: `examples/claude-code/plugin/`.

### Project files (fallback, `--layout project`)

```sh
plumb --root kb plugin --layout project
git add .claude .mcp.json && git commit -m "Add plumb for Claude Code"
```

This writes the same hooks into the project `.claude/settings.json`, the MCP server into the
project `.mcp.json` and the guide into `.claude/skills/plumb/SKILL.md`, without a plugin
wrapper. Example output: `examples/claude-code/project/`. The MCP server's entry in the project
`.mcp.json` names the corpus root relatively (`--root kb`): Claude Code expands
`${CLAUDE_PROJECT_DIR}` in a plugin's `.mcp.json` but not in a project `.mcp.json` (found with
Claude Code 2.1.332), where the literal text made every tool call fail. plumb resolves the
relative root against `CLAUDE_PROJECT_DIR` when the server gets it, otherwise against the
server's working directory; which of the two Claude Code provides to a project server is not
yet verified by a run.

### What plumb changes in your files

`plumb plugin` writes only below the project directory and never user-level settings. In the
shared files (`.claude/settings.json`, `.mcp.json`, `.claude-plugin/marketplace.json`) it sets
only its own keys (in `hooks`, only its own matcher groups) and keeps everything else, in its
order. It refuses a file that is not valid JSON and any path that is or passes through a
symbolic link, writes atomically, and refuses to generate files that would become corpus files
(`plugin-in-corpus`: exclude them, for example with `**/.*/**`). `AGENTS.md` and `GEMINI.md` are
the exception (spec 006): plumb writes only its block there, which the corpus does not read
([hosts.md](hosts.md)).

`plumb lock` writes `plumb.snapshot` next to `plumb.lock`: plumb's record of the texts as of the
last lock (for the old → new text of a change), not live content. A plain text search finds
corpus text in it too; the guide tells the agent to read the corpus file instead.

### Keep it current

After changing `plumb.toml`, moving the corpus or upgrading plumb, run the same command again.
In CI, `--check` writes nothing and fails when a generated file or one of plumb's keys differs:

```sh
plumb --root kb plugin --project --check
```

## User-level skills

`plumb skill --install` writes plumb's five workflow skills to
`~/.claude/skills/plumb-<name>/SKILL.md` (and to `~/.agents/skills` for the other hosts,
[hosts.md](hosts.md#user-level-skills)): `plumb-onboard`, `plumb-relate`, `plumb-discover`,
`plumb-edit` and `plumb-maintain`. Claude Code documents `~/.claude/skills` as the folder of personal skills,
available in every project; plumb's tests check the files, not that Claude Code loads them. The
skills hold the workflow only and defer to the repository's own skill, the one `plumb plugin`
generates from `plumb.toml`. Each installed file carries `metadata.generator: plumb` and the
plumb version; install overwrites only such files, and `plumb skill --install --check` exits 1
after an upgrade until install runs again.

## Trust and approval prompts

Claude Code asks each developer to trust the folder before repository settings (and the
repository marketplace) apply, and asks before it starts project MCP servers (the project
`.mcp.json` of the fallback layout). Accept both for plumb to run. Until then the hooks, the
skill and the tools are simply not active; the CLI and CI are unaffected (FR-045a, FR-047).

## Headless runs

`claude -p` does not load repository marketplaces. Load the plugin directory directly:

```sh
claude --plugin-dir .claude/plumb -p "…"
```

In the plugin layout the hooks and the MCP server find the corpus through
`${CLAUDE_PROJECT_DIR}`, so they work from any working directory and also when Claude Code runs
the plugin from a copy.

## The MCP tools

Each tool runs the command of the same name and returns its `--format json` result as
`structuredContent`, plus `exit_code`, `guidance` (the next step) and, when a list was cut,
`truncation` ([contracts/mcp.md](../specs/002-agent-context/contracts/mcp.md)). Claude Code shows
the model only `structuredContent`, so everything is there. Large results are cut at whole
entries at 40,000 characters, never silently; `address`, `path` and `limit` narrow a call. A
wrong argument comes back as a tool result with `isError: true` that names the argument.

Three tools answer whole-corpus questions in one call (spec 003,
[contracts/mcp.md](../specs/003-agent-knowledge-access/contracts/mcp.md)): `coverage` ("which X
have no path to (or from) any Y", over the reference types you choose), `mentions` (text that
names a document, section, configured name or defined term without a declared reference;
advisory, never blocks) and `ref_profile` (which source type → target type pairs occur per
reference type, with suggested constraints; never writes). `impact`, `requirements` and `stale`
cover declared references only (hard ones for `stale`): their results say so in `covers`, in the
text and in `guidance`, and `initialize.instructions` says it too.

The `skill` tool returns plumb's workflow skills (`onboard`, `relate`, `discover`, `edit`,
`maintain`): the same text as `plumb skill <name>`. It needs no corpus.

`initialize.instructions` depends on whether the root resolves to a corpus when the client
connects ([009 contracts/mcp.md](../specs/009-agent-ready/contracts/mcp.md)):

- With a `plumb.toml`, it is the text above (call `requirements` before a change, `check` before
  you finish, `coverage` for "no path" questions), plus one sentence that names the `skill` tool.
- Without one (none in the project directory or its parents, or none at `--root`), it says that
  plumb is not set up there: call `skill` with `{"name": "onboard"}` and follow it, starting with
  `plumb init`, then restart the MCP server.

## Validation

`claude plugin validate .claude/plumb` and `claude plugin validate .` (the marketplace) pass with
Claude Code 2.1.332 for the generated example; the only notes are the plugin-directory
submission checks (README, LICENSE, icon) and the marketplace's missing author information,
which do not matter for a repository-local plugin. The interactive check (trust the folder, then
see the hooks, the skill and the tools active) is recorded here when it has been done (T093).
