# plumb

Deterministic consistency checks for markdown knowledge bases — rules, regulations, procedures
and definitions that reference each other — written by agents and reviewed by humans through
diffs.

Every knowledge file declares an ID and its typed references (frontmatter and invisible
`<!-- plumb:… -->` markers). plumb validates them against a schema (`plumb.toml`), tells you what
an edit affects, catches dependents that went stale since the last lock, records reviewed
"no change needed" decisions, and blocks an agent from finishing while dependents are
unresolved. When only the user can decide, the agent escalates the question instead and finishes
"waiting on the user". Every stale pair comes with the dependency's old and new text (from
`plumb.snapshot`) and what the changed item must stay consistent with. The same input always
gives byte-identical output.

## Install

From a release: download the archive for your platform (Linux musl, macOS, Windows; built by
`.github/workflows/release.yml`) and put `plumb` on your `PATH`.

From source (developed and tested with Rust 1.100):

```sh
cargo install --path crates/plumb --locked
```

## Quickstart

```sh
cd my-knowledge-base            # a directory with plumb.toml (see examples/schema/plumb.toml)
plumb validate                  # every finding, with a fix for each; exit 1 if any
plumb lock                      # record fingerprints in plumb.lock (commit it)
# … edit rules/payment-terms.md …
plumb impact --changed rules/payment-terms.md   # what the edit affects
plumb status                    # where things stand, and the next step
plumb stale                     # dependents whose hard dependency changed since the lock
plumb ack proc-invoice-approval#step-1 --on rule-payment-terms#grace-period --reason "checked"
plumb escalate rule-reminders#first-reminder --on rule-payment-terms#grace-period \
  --question "Should the first reminder move with the grace period?"   # only the user can decide
plumb check                     # the stop hook's rule by hand: 0 complete, 6 waiting on the user, 1 blocked
plumb lock                      # refused while anything is unresolved or escalated
```

For Claude Code, `plumb plugin` generates the hooks, the guide and the MCP server in one
committed step ([docs/claude-code.md](docs/claude-code.md)).

Every command accepts `--format json` (a stable, versioned envelope; schemas in `schemas/`) and
`--root <dir>`. Full end-to-end walkthroughs:
[001 quickstart](specs/001-plumb-consistency-cli/quickstart.md) and
[002 quickstart](specs/002-agent-context/quickstart.md) (escalation, old → new text, the plugin).

## Commands

| Command | Purpose |
|---------|---------|
| `validate` | Report every finding (schema, references, markers, anchors, constraints, cycles, terms, acks). |
| `impact <target> [--soft] [--changed] [--baseline <lock>]` | Dependents of a file, ID or section, direct and transitive. |
| `requirements <target> [--soft]` | What a file, ID or section must stay consistent with (its hard dependencies), with their current text. |
| `stale [--baseline <lock>] [--baseline-snapshot <file>]` | Dependents whose direct hard dependency changed since the lock, with the old and new text, the dependency's requirements, and the pairs passed on by acknowledgements. Exit 6 when the only open pairs are escalated. |
| `status` | Plain-language overview: what changed since the last lock, what needs review, what waits on the user (with the questions), caveats, findings in changed files, and the one next step. Exit 0 whatever the state; JSON carries the old and new texts. |
| `check` | The stop hook's completion check by hand, without hook input; writes nothing. Exit 0 complete, 6 waiting on the user, 1 blocked. |
| `lock [--check]` | Write `plumb.lock` and `plumb.snapshot`, refusing while dependents are unresolved or escalated or touched files have findings. |
| `ack <dependent> --on <dependency> --reason <text> [--origin <origin>] [--caveat <text>]`, `ack --prune`, `ack --normalize` | Record that a stale dependent was reviewed (`--origin` for a passed-on pair); a caveat is shown to the user until the acknowledgement is pruned. |
| `escalate <dependent> --on <dependency> --question <text> [--origin <origin>]`, `escalate --finding <path> --rule <rule> --value <value> --question <text>`, `escalate --prune`, `escalate --normalize` | Hand a decision to the user (`plumb.escalations`): the agent may finish, lock and CI wait for the user. |
| `new`, `link`, `rename-id` | Create files, insert references and rename IDs without breaking anything. |
| `guide [--check]` | Generate agent guidance (a Claude Code skill) from the schema: the corpus root, the review workflow, decision rules (when to acknowledge, when to escalate to the user, hard or soft references) and the schema's types. |
| `graph` | Export the full graph as JSON. |
| `hook claude post-edit`, `hook claude stop` | Claude Code hook adapters (the stop hook has three outcomes: complete, blocked, waiting on the user). |
| `mcp` | MCP server (stdio) with one tool per command, for agents. |
| `plugin [--layout plugin\|project] [--project] [--out <dir>] [--check]` | Generate the Claude Code integration (hooks, guide, MCP server) from the schema, or check it. |

Global options: `--format text|json`, `--root <dir>`, `--cwd <dir>` (the working directory paths
are resolved against), `--project-dir <dir>` (hooks and MCP; overrides `CLAUDE_PROJECT_DIR`) and
`--expect-version <v>` (generated hook and MCP commands report a different installed plumb
version).

`plumb status` picks its next step by a fixed rule, the first that applies: fix the input errors;
fix the validation findings in files changed since the last lock; review the unresolved
dependents; wait on the user's decision on the escalated items (the questions are repeated); run
`plumb lock` (nothing is open but the lock is missing or out of date); nothing to do. The caveat
of an acknowledgement stays listed until `plumb ack --prune` removes the acknowledgement;
escalations that no longer apply are listed with `plumb escalate --prune` as their cleanup.

## Documentation

- [Exit codes](docs/exit-codes.md)
- [What counts as a change: canonicalization](docs/canonicalization.md)
- [Corpus files: `plumb.lock`, `plumb.snapshot`, `plumb.acks`, `plumb.escalations`](docs/lock-format.md)
- [Claude Code: plugin, MCP tools and guide](docs/claude-code.md),
  [hooks](docs/hooks.md) and [example settings](examples/claude-code/settings.json)
- [CI](docs/ci.md) and [example workflow](examples/github-actions/plumb.yml)
- [Benchmarks and the performance gate](docs/benchmarks.md)
- Contracts (authoritative): [CLI](specs/001-plumb-consistency-cli/contracts/cli.md),
  [JSON output](specs/001-plumb-consistency-cli/contracts/output-json.md),
  [findings](specs/001-plumb-consistency-cli/contracts/findings.md),
  [knowledge file syntax](specs/001-plumb-consistency-cli/contracts/markers.md),
  [`plumb.toml`](specs/001-plumb-consistency-cli/contracts/schema-toml.md),
  [lock and acks](specs/001-plumb-consistency-cli/contracts/lock-format.md); 002 amendments:
  [CLI](specs/002-agent-context/contracts/cli.md),
  [JSON output](specs/002-agent-context/contracts/output-json.md),
  [files](specs/002-agent-context/contracts/files.md),
  [MCP](specs/002-agent-context/contracts/mcp.md),
  [plugin](specs/002-agent-context/contracts/plugin.md)
- Specifications: [001](specs/001-plumb-consistency-cli/spec.md),
  [002 agent context](specs/002-agent-context/spec.md); [changelog](CHANGELOG.md)

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p plumb-core --features json-schema   # JSON Schema drift check
cargo bench --workspace --no-run                  # instruction-count benches need Linux + Valgrind
```

Crates: `plumb-core` (IO-free core), `plumb` (CLI), `plumb-fixtures` (seeded corpus generator
and mutation catalog for tests and benchmarks).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), or
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option (`MIT OR Apache-2.0`, as declared in `Cargo.toml`).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.
