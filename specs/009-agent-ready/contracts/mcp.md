# Contract: MCP additions (009)

Delta to [002 mcp.md](../../002-agent-context/contracts/mcp.md).

## `initialize.instructions` (FR-041)

The root is resolved once at `initialize`, as for tool calls.

- Corpus found: today's `INSTRUCTIONS` followed by: ` The \`skill\` tool returns plumb's workflow
  skills (onboard, relate, edit, maintain).`
- No corpus: `NO_CORPUS_INSTRUCTIONS`: `No plumb.toml was found at the corpus root plumb resolved (the project directory, or
  --root), so plumb is not set up there. Call the \`skill\` tool with {"name": "onboard"} and follow it; it starts with \`plumb
  init\`, which drafts plumb.toml from the repository layout.`

## Tool `skill` (FR-040)

- Listed in every `tools/list`, before or without a schema; position: last.
- `inputSchema`: `{"type": "object", "properties": {"name": {"type": "string", "enum":
  ["onboard", "relate", "edit", "maintain"]}}, "required": ["name"]}`.
- Result: one text content item whose text is the skill body, byte-equal to `plumb skill
  <name>`; `isError: false`. An unknown name is the protocol's invalid-params error.
- It reads no file and needs no corpus.

Corpus tools without a corpus answer with the no-corpus error as today; its message carries the
FR-001 sentence.
