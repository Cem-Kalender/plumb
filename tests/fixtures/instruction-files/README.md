# Instruction files in the corpus (006 US1)

The 006 example schema (instruction files not excluded, the `instructions` type). `AGENTS.md`
has frontmatter, text and plumb's managed block (whose text names a path, a link and IDs, none
of which is read); `CLAUDE.md` and the nested `docs/GEMINI.md` have no block; `owned/AGENTS.md`
holds only a block (plumb-owned, not a document); `definitions/markers-in-code.md` quotes the
block markers in a fenced block, a blockquote and a list item (content, no block, no finding).
`rules/retention.md` requires `agent-agents` and `agent-agents#workflow`, so both are in
`plumb.snapshot`. Expected: no findings, one plumb-owned file. The CRLF and mixed-line-ending
variants are derived in `crates/plumb/tests/cli_instruction_files.rs`.
