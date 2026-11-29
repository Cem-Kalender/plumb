# Damaged managed blocks (006 US1, FR-004, FR-005, FR-007a)

Each `Damage` case of plumb's block markers in a corpus file, a `plumb:` marker inside a
well-formed block, and a block written before the frontmatter. Expected findings (hand-written in
`crates/plumb/tests/cli_instruction_files.rs`):

| File | Line | Rule |
|------|------|------|
| `AGENTS.md` | 10 | `managed-block.damaged` (begin without end) |
| `GEMINI.md` | 12 | `managed-block.damaged` (two begins) |
| `before/AGENTS.md` | 1 | `frontmatter.missing` (fix: move plumb's block below the frontmatter) |
| `docs/end-before-begin.md` | 8 | `managed-block.damaged` (end before begin) |
| `docs/end-without-begin.md` | 10 | `managed-block.damaged` (end without begin) |
| `docs/marker-in-block.md` | 14 | `marker.in-managed-block` |

`plumb plugin` refuses with `managed-block` (exit 5) for `AGENTS.md` and `GEMINI.md`.
