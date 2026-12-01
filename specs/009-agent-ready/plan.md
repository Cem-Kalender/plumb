# Implementation Plan: agent-ready plumb (self-setup and shipped skills)

**Branch**: `009-agent-ready` | **Date**: 2026-12-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/009-agent-ready/spec.md`

## Summary

Three commands and one schema key. Decisions are in [research.md](research.md), types in
[data-model.md](data-model.md), interfaces in [contracts/](contracts/).

- **`plumb init`**: the CLI walks the root (sorted, no symlinks, gitignore matcher R1), reads
  frontmatter only, and hands file facts to the IO-free `plumb_core::draft::build`. That
  function groups the files, names the types, infers kinds and renders the TOML text
  (contracts/draft-toml.md, R2).
- **`draft` key**: `parse_schema` accepts the key, `validate` reports `schema.draft`, and the
  completion check treats it as blocking (R3). `status` gains `decide-schema` and `adopt`.
- **`plumb adopt`**: `plumb_core::edit::adopt` builds an `EditPlan` that the existing
  all-or-nothing writer applies (R4).
- **`plumb skill`**: embedded skill sources with fragment directives, shared with `guide.rs`
  (R5). Install targets come from the host registry's new `user_skill_dir` (R6), and installed files
  carry an ownership marker (R7).
- **MCP**: a `skill` tool, plus instructions that depend on whether a corpus exists
  (contracts/mcp.md). **No-corpus**: one appended sentence in `InvocationContext::no_corpus`.
- **Tests**: a shipped-text command check and end-to-end skill scenarios on a new synthetic
  fixture `tests/fixtures/agent-ready/` (R8).

## Technical Context

**Language/Version**: Rust stable (toolchain 1.100), edition 2024; same workspace.

**Primary Dependencies**: existing (clap, walkdir, globset, toml, serde_json); new: `ignore`
(gitignore matcher only, R1).

**Storage**: no new plumb file. New outputs: the draft `plumb.toml`, frontmatter in adopted
files, and `SKILL.md` files below the home directory.

**Testing**: `cargo test`, insta goldens, `crates/plumb/tests/determinism.rs` (`sweep_009`:
`init` and `adopt` with shuffled listing). New test files:

- `cli_init.rs`, `cli_adopt.rs`, `cli_skill.rs`: one per command;
- `skills_docs.rs`: `docs/onboarding.md` and fragment identity;
- `shipped_text_commands.rs`: FR-030;
- `agent_ready_e2e.rs`: FR-031;
- `mcp_skill.rs`: US1 (`skill` tool) and US4 (instructions);
- `us1_path.rs`: SC-001.

**Target Platform**: as before (five release targets; `USERPROFILE` on Windows).

**Project Type**: CLI tool plus library (Cargo workspace), unchanged.

**Performance Goals**: `init` on the generated 2,000-file corpus under 2 s (SC-005, R9). The
budgets of existing commands are unchanged; `validate` only gains a scan of the `draft` list.

**Constraints**: existing JSON is unchanged except additive enum values (`schema.draft`,
`decide-schema`, `adopt`). The no-corpus message changes (text only; `kind` unchanged).

**Scale/Scope**:

- new: 3 commands, 1 schema key, 1 rule code, 2 next-step kinds, 1 MCP tool, 4 skills;
- changed: the host registry field, `docs/onboarding.md` (generated), README
  install step 7.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Pre-design check (2026-12-01):

- [x] **I. Determinism**:
  - every list is sorted (paths and names in byte order), with two exceptions: `init` lists
    `instructions` first (FR-009), and the skills come in registry order (onboard, relate,
    edit, maintain; contracts/skills.md);
  - the draft and adopt output are byte-identical under shuffled listing (`sweep_009`);
  - the home directory enters only as `--home` or `Env.home`.
- [x] **II. Schema single source**:
  - the draft is a schema like any other;
  - shipped skills are schema-independent workflow text that defers to the repository skill
    generated from the schema (FR-021);
  - workflow passages have one source (R5).
- [x] **III. Fail loudly**:
  - draft entries are findings until removed;
  - adopt and install are all or nothing, with named refusals;
  - an unreadable file makes `init` exit 5 with `complete: false`;
  - a file with malformed frontmatter makes `init` exit 1 with `complete: false`. The draft
    is still written, and the file is listed under `unparsed`.
- [x] **IV. Machine-first**: three new result schemas; additive enum values; documented exit
  codes.
- [x] **V. Explicit over inferred**:
  - the draft declares no references, constraints, terms or numberings;
  - types come from folders as a draft that the agent must confirm (`draft` entries); nothing
    in the corpus graph is inferred;
  - status suggests no type for adopt (spec clarification).
- [x] **VI. Performance**: R9 bench cases; existing gates unchanged.
- [x] **VII. Realistic corpora**: the synthetic fixture has the messy cases:
  - frontmatter from another tool, mixed kinds, a `type` conflict;
  - instruction files at two levels, dot and git-ignored folders;
  - colliding stems, a symlink, malformed frontmatter.
- [x] **VIII. Minimal footprint**: one dependency (`ignore`) with its one-line reason; no
  network; single binary (skills embedded).

**Under strain (no violation)**:

- The shipped skills are hand-written workflow text, not generated from a schema. They name no
  type, field or reference type, they defer to the repository skill (Principle II), and they
  share their workflow passages with `guide.rs`, which already holds fixed workflow text.
- `adopt` selects an instruction file (006's fixed names `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`,
  which plumb already treats specially for its managed block) only through a pattern naming it
  (FR-011). This guards how CLI patterns expand and affects no validation, graph or impact
  result. The rejected alternative, no guard, lets `'*.md'` give instruction files a folder type
  silently.
- `init` writes fixed names (`title`, `requires`, `see-also`, `instructions`, `doc`) into a
  draft. They are output for the agent to confirm, not rules plumb enforces, and every one of
  them is in a table with a `draft` entry, apart from `title`.
- `init` reads a directory tree that is not yet a corpus. It is
a new input class, but it is still files on disk plus arguments (Principle I's definition of
input).

Post-design re-check (after Phase 1): all items pass; Complexity Tracking empty.

## Project Structure

### Documentation (this feature)

```text
specs/009-agent-ready/
├── plan.md, research.md, data-model.md, quickstart.md
├── contracts/ (cli.md, mcp.md, skills.md, draft-toml.md, schema-toml.md)
└── tasks.md
```

### Source Code (repository root)

```text
crates/plumb-core/src/
├── draft.rs                 # init: grouping, naming, kinds, TOML text (new)
├── edit/adopt.rs            # adopt edit (new)
├── skills/mod.rs            # skill registry, fragment expansion, install file text (new)
├── skills/{onboard,relate,edit,maintain}.md   # sources (new)
├── schema/{mod,parse}.rs    # `draft` key, DraftEntry
├── validate/{mod,finding}.rs  # schema.draft
├── completion.rs            # unchanged: already counts plumb.toml as touched (T007 asserts)
├── status.rs                # decide-schema, adopt
├── guide.rs                 # WORKFLOW, RULES, onboarding shared with skills
└── mcp_tools.rs             # `skill` tool
crates/plumb/src/
├── cli.rs                   # Init, Adopt, Skill; after_help
├── commands/{init,adopt,skill}.rs   # new
├── context.rs               # no-corpus sentence
├── fs.rs                    # Lister::list_tree: no-follow walk reporting symlinks
├── lib.rs, main.rs          # Env.home
├── hook/hosts/{mod,claude,codex,gemini,copilot,cursor,test_host}.rs  # user_skill_dir
└── mcp/{server,tools}.rs    # instructions, skill tool
crates/plumb/tests/          # test files listed under Testing, us1_path.rs (SC-001);
                             # common/shipped_text.rs; common/mod.rs (ShuffledLister::list_tree)
crates/plumb-core/benches/{wallclock,instructions}.rs   # draft::build cases
crates/plumb/benches/init.rs # wall-clock `plumb init` on 2,000 files (SC-005, local)
tests/fixtures/agent-ready/  # synthetic un-onboarded repository + judgments/ + expected/
schemas/{init,adopt,skill}.schema.json; every schema embedding the rule-code or next-step enum regenerated
docs/onboarding.md (generated), docs/exit-codes.md, docs/benchmarks.md, docs/hosts.md, docs/claude-code.md,
README.md, CHANGELOG.md
```

**Structure Decision**: the existing workspace layout. The core stays IO-free, and the CLI
does the IO.

## Fixture `tests/fixtures/agent-ready/`

Synthetic only.

- `repo/` is the un-onboarded repository:
  - `README.md`, `CLAUDE.md`, `AGENTS.md`;
  - `docs/decisions/` with 4 files that have `status`/`date` frontmatter, one with `type: adr`
    for the conflict;
  - `docs/guides/` with two files of the same stem in different folders below `guides`;
  - `docs/overview.md`;
  - `services/billing/AGENTS.md` and `services/billing/docs/` (cut by depth);
  - `.github/notes.md`, a git-ignored dot folder `.venv/` (created at run time), a git-ignored `build/out.md`, a git-ignored single file
    `docs/scratch.md`, a root `.gitignore`, and a nested `docs/guides/.gitignore` with a `!`
    negation;
  - a symlink to a file and a symlink to a directory, both created by the test;
  - backticked paths and IDs between documents, so `plumb mentions --review` has suggestions,
    and `review.jsonl` accepts a two-hop chain of hard references, so the edit scenario has a
    passed-on pair (`ack --origin`). The scenarios also create a finding in a touched file (for
    `escalate --finding`) and an unused not-a-link record (for `notlink --prune`).
- `variants/` holds one small repository per `init` edge case in the spec's Edge Cases list:
  - no markdown; markdown only in ignored or dot folders; only `CLAUDE.md`;
  - `CLAUDE.md` as a symlink to `AGENTS.md`;
  - malformed frontmatter; mixed kinds and nulls; a date field with a `TBD` value; a `refs` key
    and an `id` key from another tool;
  - reserved names (`doc/`, `instructions/`); two groups with the same type name;
  - folder names with `:`, `\`, glob metacharacters (`[a]`, `{b}`) and `'`;
  - a frontmatter key that is not a bare TOML key (`Last Updated`);
  - an unreadable file, non-UTF-8 content and a non-UTF-8 path, all created by the test (the
    path case on Linux only);
  - a git-ignored folder with glob metacharacters.
- Git cannot hold some of these files as they are: ignored files (`build/out.md`,
  `docs/scratch.md`, the ignored variants) and CRLF files (`.gitattributes` forces LF). The tests
  create them at run time in a temporary copy, as they do for symlinks, and assert that they
  exist.
- `judgments/` holds the scripted judgment (SC-002):
  - `plumb.toml.patch`: draft entries decided;
  - `frontmatter.patch`: the foreign `type: adr` key renamed;
  - `review.jsonl`: the review decisions.
- `expected/` holds goldens per step. The expected draft is `expected/draft.toml`, not
  `plumb.toml`, so the tests that scan `tests/fixtures/**/plumb.toml` do not take it for a
  corpus.

`tests/fixtures/draft-schema/` holds a decided schema and a variant with draft entries, for the
`schema.draft` tests.

## Complexity Tracking

None.
