# `AGENTS.md` cases for `plumb plugin` (006 T014, T016)

Not a corpus: each file is copied as `AGENTS.md` into a corpus by
`crates/plumb/tests/cli_instruction_files.rs`.

- `fence-and-block.md`: marker lines in a fenced block plus a real block. The corpus reads one
  block; plumb plugin's line-based reading sees two begins: refused with `managed-block`.
- `fence-only.md`: a complete pair of marker lines in a fenced block only. The corpus reads no
  block; the line-based reading would rewrite the fenced lines: refused with `managed-block`.
- `unclosed-fence.md`, `open-comment.md`: the file ends inside an unclosed fence or an open HTML
  comment, so an appended block would not be read as a block: refused with `managed-block`.
