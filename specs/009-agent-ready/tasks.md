---

description: "Task list for 009: agent-ready plumb"
---

# Tasks: agent-ready plumb (self-setup and shipped skills)

**Input**: `/specs/009-agent-ready/` (plan.md, spec.md, research.md, data-model.md, contracts/,
quickstart.md). The conventions of 001–007 apply unchanged.

**Tests**: MANDATORY (Principle VII), test-first. In each story the test tasks come first and
must fail before implementation. Expected outputs are written by hand from spec and contracts;
they are never generated from the implementation and then accepted.

**Phase exit gate** (every phase):

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo test -p plumb-core --features json-schema` (committed `schemas/` match)
- `cargo bench --workspace --no-run`

Fixtures are synthetic. Before every commit, run the lead's confidentiality grep.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: user story from spec.md (US1–US4)

---

## Phase 1: Setup

- [X] T001 Add the `ignore` dependency (gitignore matcher, research R1) in `Cargo.toml`
  `[workspace.dependencies]` and `crates/plumb/Cargo.toml`. Give R1's one-line reason as a
  comment and in the commit message; the PR description repeats it (Dependency gate).
- [X] T002 [P] Create the synthetic fixture `tests/fixtures/agent-ready/` as plan.md "Fixture"
  lists it: `repo/` (no `plumb.toml`), `variants/` and `README.md`. The README says the fixture
  is synthetic and what each file exercises. It also lists the files the tests create at run
  time: symlinks, ignored files (including `.venv/`) and CRLF files.

---

## Phase 2: Foundational (blocks all stories)

- [X] T003 Write the command-mention extractor and clap checker (research R8) in
  `crates/plumb/tests/common/shipped_text.rs`. It provides `mentions(text) -> Vec<Mention>`,
  `check(mention) -> Result`, and a recorder for the argument vectors of commands that ran.
- [X] T004 Write `crates/plumb/tests/shipped_text_commands.rs` (spec FR-030) over the texts that
  exist today (research R8 "Texts scanned"). Fix every wrong mention it finds in the text's own
  source file, and update the goldens those fixes change. Each story's test block adds that
  story's new texts.
- [X] T005 Write the skill registry, tests first, in `crates/plumb-core/src/skills/mod.rs`
  (contracts/skills.md), and register it in `crates/plumb-core/src/lib.rs`.
  - Unit tests for the fragment expansion come first and must fail.
  - The registry has data-model.md `Skill.name`, `Skill.description` and `Skill.source`,
    `SKILLS`, `body(name)` with the four directives, and `list()`. The MCP enum is built from
    `list()`.
  - `SKILLS` starts with `onboard` only (source `crates/plumb-core/src/skills/onboard.md`, a
    title plus `{{preamble}}`). US3 adds `relate`, `edit` and `maintain`.
  - The preamble holds FR-021's first rule. US3 adds the install-check rule.
  - In `crates/plumb-core/src/guide.rs`, move the mention-review steps into a shared function
    of `Access`. Guide output stays byte-identical (`cli_guide.rs` goldens unchanged).

**Checkpoint**: the foundation is ready. Goldens change only where T004 fixed a wrong mention.

---

## Phase 3: User Story 1 - From nothing to a valid draft (P1) 🎯 MVP

**Goal**: An agent with no `plumb.toml` gets the pointer, the onboarding text (CLI and MCP),
a draft that parses, the draft findings and the next step.

**Independent Test**: spec US1, run on `tests/fixtures/agent-ready/repo/`.

### Tests (first, failing)

- [X] T006 [P] [US1] Write `crates/plumb/tests/cli_init.rs`. It covers:
  - text and JSON goldens of `plumb init` on `repo/`, with the draft compared to
    `tests/fixtures/agent-ready/expected/draft.toml` (contracts/draft-toml.md);
  - `plumb validate` on `repo/` after `init`, compared to `expected/validate-after-init.txt`;
  - every case in the spec's Edge Cases list that concerns `init`, using `variants/`;
  - gitignore handling (FR-002, FR-006):
    - an ignored single `.md` file;
    - a nested `.gitignore` with a `!` negation;
    - a `.gitignore` in a parent of the root, which must have no effect (FR-051);
  - `init-exists`:
    - the target file exists: exit 1;
    - a parent has `plumb.toml` and neither `--root` nor `--out` is given: exit 1;
    - `--root <parent>`: exit 1, because the target exists;
    - `--root .` or `--out <new file>` under a parent corpus: exit 0;
  - `--out -` in text and JSON;
  - `--depth 0` exits 2, and a `--root` that does not exist exits 5;
  - a non-UTF-8 byte in a markdown body: exit 5;
  - `tests/fixtures/agent-ready/` is skipped like `schema-errors` by
    `fixture_schemas_extend_the_example_schema` in `crates/plumb-core/tests/schema.rs` (the
    draft does not extend the example schema);
  - malformed frontmatter: draft written, `unparsed` listed, `complete: false`, exit 1; with
    `--out -` in text mode the `unparsed` line goes to stderr;
  - `CLAUDE.md` symlinked to `AGENTS.md`: the instructions adopt command names only
    `'**/AGENTS.md'`;
  - an ignored dot folder is not listed in `exclude` again;
  - folder names with `:`, `\`, glob metacharacters and `'` (FR-003, FR-009), and a frontmatter
    key that is not a bare TOML key, all from `variants/`;
  - an `init-exists` refusal in `result.refused` (JSON);
  - skipped symlinks appear in `exclude` (a file link as its path, a directory link as
    `<path>/**`), and `validate` after `init` reports nothing below them;
  - the non-UTF-8 path case runs on Linux only (`#[cfg(target_os = "linux")]`).
- [X] T007 [P] [US1] Write the draft-entry tests:
  - `tests/fixtures/draft-schema/`: a decided schema, plus a variant with draft entries (both
    extend `examples/schema/plumb.toml`, or are listed in `DELIBERATE_DEVIATIONS` in
    `crates/plumb-core/tests/schema.rs`);
  - `crates/plumb/tests/cli_validate.rs`:
    - `schema.draft` findings with line and value, in text and JSON;
    - removing one `draft` line removes exactly that finding and shifts only the lines of the
      draft keys below it (US1-5);
    - an empty or whitespace-only `draft` string is a schema error (exit 3);
  - `crates/plumb/tests/cli_check.rs` and `cli_status.rs`:
    - drafts block `check` and `lock` after a lock with no file touched;
    - an escalated draft entry gives `wait-on-user`;
    - `decide-schema` comes after `fix-error`, and its count drops by one per removed entry;
    - text and JSON goldens for `status` and `check`.
- [X] T008 [P] [US1] Make the no-corpus expectations end with the FR-001 sentence:
  - `crates/plumb/tests/cli_paths.rs`, `cli_basics.rs`, `hooks_cwd.rs`, `host_copilot.rs`;
  - the snapshots `crates/plumb/tests/snapshots/claude_guard__*no_toml*.snap` and
    `claude_guard__cwd_post_without_project_dir.snap`;
  - the MCP session `tests/fixtures/mcp/session-errors.jsonl`;
  - the quoted example in `docs/hooks.md`.
- [X] T009 [US1] (after T006, which writes `expected/draft.toml`) Write the list and print part of `crates/plumb/tests/cli_skill.rs`:
  - `plumb skill` lists the registered skills with their descriptions (`onboard` in US1);
  - `plumb skill onboard` prints the body;
  - an unknown name exits 2;
  - `plumb --help` contains the `after_help` line (FR-027);
  - every body starts with its title, then the preamble, and holds no version number;
  - no whole code span in a body equals a type or field name from
    `tests/fixtures/agent-ready/expected/draft.toml` (written by T006). Exempt are plumb's own
    vocabulary (command and MCP tool names, the kinds `string`, `string-list`, `date`, `enum`)
    and the fixed draft names (`instructions`, `doc`, `title`, `requires`, `see-also`). Example
    names that must not appear: `decisions`, `billing`;
  - text and JSON goldens for list and print; the unknown name is a clap usage error (stderr, exit 2).
- [X] T010 [P] [US1] Add `sweep_009` with an `init` case to `crates/plumb/tests/determinism.rs`,
  using the shuffling test lister through `Env.lister` with 1 and 8 threads. Add
  `ShuffledLister::list_tree` in `crates/plumb/tests/common/mod.rs`.
- [X] T011 [P] [US1] Write `crates/plumb/tests/us1_path.rs` (SC-001). It chains `validate`,
  `skill onboard`, `init` and `status` on a copy of `repo/`. Each command after the first must be
  named in an earlier output, and the final next step must be `decide-schema`.
- [X] T012 [P] [US1] Write `crates/plumb/tests/mcp_skill.rs`, part 1 (FR-040):
  - `tools/list` contains `skill`, with and without `plumb.toml`;
  - the result follows 002's shape: `structuredContent.result.body` equals `plumb skill onboard`,
    with `exit_code` and `guidance`;
  - an invalid name gives `isError: true` with the usage envelope (exit 2);
  - `content[0]` is the full body, uncapped: a unit test in `crates/plumb/src/mcp/tools.rs`
    passes a body longer than 9,000 characters through the `skill` result builder;
  - with `--expect-version` set to another version, the mismatch line precedes the body in
    `content[0]`;
  - a size guard: each shipped skill body stays under 9,000 characters, so the exemption from
    002's caps never matters in practice;
- [X] T013 [P] [US1] Add these texts to `shipped_text_commands.rs`:
  - the no-corpus sentence;
  - `InitResult.next`;
  - the `init-exists` messages;
  - the draft header comment;
  - the `after_help` line;
  - the `onboard` body;
  - the `skill` tool description.

### Implementation

- [X] T014 [US1] Add the `draft` key to the four tables in `crates/plumb-core/src/schema/mod.rs`
  and `schema/parse.rs`, with data-model.md `DraftEntry.table`, `DraftEntry.line`,
  `DraftEntry.question` and `Schema.drafts` (in line order; spanned line per research R3).
- [X] T015 [US1] Add data-model.md `RuleCode::SchemaDraft` (`schema.draft`), appended after the
  last code, in `crates/plumb-core/src/validate/finding.rs`, and emit it in `validate/mod.rs`.
  `completion.rs` already counts paths outside the parsed files as touched: change
  `crates/plumb-core/src/completion.rs` only if T007's blocking test fails.
- [X] T016 [US1] Add data-model.md `NextStepKind::DecideSchema` after `FixError` in
  `crates/plumb-core/src/status.rs` (FR-015). Also:
  - add it to the `guidance.kind` enum in `crates/plumb-core/src/mcp_tools.rs` and to the
    guidance kind mapping in `crates/plumb/src/mcp/tools.rs`;
  - update the MCP goldens on purpose;
  - add it to the README paragraph that lists status's next-step order.
- [X] T017 [US1] Write `crates/plumb-core/src/draft.rs` with these data-model.md types:
  - `FileFacts.path`, `FileFacts.keys`, `FileFacts.type_value`, `FileFacts.instruction_file`,
    `FileFacts.has_id`;
  - `ValueKind` (with `Null`);
  - `Ignored.path`, `Ignored.dir`;
  - `Input.files`, `Input.ignored`, `Input.skipped` (with the `dir` flag), `Input.unparsed`,
    `Input.depth`;
  - `Group.type_name`, `Group.dir`, `Group.files`, `Group.cut`, `Group.adopt`;
  - `InitResult.path` (`-` for stdout), `InitResult.groups`, `InitResult.excluded`,
    `InitResult.drafts`, `InitResult.skipped`, `InitResult.unparsed`, `InitResult.next`,
    `InitResult.text` (only with `--out -`).

  `build()` covers FR-002–FR-006 and FR-010: grouping, reserved names and collisions, kind
  inference, and TOML rendering. In US1, `Group.adopt` is `None` and the title description does
  not name `plumb adopt`; T028 fills both in. Unit tests check that every rendered draft parses
  with `parse_schema`.
- [X] T018 [US1] Write `crates/plumb/src/commands/init.rs`:
  - the no-follow walk (research R1, R8a), through a `list_tree` method of the `Lister` trait
    in `crates/plumb/src/fs.rs` that reports symlinks;
  - the gitignore matcher, frontmatter-only parsing and a whole-file UTF-8 check (research R9);
  - the root and parent checks, with data-model.md `InitResult.refused` for `init-exists`;
  - `--out` and the result (FR-008, FR-009).

  Add `Init` to `crates/plumb/src/cli.rs` (data-model.md `Command.Init.out` and
  `Command.Init.depth`) and register the module in `crates/plumb/src/commands/mod.rs`.
- [X] T019 [US1] Append the FR-001 sentence (`NO_CORPUS_SETUP`) in
  `InvocationContext::no_corpus` in `crates/plumb/src/context.rs`.
- [X] T020 [US1] Write the US1 part of `crates/plumb-core/src/skills/onboard.md`: every FR-020
  onboard step (including `plumb status` for the next step) except adopt (T029) and skill install
  (T037), and not FR-022 (T037). Until T029, the IDs step says to add frontmatter by hand as
  `plumb validate` lists it. In
  `crates/plumb/src/commands/skill.rs` and `cli.rs`, add list and print (data-model.md
  `Command.Skill.name`) and the `after_help` line. Register the module in
  `crates/plumb/src/commands/mod.rs`.
- [X] T021 [US1] Add `schemas/skill.schema.json` (data-model.md `SkillResult.skills`,
  `SkillResult.name`, `SkillResult.body`; T035 extends it), then the `skill` MCP tool (FR-040),
  whose `outputSchema` includes that file: the definition in
  `crates/plumb-core/src/mcp_tools.rs`, with its `name` enum from `skills::list()` (data-model.md
  `mcp_tools`), and the handler in `crates/plumb/src/mcp/tools.rs`.
  - Update the `tools/list` goldens `tests/fixtures/mcp/session-coverage.jsonl` and
    `session-list-changed.jsonl`, `TOOL_NAMES` in `crates/plumb-core/src/mcp_tools.rs` and the
    tool-name list and `expected_inputs()` in `crates/plumb-core/tests/mcp_tools.rs`.
  - Add `skill` to the MCP tool list in `docs/claude-code.md`.
- [X] T022 [US1] Update schemas and docs:
  - add `schemas/init.schema.json`;
  - regenerate every `schemas/*.schema.json` that embeds the rule-code or next-step enum, and
    add the `init` (`Envelope<InitResult>`) and `skill` (`Envelope<SkillResult>`) entries to
    `generated()` in `crates/plumb-core/tests/json_schema.rs`;
  - document the `init` and `skill` (list, print) exit codes in `docs/exit-codes.md` (the
    `schema.draft` rule is documented in contracts/schema-toml.md);
  - add `init` and `skill` to the README Commands table, and link this feature's contracts
    (including `contracts/schema-toml.md`: the `draft` key and `schema.draft`) in the README
    contracts list.

**Checkpoint**: US1 passes its independent test on its own (MVP).

---

## Phase 4: User Story 2 - IDs for existing files (P2)

**Goal**: one `plumb adopt` per type gives existing files frontmatter.

**Independent Test**: spec US2, on `repo/` with `judgments/` applied.

### Tests (first, failing)

- [X] T023 [P] [US2] Add these judgment files to `tests/fixtures/agent-ready/judgments/`:
  - `plumb.toml.patch`: draft entries decided. It is written by hand before T028, against the US2
    title text of contracts/draft-toml.md, and declares the key that `frontmatter.patch` renames
    `type: adr` to (`kind`);
  - `frontmatter.patch`: the foreign `type: adr` key renamed to `kind`, as the corpus draft entry asks
    (SC-002).

  The unpatched `adr` file stays the refusal case in `cli_adopt.rs`.
- [X] T024 [US2] (after T023) Write `crates/plumb/tests/cli_adopt.rs`. It covers:
  - writing:
    - a new block;
    - a merge into existing frontmatter;
    - a matching `type` that is kept;
    - a title from an ATX heading, a setext heading, or the stem;
    - CRLF and BOM files;
  - skipping and filling:
    - skipped files with valid and invalid IDs;
    - a null or empty `id`, `type` or `title` filled in on its existing line;
    - an instruction file matched by `'*.md'` is skipped with reason `instruction-file`;
    - nothing below a skipped directory symlink is selected;
    - a `.gitignore` or markdown file in a parent of the root is never read (FR-051);
  - title escaping (quotes, backslash, a control character);
  - refusals:
    - `adopt.type-conflict`;
    - `adopt.collision` (after the path fallback);
    - `adopt.slug-empty`;
    - `adopt.no-match`, with the pattern in `path`;
    - `adopt.frontmatter`;
    - an unknown type is refused like `plumb new` refuses it (`type.unknown` with a suggestion,
      exit 1);
    - `plumb adopt <type>` without a pattern exits 2;
  - a non-ASCII stem falls back to the path slug;
  - slugs are cut before the collision check;
  - a second run changes nothing;
  - text and JSON goldens;
  - the US2 chain: on `repo/` with `judgments/` applied, run every adopt command `init` lists
    until `status` no longer says `adopt`, then `validate`, against
    `expected/validate-after-adopt.txt`.
- [X] T025 [P] [US2] Add the `adopt` next step to `crates/plumb/tests/cli_status.rs`:
  - parent-directory counts;
  - the cap at 10;
  - an empty-string `id`;
  - touched files after a lock;
  - an escalated draft plus files without an ID gives `adopt` (FR-015 order);
  - text and JSON goldens.
- [X] T026 [P] [US2] Update `tests/fixtures/agent-ready/expected/draft.toml` and the
  `cli_init.rs` goldens to the US2 draft, with hand-written adopt commands, including for the
  folder variants with `'`, `[a]` and `{b}`. For each listed command, assert that running it
  selects exactly its group. Add an `adopt` case to `sweep_009` in
  `crates/plumb/tests/determinism.rs`. Update the `cli_skill.rs` print goldens (text and JSON)
  for the onboard adopt step. `plumb.toml.patch` keeps init's type names, so the chain runs
  init's commands as listed.
  Add the adopt refusal messages, the `adopt` next-step message, the groups' adopt commands and
  the draft descriptions to `shipped_text_commands.rs`.

### Implementation

- [X] T027 [US2] Write `crates/plumb-core/src/edit/adopt.rs` and register it in
  `crates/plumb-core/src/edit/mod.rs`. It covers selection, IDs, insertion and refusals
  (FR-011–FR-014, research R4), with these data-model.md types:
  - `Adopted.path`, `Adopted.id`, `Adopted.wrote`, `Adopted.title`;
  - `AdoptResult.doc_type`, `AdoptResult.adopted`, `AdoptResult.skipped`,
    `AdoptResult.refused`;
  - `Refusal.path`, `Refusal.kind` (the six values), `Refusal.message`, `Refusal.suggestion`.
- [X] T028 [US2] Write `crates/plumb/src/commands/adopt.rs` and add `Adopt` to
  `crates/plumb/src/cli.rs` (data-model.md `Command.Adopt.doc_type`, `Command.Adopt.patterns`),
  and register it in `crates/plumb/src/commands/mod.rs`.
  - Add `schemas/adopt.schema.json`, and list it in `crates/plumb-core/tests/json_schema.rs`.
  - Document the `adopt` exit codes in `docs/exit-codes.md`, and add `adopt` to the README
    Commands table.
  - In `crates/plumb-core/src/draft.rs`, fill data-model.md `Group.adopt` (the FR-009 commands)
    and the title description that names `plumb adopt`, so that T026's goldens pass.
- [X] T029 [US2] Add data-model.md `NextStepKind::Adopt`, after `DecideSchema`, in `crates/plumb-core/src/status.rs`
  (FR-015), with the same `mcp_tools.rs`, `mcp/tools.rs`, MCP golden and README updates as T016,
  and regenerate the affected schemas. Add the adopt step to
  `crates/plumb-core/src/skills/onboard.md`: the FR-009 pattern rule, instruction files first,
  and the slug-refusal advice from FR-012, plus fixing ids that another tool put there (the
  `[corpus]` draft lists them).

**Checkpoint**: US1 and US2 pass independently.

---

## Phase 5: User Story 3 - Skills that cover the whole job (P3)

**Goal**: the four skills are installed in every user skill folder, checked against the
binary, and one source feeds every channel.

**Independent Test**: spec US3, with a temporary home; the FR-031 scenarios.

### Tests (first, failing)

- [X] T030 [P] [US3] Extend `crates/plumb/tests/cli_skill.rs`:
  - `plumb skill` lists four skills, and the print goldens (text and JSON) are updated for the
    full preamble and the new onboard steps;
  - stale `plumb-*` folders created in reverse byte order are reported in byte order;
  - install writes both folders, and nothing else under `<home>` (FR-024);
  - the output is ordered by folder, then path, in byte order;
  - `plumb skill <name>` equals the installed `SKILL.md` minus its frontmatter (US3-4);
  - `--check`: a match, a changed file, a missing file, and the version in `metadata`;
  - a foreign `SKILL.md` exits 5 with nothing written, for install and for `--check`;
  - a plumb-owned skill that is no longer shipped is removed, and its folder too only when
    empty;
  - `no-home`;
  - usage errors: `<name>` with `--install`, and `--check` or `--home` without `--install`;
  - text and JSON goldens for install and check, with `skill-foreign` and `no-home` in
    `errors[]`.
- [X] T031 [P] [US3] Write `crates/plumb/tests/skills_docs.rs` (FR-026):
  - `docs/onboarding.md` equals `plumb skill onboard`;
  - the `edit`, `relate` and `onboard` bodies contain the shared fragments byte for byte (the
    mention review in `relate` and `onboard`, the rules in `edit` and `relate`);
  - the repository skill with the pointer sentence removed equals its pre-009 text, kept as
    the reference in `tests/fixtures/guide/pre-009-SKILL.md` (copied before the goldens are
    updated).

  Update every committed repository-skill golden:
  - the goldens in `crates/plumb/tests/cli_guide.rs` and `cli_plugin.rs`;
  - `crates/plumb-core/tests/guide.rs`;
  - `tests/fixtures/guide/**/expected-SKILL.md`, `tests/fixtures/guide/decision-rules/mcp-SKILL.md`,
    and `tests/fixtures/guide/{changed,decision-rules}/.claude/skills/plumb/SKILL.md`;
  - `examples/claude-code/**/SKILL.md` and `examples/hosts/**/SKILL.md`.
- [X] T032 [US3] Write `crates/plumb/tests/agent_ready_e2e.rs` (FR-031, SC-002):
  - onboarding runs from `repo/`, using only `judgments/`, and ends with `plumb check`,
    `plumb lock`, `plumb lock --check` and `plumb plugin --check` all exiting 0;
  - the relate, edit and maintain scenarios run on the onboarded copy;
  - a final assertion compares the recorded commands with the mentions in every skill body.

  Add `tests/fixtures/agent-ready/judgments/review.jsonl`. Add to `shipped_text_commands.rs` the
  `relate`, `edit` and `maintain` bodies, and the `skill-foreign` and `no-home` messages.

### Implementation

- [X] T033 [US3] Add data-model.md `Env.home` (from `HOME`, or `USERPROFILE` on Windows):
  - in `crates/plumb/src/lib.rs` and `crates/plumb/src/main.rs`;
  - kept in `effective_env` in `crates/plumb/src/context.rs`;
  - `home` set in the other `Env { … }` constructions, in `crates/plumb/src/hook/hosts/mod.rs` and
    `crates/plumb/src/context.rs`, and `home: None` in the literals under `crates/plumb/tests/`.
- [X] T034 [US3] Add data-model.md `Host.user_skill_dir` in `crates/plumb/src/hook/hosts/mod.rs`,
  and set it in `claude.rs`, `codex.rs`, `gemini.rs`, `copilot.rs`, `cursor.rs` and
  `test_host.rs` (`None`).
- [X] T035 [US3] Add `install_file(name, version)` and the install plan (research R7) in
  `crates/plumb-core/src/skills/mod.rs`.
  - In `crates/plumb/src/commands/skill.rs` and `cli.rs`, add `--install`, `--check` and
    `--home` (data-model.md `Command.Skill.install`, `Command.Skill.check`,
    `Command.Skill.home`; FR-024, FR-025).
  - Results use data-model.md `SkillResult.files`, with the six install `action` values, and
    `SkillResult.check`.
  - Extend `schemas/skill.schema.json` (regenerated through `crates/plumb-core/tests/json_schema.rs`
    and the `skill` outputSchema in the `tools/list` goldens), and document the install and check exit codes in
    `docs/exit-codes.md`.
- [X] T036 [US3] Add `relate`, `edit` and `maintain` to `SKILLS` (the `skill` tool's enum grows:
  update `tests/fixtures/mcp/session-coverage.jsonl`, `session-list-changed.jsonl`,
  `expected_inputs()` in `crates/plumb-core/tests/mcp_tools.rs` and
  `crates/plumb/tests/mcp_skill.rs`), and write their bodies in
  `crates/plumb-core/src/skills/relate.md`, `edit.md` and `maintain.md` (FR-020). Add the
  pointer sentence to the onboarding section in `crates/plumb-core/src/guide.rs` (FR-026).
- [X] T037 [US3] In `crates/plumb-core/src/skills/`, add FR-021's install-check rule to the
  preamble, and the skill-install step and the FR-022 step to `onboard.md`. Then:
  - regenerate `docs/onboarding.md` from `plumb skill onboard`;
  - in `README.md`:
    - add `plumb skill --install` as install step 7 of "From a release" and as the last step of
      "From source";
    - make "Set up" point to `plumb skill onboard`, `plumb init` and `plumb adopt` instead of
      writing `plumb.toml` by hand;
    - add `skill --install` to the Commands table;
  - add a "User-level skills" section to `docs/hosts.md` and `docs/claude-code.md`. For each
    host, it states whether user-level `.agents/skills` or `.claude/skills` loading is
    documented or unverified.

**Checkpoint**: US1–US3 pass independently; SC-002 and SC-006 hold, and SC-003 holds for the
texts present so far.

---

## Phase 6: User Story 4 - MCP clients find the onboarding (P4)

**Goal**: instructions that depend on whether a corpus exists (FR-041, contracts/mcp.md). The
`skill` tool exists since US1.

**Independent Test**: spec US4.

- [ ] T038 [P] [US4] Write part 2 of `crates/plumb/tests/mcp_skill.rs`: `initialize` with and
  without `plumb.toml`. Update the `initialize` responses in `tests/fixtures/mcp/session-*.jsonl`
  (read by `crates/plumb/tests/mcp.rs`),
  and add both instruction texts to `shipped_text_commands.rs`.
- [ ] T039 [US4] In `crates/plumb/src/mcp/server.rs`, resolve the root at `initialize` (new) and
  add `NO_CORPUS_INSTRUCTIONS` and the `skill` sentence, and describe both instruction texts in
  `docs/claude-code.md`.

**Checkpoint**: US1–US4 pass independently.

---

## Phase 7: Polish

- [ ] T040 [P] Add benchmarks and record them:
  - `draft::build` cases in `crates/plumb-core/benches/wallclock.rs` and `instructions.rs`
    (instruction-count gate);
  - a wall-clock case for the whole `plumb init` on a copy of the generated 2,000-file corpus without its `plumb.toml`, in
    `crates/plumb/benches/init.rs` (SC-005, local only), with a `[[bench]] name = "init",
    harness = false` entry in `crates/plumb/Cargo.toml`;
  - the results in `docs/benchmarks.md`.
- [ ] T041 Write the `CHANGELOG.md` entry, covering:
  - the new commands;
  - the `skill` MCP tool and the no-corpus MCP instructions;
  - the next-step kinds `decide-schema` and `adopt`;
  - `schema.draft`;
  - the no-corpus sentence;
  - the repository skill pointer (rerun `plumb plugin` or `plumb guide`, per the spec's
    clarifications).
- [ ] T042 Run quickstart.md by hand on a fresh copy of the fixture, and fix any divergence.

---

## Dependencies & Execution Order

- The order is strict: Setup → Foundational → US1 → US2 → US3 → US4 → Polish. Each story's
  checkpoint is reviewed before the next story starts.
- Every checkpoint passes with only the tasks up to it:
  - a text names a command or flag only from the story that adds it;
  - `Group.adopt` arrives in US2;
  - the other skills, install and FR-022 arrive in US3.
- The branch is merged and released once, after Polish. The checkpoints are review points, not
  releases.
- Within a story, tests come first ([P] among themselves), then the implementation in the order
  listed.

## Parallel Example: User Story 1

```text
T006 cli_init.rs | T007 draft-entry tests | T008 no-corpus goldens | T010 sweep | T011 us1_path.rs | T012 mcp_skill.rs | T013 shipped texts
then T009 cli_skill.rs (reads T006's expected draft)
```

## Implementation Strategy

The MVP is Phase 1, Phase 2 and US1. US2, US3 and US4 follow, each reviewed at its checkpoint,
with one release after Polish.
