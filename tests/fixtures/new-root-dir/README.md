# `plumb new` with `dir = "."` (006 T022, research R16)

The example schema's `instructions` type has `dir = "."`, the corpus root. Before 006,
`plumb new instructions --title Claude` panicked building the path `./claude.md`; it now writes
`claude.md` at the corpus root (`expected/new-claude.md.expected`).
