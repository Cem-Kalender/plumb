# notlinks-malformed (006 US3)

The `notlinks-basic` documents with a `plumb.notlinks` whose line 3 is malformed (empty
`reason`). Line 2 still dismisses `Glossary` in `policies-retention#scope`. Expected (spec FR-025,
contracts/files.md), hand-written in `crates/plumb/tests/cli_notlink.rs`:

- `mentions` (every mode), `status`, `notlink` and their MCP tools: input error `notlinks`
  (exit 5), `complete: false`, the result still printed; `notlink` writes nothing.
- `impact` and `requirements` (CLI and MCP): `complete: false` and the line in
  `notlinks_problems`, exit code unchanged (0).
- post-edit hook: one notice line in the mention block, exit 0.
- `validate`, `lock`, `stale`, `check` and the stop hook: identical to the same corpus without the
  file.
- `rename-id`: the malformed line is kept byte for byte and listed in `notlinks_problems`.
