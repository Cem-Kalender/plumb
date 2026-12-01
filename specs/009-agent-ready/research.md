# Research: agent-ready plumb

Each entry: decision, rationale, rejected alternatives. Spec references are to
[spec.md](spec.md).

## R1 Gitignore matching for `plumb init`

- **Decision**: `ignore::gitignore::GitignoreBuilder` (the `ignore` crate, matcher module only;
  the crate's parallel walker is not used). One matcher per `.gitignore` file found while walking
  (root first, nested files apply below their directory, later rules override earlier ones as in
  git). The corpus `WalkdirLister` follows links and does not report them, so `init` uses a new
  `Lister::list_tree` (no-follow, reports symlinks as skipped) in `crates/plumb/src/fs.rs`; it
  goes through `Env.lister`, so the determinism sweep can shuffle it.
- **Rationale**: gitignore semantics (negation, anchoring, directory-only rules, precedence of
  nested files) are subtle; a partial reimplementation on `globset` would misjudge real
  repositories. The matcher is deterministic and reads only the files given to it.
- **Dependency reason (Principle VIII)**: "`ignore`: git-compatible `.gitignore` matching for
  the `plumb init` draft (009 R1)". Its transitive crates (`globset`, `walkdir`, `memchr`,
  `regex-automata`, `same-file`, `log`, `crossbeam-deque`) are deterministic.
- **Rejected**: running `git check-ignore` (needs git at run time, Principle VIII); reading
  global git excludes (environment-dependent, Principle I).

## R2 Where the draft is built

- **Decision**: grouping, naming, field-kind inference and TOML rendering in a new IO-free module
  `plumb-core/src/draft.rs` that takes a sorted list of (path, frontmatter keys and value kinds,
  is-ignored decision; data-model.md `Input` holds them as `files` and `ignored`) and returns the TOML text and the `InitResult`. The CLI command
  (`crates/plumb/src/commands/init.rs`) walks, reads `.gitignore` files and frontmatter, and
  writes.
- **Rationale**: same split as every other command (core pure, CLI does IO); the determinism
  gate can feed the core in shuffled order.
- **Rejected**: building TOML through `toml::Value` serialization: key order and the placement
  of `description` before `draft` would follow the serializer; the draft is rendered as text with
  `toml` string escaping for values, then parsed back with `parse_schema` in a unit test of every
  fixture draft.

## R3 `draft` in the schema and the `schema.draft` finding

- **Decision**: `parse_schema` accepts `draft` in the four tables (spec FR-007) and stores
  `Vec<DraftEntry>` on `Schema` (table key, line, question). `parse_schema` parses into an untyped
  table without spans, so the line comes from a second, spanned parse
  (`toml::de::DeTable::parse`) that runs only when the text contains a `draft` key. `validate` emits one
  finding per entry with rule `schema.draft`, path `plumb.toml`; `RuleCode::SchemaDraft` is
  added at the end (codes are only added). The completion check (`completion.rs`) counts
  `plumb.toml` as always touched, so these findings block under the existing rules and can be
  escalated like any finding.
- **Rationale**: an explicit key the agent deletes is machine-checkable and does not abuse
  `description`; findings (exit 1) keep the rest of `validate` running, so the agent sees the
  whole work list at once. A schema error (exit 3) would hide every file finding.
- **Rejected**: a placeholder prefix in `description` (implicit, easy to leave half-edited);
  TOML comments (not part of the schema, cannot be checked).

## R4 Adopt writes frontmatter

- **Decision**: new `plumb-core/src/edit/adopt.rs` producing an `EditPlan` like `edit/new.rs`, so
  the CLI's existing all-or-nothing writer is reused. The JSON is its own `AdoptResult`
  (data-model.md): its refusals are per-file adoption conditions (`adopt.*` kinds), not schema
  findings, so they get no `RuleCode`; an unknown doc type gets `new`'s code, message and
  suggestion (`type.unknown`) in adopt's own `Refusal` shape. Insertion: after a
  byte-order mark if present; into an existing block directly after the opening `---` line;
  otherwise a new block followed by the original bytes. The line ending is the file's first line
  ending (LF when the file has none). Slugs use `hints::slugify`; ID validity uses the existing
  `id_problem` check, so an adopted ID never produces `id.format`.
- **Rationale**: one writer and one ID rule; adopt's output is valid by the same checks
  `validate` applies.
- **Rejected**: rewriting the whole frontmatter through a YAML serializer (loses comments and key
  order of other tools' frontmatter).

## R5 One embedded source for skills and the repository skill

- **Decision**: `plumb-core/src/skills/` holds one markdown file per shipped skill
  (`onboard.md`, `relate.md`, `edit.md`, `maintain.md`), included with `include_str!`. A file may
  contain fragment directives on their own line (`{{preamble}}`, `{{workflow}}`, `{{rules}}`,
  `{{mention-review}}`) that expand to the FR-021 preamble and to text `guide.rs` already has:
  `WORKFLOW`, `RULES`, and the mention-review steps of `guide::onboarding`, extracted into one
  function of `Access`; the shipped bodies use the `Access::Mcp` wording, which names both the
  CLI command and the MCP tool. `guide.rs` keeps using the same constants, so its output
  stays byte-identical except for the one pointer sentence of spec FR-026, and the repository
  skill and the shipped skills cannot diverge. `skills::body`,
  `skills::install_file` and `skills::list` are the only producers; `plumb skill`, `--install`,
  MCP `skill` and the `docs/onboarding.md` test all call them.
- **Rationale**: the passages already exist as constants; moving them behind one module avoids a
  second copy (spec FR-026).
- **Rejected**: generating the skills from `docs/` at build time (a `build.rs` reading outside the
  crate breaks `cargo package`); maintaining docs and skills separately (drift, the reason for
  this feature).

## R6 User skill folders from the host registry

- **Decision**: `Host` gains `user_skill_dir: Option<&'static str>` (`.claude/skills` for
  Claude Code, `.agents/skills` for Codex, Gemini, Copilot, Cursor, `None` for the test host).
  Project files planned by `files()` are unchanged (the Claude plugin layout writes its skill
  elsewhere). `skill --install` iterates `HOSTS`, deduplicates the `Some` values, sorts them, and
  writes below `--home`. The home default comes from `Env.home`, set in `main.rs` from `HOME`
  (Unix) or `USERPROFILE` (Windows), so tests pass `--home` or a fixed `Env`.
- **Rationale**: a new host adds its folder in one place (spec FR-024); the environment enters
  through one overridable input (Principle I).
- **Rejected**: a hard-coded list of two paths in the skill module (a second place to update).

## R7 Ownership and upgrade of installed skills

- **Decision**: a file is plumb's when its frontmatter has `metadata.generator: plumb`. Install
  plans every target first (write, unchanged, remove), refuses the whole run when any target is foreign, listing every foreign
  file (exit 5, `skill-foreign`), then writes atomically per file (temp file and rename, as
  `fs::write_lock_files`). Removal covers `<folder>/plumb-*/SKILL.md` owned by plumb whose name is
  not shipped, and then the folder if it is empty (other files stay).
- **Rationale**: never overwrite a user's own skill; upgrades remove renamed skills.

## R8 Extracting command mentions (FR-030)

- **Decision**: a test helper `crates/plumb/tests/common/shipped_text.rs` scans markdown text
  for inline code spans and fenced code block lines starting with `plumb ` (also after `$ `),
  joins `\`-continued lines, splits words shell-like, stops at a word starting with `#`, stops at `|`, `>`, `<`-placeholders count as positionals, and takes
  the subcommand path (`hook <host> <event>` included) and every `--flag` (before `=`). It
  checks them against `Cli::command()` (clap `CommandFactory`): subcommand found, every long flag
  defined on it or global, and, unless the mention is a bare `plumb <command>` reference, every required positional present
  as a value or a `<placeholder>`; root-flag-only mentions are checked against the root command.
  The same helper records the commands run by the end-to-end scenarios
  (they run through `plumb::run` with argument vectors), so FR-031 compares the two sets.
- **Texts scanned**: every shipped skill body, the repository skill for every fixture schema that parses
  under `tests/fixtures/**/plumb.toml` (both `Access` variants), `INSTRUCTIONS` and the no-corpus
  instructions, every MCP tool description, the no-corpus sentence, the `init` next steps, every
  `NextStep.command`, `docs/onboarding.md`, `README.md`, and from 009 on the texts each story
  adds (tasks.md lists them per story).
- **Rejected**: checking only `--help` output (does not see the texts agents read).

## R8a How `init` resolves its directory

- **Decision**: `commands/init.rs` does not call `load` or `resolve_root`. The directory is
  `--root` joined to the working directory (lexically), else the working directory; the parent
  check (spec FR-008) walks the working directory's ancestors only without `--root`/`--out`.
  Malformed frontmatter goes to `unparsed`; unreadable or non-UTF-8 inputs are `OutputError`s
  of kind `input` (exit 5), as in `fs.rs`.

## R9 Performance

- **Decision**: `plumb init` parses frontmatter only (the YAML block, not the markdown body),
  checks the whole file for valid UTF-8 (a byte scan, so a bad byte in the body is exit 5 as in
  `validate`), and
  never descends into ignored directories. `draft::build` gets a case in
  `crates/plumb-core/benches/wallclock.rs` (local, SC-005 on the generated 2,000-file corpus) and
  in `crates/plumb-core/benches/instructions.rs` (the gungraun merge gate); the whole command,
  walk and reads included, gets a local wall-clock case in `crates/plumb/benches/init.rs`.
- **Rationale**: SC-005 target; the gate covers regressions deterministically.
