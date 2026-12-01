# Contract: MCP additions (009)

Delta to [002 mcp.md](../../002-agent-context/contracts/mcp.md); its result shape, argument-error
convention and text cap apply unchanged.

## `initialize.instructions` (FR-041)

`initialize` now resolves the root once, as tool calls do (new in 009).

With a corpus, today's `INSTRUCTIONS` is followed by:

```text
 The `skill` tool returns plumb's workflow skills (onboard, relate, edit, maintain).
```

Without a corpus, `NO_CORPUS_INSTRUCTIONS` is:

```text
No plumb.toml was found in the project directory or its parents (or at --root), so plumb is not set up there. Call the `skill` tool with {"name": "onboard"} and follow it; its first command is `plumb init`, which drafts plumb.toml from the repository layout. Restart this MCP server after `plumb init`.
```

## Tool `skill` (FR-040)

- It is listed in every `tools/list`, last, with or without a schema.
- `inputSchema`: `{"type": "object", "properties": {"name": {"type": "string", "enum": [<skills::list() names, registry order>]}}, "required": ["name"]}`.
- `outputSchema`: the whole `SkillResult` schema of `schemas/skill.schema.json`.
- Result, as in 002:
  - `structuredContent` is the `plumb skill <name> --format json` envelope (`result.name`,
    `result.body`), plus `exit_code` and `guidance`;
  - `result.body` is byte-equal to the stdout of `plumb skill <name>`;
  - `content[0]` is the whole body, preceded only by 002 FR-046's version-mismatch line when
    `--expect-version` differs (`structuredContent.result.body` stays byte-equal): the `skill` tool is exempt from both of 002's caps (the 9,000-character text cap and
    the JSON cap), because a body has
    no entries that could be dropped;
  - `guidance` is `{kind: "none", message: "Follow the skill.", command: null}`.
- An unknown name gives `isError: true` with the usage envelope of `plumb skill <name>` (exit 2),
  following 002's argument-error convention.
- It reads no file and needs no corpus.

Corpus tools without a corpus answer with the no-corpus error, as today; its message carries the
FR-001 sentence.
