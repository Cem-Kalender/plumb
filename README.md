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

**Start here** (agent or person): in a repository without `plumb.toml`, run `plumb skill onboard`
for the setup steps and `plumb init` for a draft `plumb.toml`, then follow the skill
([Set up](#set-up)). Over MCP, the `skill` tool returns the same steps.

## Install

### From a release

Each release on the [GitHub release page](https://github.com/Cem-Kalender/plumb/releases) has one
archive per platform, named `plumb-<version>-<target>`, and a `SHA256SUMS` file:

| Platform | Archive |
|----------|---------|
| Linux x86_64 (static, musl) | `plumb-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Linux aarch64 (static, musl) | `plumb-<version>-aarch64-unknown-linux-musl.tar.gz` |
| macOS Intel | `plumb-<version>-x86_64-apple-darwin.tar.gz` |
| macOS Apple silicon | `plumb-<version>-aarch64-apple-darwin.tar.gz` |
| Windows x86_64 | `plumb-<version>-x86_64-pc-windows-msvc.zip` |

1. Download your platform's archive and `SHA256SUMS` from the release page into one directory.
2. Verify the archive (only the line for the file you downloaded is checked):

   ```sh
   sha256sum -c --ignore-missing SHA256SUMS          # Linux
   shasum -a 256 -c --ignore-missing SHA256SUMS      # macOS
   ```

   ```powershell
   # Windows: compare with the archive's line in SHA256SUMS
   (Get-FileHash .\plumb-<version>-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash.ToLower()
   ```

3. Unpack it; the binary is in the directory of the same name:

   ```sh
   tar xzf plumb-<version>-<target>.tar.gz           # Linux, macOS
   ```

   ```powershell
   Expand-Archive .\plumb-<version>-x86_64-pc-windows-msvc.zip -DestinationPath .   # Windows
   ```

4. Put `plumb` (`plumb.exe` on Windows) in a directory on your `PATH`, for example
   `mkdir -p ~/.local/bin && install -m 755 plumb-<version>-<target>/plumb ~/.local/bin/` on
   Linux or macOS.
5. macOS only: the binary is not signed, so Gatekeeper blocks the first start. Remove the
   quarantine flag with `xattr -d com.apple.quarantine ~/.local/bin/plumb 2>/dev/null || true`
   (the path you installed it to; harmless when the flag is not set), or start it once and allow
   it under System Settings → Privacy & Security → Open Anyway.
6. Check: `plumb --version`.
7. Install plumb's workflow skills for your agents: `plumb skill --install`. It writes
   `plumb-onboard`, `plumb-relate`, `plumb-discover`, `plumb-edit` and `plumb-maintain` into
   `~/.claude/skills` and `~/.agents/skills` (only plumb's own `plumb-*` folders; a `SKILL.md`
   plumb did not write is never overwritten). Run it again after every upgrade;
   `plumb skill --install --check` exits 1 while the installed skills differ from the binary.

### From source

Developed and tested with Rust 1.100:

```sh
cargo install --path crates/plumb --locked
plumb skill --install
```

## Set up

plumb sets itself up; an agent needs only the binary. In a repository with markdown files and no
`plumb.toml`, any plumb command names the starting point:

1. `plumb skill onboard` prints the onboarding steps ([docs/onboarding.md](docs/onboarding.md) is
   the same text; with the installed skills it is `plumb-onboard`).
2. `plumb init` drafts `plumb.toml` from the repository layout: a document type per folder that
   holds markdown, fields from the frontmatter keys in use, exclusions for dot folders and
   git-ignored paths, and a `draft` entry at every spot that needs a decision. `plumb validate`
   lists the open ones (`schema.draft`) until they are decided.
3. `plumb adopt <type> <pattern>` gives the existing files of each document type their
   frontmatter (`id`, `type`, `title`), with the commands `plumb init` lists. Agent instruction
   files (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`) are documents like any other: `plumb init`
   gives them the type `instructions`. `plumb plugin` writes its block into `AGENTS.md` and
   `GEMINI.md`; the block is plumb's own and never read as content, so it never makes a file
   touched or stale. Coming from 0.1.1, whose example excluded them: a schema that still
   excludes them behaves as before; to include them, follow [docs/hosts.md](docs/hosts.md)
   ("Upgrading from 0.1.1").
4. Link the documents with `plumb mentions --review` and `plumb mentions --apply <file>`, then
   `plumb lock` (commit `plumb.lock` and `plumb.snapshot`).
5. Connect your agent: `plumb plugin --project` for Claude Code
   ([docs/claude-code.md](docs/claude-code.md)), or `plumb plugin --host codex`, `--host gemini`,
   `--host copilot`, `--host cursor` or `--host all` for other hosts. Commit the generated files.
   Not every host can deliver every plumb feature; [docs/hosts.md](docs/hosts.md) lists the gaps
   and what stands in for them.
6. Add the CI checks ([docs/ci.md](docs/ci.md)).
7. For people: `plumb view` writes one HTML file that shows the corpus as a knowledge graph
   ([docs/view.md](docs/view.md)).

`plumb status` names the next step at any point. To write `plumb.toml` by hand instead, start
from [examples/schema/plumb.toml](examples/schema/plumb.toml) (every entry needs a description;
agents read them).

## Quickstart

```sh
cd my-knowledge-base            # a directory with plumb.toml (none yet: plumb skill onboard, plumb init)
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
| `init [--out <path>\|-] [--depth <n>]` | Draft `plumb.toml` for a repository without one: a document type per folder that holds markdown, fields from the frontmatter keys in use, exclusions for dot folders, git-ignored paths and symbolic links, and a `draft` entry at every spot that needs a decision (reported by `validate` as `schema.draft` until removed). Needs no `plumb.toml`; refuses when one exists. |
| `adopt <doc-type> <pattern>…` | Give existing files of one document type their frontmatter (`id` from the type's prefix and the file name, `type`, `title` from the first heading), as the commands `plumb init` lists. Skips files that already have an `id`; an instruction file is adopted only by a pattern naming it; all or nothing. |
| `skill [<name>]`, `skill --install [--home <dir>] [--check]` | plumb's workflow skills, embedded in the binary (`onboard`, `relate`, `discover`, `edit`, `maintain`; `discover` finds the references the text does not state): list them, print one (`plumb skill onboard` sets plumb up in a repository), or install them as `plumb-<name>` into every user-level skill folder (`~/.claude/skills`, `~/.agents/skills`); `--check` compares instead (exit 1 when out of date). Never overwrites a `SKILL.md` plumb did not write. Needs no `plumb.toml`. |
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
| `mentions [<target>…] [--touched] [--all]`, `mentions --review`, `mentions --apply <file\|->` | Text that names an item, a corpus path or a numbered key without a declared reference (advisory; numberings may declare the `forms` and `sections` that define their keys and the regions they `binds`, `[mentions] path_roots` the sub-project directories paths are written relative to, `names` entry `{ headings = true }` section titles, `code_spans` mentions in code spans), and paths that name the file itself first and another file further out (ambiguous) or no file (unresolved, with a hint: the one corpus file that ends with the written path, or up to three `matches`; `unresolved_paths = "finding"` makes both errors); defined terms with open mentions in more than √N of the N documents are reported as common, and `[mentions] quiet_terms` stops reporting a term's mentions; likewise common names and `quiet_names`; a section title several headings share names nothing, a document's own key labels are no citations (`local_keys`), and a path mention lists the files its other readings name (`other_candidates`; a mention marker chooses); `--review` writes one line per suggestion to decide, `--apply` links every accept and records every reject in one all-or-nothing write ([docs/mentions.md](docs/mentions.md)). |
| `notlink <from> <to> --text <text> --reason <why>`, `notlink <a> <b> --related --reason <why>`, `notlink --prune`, `notlink --normalize` | Record that a mention is not a link (`plumb.notlinks`), or with `to` `path:` that an unresolved path is meant as written, without editing the text; with `--related`, that two items are not related, so `plumb related` never lists the pair (both addresses must resolve); prune records that no longer apply, repair a union merge. |
| `anchor <scope> <heading> [--line <n>] [--anchor <name>] [--dry-run]` | Give a section an address: writes one anchor marker under the heading with that text in a file, document or section, its name derived from the heading (or `--anchor`). An existing anchor is reported, never changed; several headings with the text are refused with one command per heading (`--line`). Reports every mention the anchor adds, removes or changes (not-a-link decisions are kept); `--dry-run` reports without writing. |
| `related <subject> [--limit <n>]`, `related --all [--limit <n>]` | A reading list, never a link: the sections of other documents most related to a document, section or file (shared rare words, keys and terms, shared references, schema constraints), each with its score and reasons, excluding pairs already linked, recorded as not related or joined by an open or marked mention (those are `plumb mentions`'); an unanchored section comes with the `plumb anchor` command that gives it an address. `--all` ranks the strongest unlinked document pairs of the corpus ([docs/semantic-linking.md](docs/semantic-linking.md)). |
| `sections [<file\|id>…]` | Export every section of the named documents (default: all) with its address or anchor command, heading path, lines, prose and signals, for an external retriever (embeddings, semantic search). Writes nothing. |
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
decide the open `draft` entries of a drafted `plumb.toml` (`schema.draft` findings); give the
files without an ID their frontmatter with `plumb adopt`, one command per document type
(the folders are listed with counts); fix the validation findings in files changed since the last lock; review the unresolved
dependents; wait on the user's decision on the escalated items (the questions are repeated); run
`plumb lock` (nothing is open but the lock is missing or out of date); nothing to do. The caveat
of an acknowledgement stays listed until `plumb ack --prune` removes the acknowledgement;
escalations that no longer apply are listed with `plumb escalate --prune` as their cleanup.

## Documentation

- [Exit codes](docs/exit-codes.md)
- [Reference types and superseded items (`replaces = true`)](docs/reference-types.md)
- [What counts as a change: canonicalization](docs/canonicalization.md)
- [Corpus files: `plumb.lock`, `plumb.snapshot`, `plumb.acks`, `plumb.escalations`](docs/lock-format.md)
- [Claude Code: plugin, MCP tools and guide](docs/claude-code.md),
  [hooks](docs/hooks.md) and [example settings](examples/claude-code/settings.json)
- [Other agent hosts: Codex CLI, Gemini CLI, GitHub Copilot, Cursor](docs/hosts.md)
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
  [plugin](specs/002-agent-context/contracts/plugin.md); 009 amendments:
  [CLI](specs/009-agent-ready/contracts/cli.md),
  [the draft `plumb.toml`](specs/009-agent-ready/contracts/draft-toml.md),
  [`plumb.toml`: the `draft` key and `schema.draft`](specs/009-agent-ready/contracts/schema-toml.md),
  [MCP](specs/009-agent-ready/contracts/mcp.md),
  [skills](specs/009-agent-ready/contracts/skills.md)
- Specifications: [001](specs/001-plumb-consistency-cli/spec.md),
  [002 agent context](specs/002-agent-context/spec.md); [changelog](CHANGELOG.md)

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features             # includes the JSON Schema drift check
cargo bench -p plumb-core -p plumb-related --bench instructions  # the merge gate; Linux + Valgrind (docs/benchmarks.md)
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
