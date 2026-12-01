# Contract: MCP additions (009)

Delta to [002 mcp.md](../../002-agent-context/contracts/mcp.md); its result shape, argument-error
convention and text cap apply unchanged.

## `initialize.instructions` (FR-041)

The root is resolved once at `initialize`, as for tool calls.

With a corpus, today's `INSTRUCTIONS` is followed by:

```text
 The `skill` tool returns plumb's workflow skills (onboard, relate, edit, maintain).
```

Without a corpus, `NO_CORPUS_INSTRUCTIONS` is:

```text
No plumb.toml was found at the corpus root plumb resolved (the project directory, or --root), so plumb is not set up there. Call the `skill` tool with {"name": "onboard"} and follow it; it starts with `plumb init`, which drafts plumb.toml from the repository layout. Restart this MCP server after `plumb init`.
```

## Tool `skill` (FR-040)

- It is listed in every `tools/list`, last, with or without a schema.
- `inputSchema`: `{"type": "object", "properties": {"name": {"type": "string", "enum": [<skills::list() names>]}}, "required": ["name"]}`.
- `outputSchema`: from `schemas/skill.schema.json` (the print shape).
- Result, as in 002:
  - `structuredContent` is the `plumb skill <name> --format json` envelope (`result.name`,
    `result.body`), plus `exit_code` and `guidance`;
  - `result.body` is byte-equal to the stdout of `plumb skill <name>`;
  - `content[0]` is that text under 002's cap.
- An unknown name gives `isError: true` with the usage envelope of `plumb skill <name>` (exit 2),
  following 002's argument-error convention.
- It reads no file and needs no corpus.

Corpus tools without a corpus answer with the no-corpus error, as today; its message carries the
FR-001 sentence.
