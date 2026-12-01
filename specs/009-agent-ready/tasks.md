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

- [ ] T001 Add the `ignore` dependency (gitignore matcher, research R1) in `Cargo.toml`
  `[workspace.dependencies]` and `crates/plumb/Cargo.toml`. Give the one-line reason from R1
  both as a comment and in the commit message; the PR description repeats it (Dependency gate).
- [ ] T002 [P] Create the synthetic fixture `tests/fixtures/agent-ready/` as plan.md "Fixture"
  lists it: `repo/` (no `plumb.toml`), `variants/` and `README.md`. The README says the fixture
  is synthetic and what each file exercises.

---

## Phase 2: Foundational (blocks all stories)

- [ ] T003 Write the command-mention extractor and clap checker (research R8) in
  `crates/plumb/tests/common/shipped_text.rs`. It provides `mentions(text) -> Vec<Mention>`,
  `check(mention) -> Result`, and a recorder for the argument vectors of commands that ran.
- [ ] T004 Write `crates/plumb/tests/shipped_text_commands.rs` (spec FR-030) over the texts that
  exist today (research R8 "Texts scanned"). Fix every wrong mention it finds in the text's own
  source file. Each story's test block adds that story's new texts.
- [ ] T005 Create `crates/plumb-core/src/skills/mod.rs` (contracts/skills.md) and register it in
  `crates/plumb-core/src/lib.rs`. It holds:
  - data-model.md `Skill.name`, `Skill.description` and `Skill.source`;
  - `SKILLS` with all four entries;
  - `body(name)` with the four directives;
  - `list()`, whose names also form the MCP enum.

  Create `onboard.md`, `relate.md`, `edit.md` and `maintain.md` in
  `crates/plumb-core/src/skills/`, each with a title, `{{preamble}}` and its directives as
  stubs. US1 fills `onboard`, and US3 fills the others.

  In `crates/plumb-core/src/guide.rs`, move the mention-review steps into a shared function of
  `Access`. Guide output must stay byte-identical, so the `cli_guide.rs` goldens do not change.
  Write the unit tests for the fragment expansion first, and see them fail before the code.

  The preamble holds FR-021's first rule. US3 adds the install-check rule, together with
  `skill --install`.

**Checkpoint**: the foundation is ready, and existing goldens are unchanged.

---

## Phase 3: User Story 1 - From nothing to a valid draft (P1) 🎯 MVP

**Goal**: An agent with no `plumb.toml` gets the pointer, the onboarding text, a draft that
parses, the draft findings and the next step.

**Independent Test**: spec US1, run on `tests/fixtures/agent-ready/repo/`.

### Tests (first, failing)

- [ ] T006 [P] [US1] Write `crates/plumb/tests/cli_init.rs`. It covers:
  - text and JSON goldens of `plumb init` on `repo/`, with the draft compared to
    `tests/fixtures/agent-ready/expected/plumb.toml` (contracts/draft-toml.md);
  - every case in the spec's Edge Cases list that concerns `init`, using `variants/`;
  - gitignore handling (FR-002, FR-006):
    - an ignored single `.md` file;
    - a nested `.gitignore` with a `!` negation;
    - a `.gitignore` in a parent of the root, which must have no effect (FR-051);
  - `init-exists` for the target file, for a parent (with and without `--root`, with `--out`);
  - `--out -` in text and JSON;
  - `--depth 0` exits 2.
- [ ] T007 [P] [US1] Write the draft-key tests:
  - `tests/fixtures/draft-schema/`: a decided schema, plus a variant with draft entries;
  - `crates/plumb/tests/cli_validate.rs`:
    - `schema.draft` findings with line and value, in text and JSON;
    - an empty `draft` string is a schema error (exit 3);
  - `crates/plumb/tests/cli_check.rs` and `cli_status.rs`:
    - drafts block `check` and `lock` after a lock, with no file touched;
    - an escalated draft entry gives `wait-on-user`;
    - `decide-schema` comes after `fix-error`.
- [ ] T008 [P] [US1] Make the no-corpus expectations end with the FR-001 sentence. Update
  `crates/plumb/tests/cli_paths.rs`, `cli_basics.rs`, `hooks_cwd.rs` and `host_copilot.rs`, and
  the snapshots `crates/plumb/tests/snapshots/claude_guard__*no_toml*.snap` and
  `claude_guard__cwd_post_without_project_dir.snap`.
- [ ] T009 [P] [US1] Write the list and print part of `crates/plumb/tests/cli_skill.rs`:
  - `plumb skill` lists the four names with their descriptions;
  - `plumb skill onboard` prints the body;
  - an unknown name exits 2;
  - `plumb --help` contains the `after_help` line (FR-027);
  - every body starts with its title and then the preamble, and holds no version number.
- [ ] T010 [P] [US1] Add `sweep_009` with an init case to `crates/plumb/tests/determinism.rs`.
  It uses the shuffling test lister through `Env.lister`, with 1 and 8 threads. Add
  `ShuffledLister::list_tree` in `crates/plumb/tests/common/mod.rs`.
- [ ] T011 [P] [US1] Write `crates/plumb/tests/us1_path.rs` (SC-001). It chains `validate`,
  `skill onboard`, `init` and `status` on a copy of `repo/`. Each command after the first must be
  named in an earlier output, and the final next step is `decide-schema`.
- [ ] T012 [P] [US1] Add to `shipped_text_commands.rs`:
  - the no-corpus sentence;
  - the `init` next steps and the adopt commands;
  - the `init-exists` messages;
  - the draft header comment;
  - the `onboard` body.

### Implementation

- [ ] T013 [US1] Add the `draft` key to the four tables in `crates/plumb-core/src/schema/mod.rs`
  and `schema/parse.rs`. Use data-model.md `DraftEntry.table`, `DraftEntry.line`,
  `DraftEntry.question` and `Schema.drafts` (in line order; spanned line per research R3).
- [ ] T014 [US1] Add data-model.md `RuleCode::SchemaDraft` (`schema.draft`) in
  `crates/plumb-core/src/validate/finding.rs`, appended after the last code, and emit it in
  `validate/mod.rs`. In `crates/plumb-core/src/completion.rs`, count `plumb.toml` as always
  touched (FR-007).
- [ ] T015 [US1] Add data-model.md `NextStepKind::DecideSchema` after `FixError` in
  `crates/plumb-core/src/status.rs` (FR-015). Add it to the status `next_step.kind` enum in
  `crates/plumb-core/src/mcp_tools.rs` and to the guidance kind mapping in
  `crates/plumb/src/mcp/tools.rs`, and update the MCP goldens on purpose.
- [ ] T016 [US1] Write `crates/plumb-core/src/draft.rs` with these data-model.md types:
  - `FileFacts.path`, `FileFacts.keys`, `FileFacts.type_value`, `FileFacts.instruction_file`;
  - `ValueKind` (with `Null`);
  - `Ignored.path`, `Ignored.dir`;
  - `Input.files`, `Input.ignored`, `Input.skipped`, `Input.unparsed`, `Input.depth`;
  - `Group.type_name`, `Group.dir`, `Group.files`, `Group.cut`, `Group.adopt`;
  - `InitResult.path` (`-` for stdout), `InitResult.groups`, `InitResult.excluded`,
    `InitResult.drafts`, `InitResult.skipped`, `InitResult.unparsed`, `InitResult.next`, and
    `InitResult.text` (only with `--out -`).

  Its `build()` covers FR-002–FR-006 and FR-010: grouping, reserved names and collisions,
  kind inference, and TOML rendering. Unit tests check that every rendered draft parses with
  `parse_schema`.
- [ ] T017 [US1] Write `crates/plumb/src/commands/init.rs`:
  - the no-follow walk (research R1, R8a) through the `Lister` trait in `crates/plumb/src/fs.rs`,
    with a `list_tree` method that reports symlinks;
  - the gitignore matcher and frontmatter-only reads;
  - the root and parent checks, `--out`, and the result (FR-008, FR-009).

  Add `Init` to `crates/plumb/src/cli.rs` (data-model.md `Command.Init.out` and
  `Command.Init.depth`, at least 1, default 2) and register the module in
  `crates/plumb/src/commands/mod.rs`.
- [ ] T018 [US1] Append the FR-001 sentence in `InvocationContext::no_corpus` in
  `crates/plumb/src/context.rs`.
- [ ] T019 [US1] Write the US1 part of the `onboard` body in
  `crates/plumb-core/src/skills/onboard.md`: every FR-020 onboard step and FR-022, except the
  adopt step (T028) and the skill-install step (T035). Each step uses only commands that exist at
  this checkpoint, so the FR-030 test passes. In `crates/plumb/src/commands/skill.rs` and `cli.rs`,
  add list and print (data-model.md `Command.Skill.name`) and the `after_help` line.
- [ ] T020 [US1] Add `schemas/init.schema.json`, and `schemas/skill.schema.json` with the
  data-model.md `SkillResult.skills`, `SkillResult.name` and `SkillResult.body` shapes.
  Regenerate every `schemas/*.schema.json` that embeds the rule-code or next-step enum, and
  update the schema generation test in `crates/plumb-core`. Document the `init` and `skill`
  (list, print) exit codes and the `schema.draft` rule in `docs/exit-codes.md`.

**Checkpoint**: US1 passes its independent test on its own; MVP.

---

## Phase 4: User Story 2 - IDs for existing files (P2)

**Goal**: one `plumb adopt` per type gives existing files frontmatter.

**Independent Test**: spec US2, on `repo/` with `judgments/` applied.

### Tests (first, failing)

- [ ] T021 [P] [US2] Add the judgment files in `tests/fixtures/agent-ready/judgments/`:
  - `plumb.toml.patch`: draft entries decided;
  - `frontmatter.patch`: renames the foreign `type: adr` key, as the corpus draft entry asks
    (SC-002).

  The unpatched `adr` file stays the refusal case in `cli_adopt.rs`.
- [ ] T022 [P] [US2] Write `crates/plumb/tests/cli_adopt.rs`. It covers:
  - writing:
    - a new block;
    - a merge into existing frontmatter;
    - a matching `type` that is kept;
    - a title from an ATX heading, a setext heading, or the stem;
    - CRLF and BOM files;
  - skipping and filling:
    - skipped files with valid and invalid IDs;
    - a null or empty `id`, `type` or `title` filled in on its existing line;
  - title escaping (quotes, backslash, a control character);
  - refusals:
    - `adopt.type-conflict`;
    - `adopt.collision` (after the path fallback);
    - `adopt.slug-empty`;
    - `adopt.no-match`;
    - `adopt.frontmatter`;
    - an unknown type exits 2;
  - a non-ASCII stem falls back to the path slug;
  - slugs are cut before the collision check;
  - a second run is a no-op;
  - text and JSON goldens.
- [ ] T023 [P] [US2] Add the `adopt` next step to `crates/plumb/tests/cli_status.rs`:
  - parent-directory counts;
  - the cap at 10;
  - an empty-string `id`;
  - touched files after a lock;
  - an escalated draft plus files without an ID gives `adopt` (FR-015 order).
- [ ] T024 [P] [US2] Add an adopt case to `sweep_009` in `crates/plumb/tests/determinism.rs`,
  and add the adopt refusal messages and the `adopt` next-step message to
  `shipped_text_commands.rs`.

### Implementation

- [ ] T025 [US2] Write `crates/plumb-core/src/edit/adopt.rs` and register it in
  `crates/plumb-core/src/edit/mod.rs`. It covers selection, IDs, insertion and refusals
  (FR-011–FR-014, research R4), with these data-model.md types:
  - `Adopted.path`, `Adopted.id`, `Adopted.wrote`, `Adopted.title`;
  - `AdoptResult.doc_type`, `AdoptResult.adopted`, `AdoptResult.skipped`,
    `AdoptResult.refused`;
  - `Refusal.kind` (the five values).
- [ ] T026 [US2] Write `crates/plumb/src/commands/adopt.rs`. Add `Adopt` to
  `crates/plumb/src/cli.rs` (data-model.md `Command.Adopt.doc_type`, and
  `Command.Adopt.patterns` with at least one), and add `schemas/adopt.schema.json`. Document the
  `adopt` exit codes in `docs/exit-codes.md`.
- [ ] T027 [US2] Add data-model.md `NextStepKind::Adopt` in `crates/plumb-core/src/status.rs`
  (FR-015), with the same `mcp_tools.rs` and `mcp/tools.rs` additions as T015, and regenerate
  the affected schemas.
- [ ] T028 [US2] Add the adopt step to `crates/plumb-core/src/skills/onboard.md`: the FR-009
  pattern rule, instruction files first, and the slug-refusal advice from FR-012.

**Checkpoint**: US1 and US2 pass independently.

---

## Phase 5: User Story 3 - Skills that cover the whole job (P3)

**Goal**: the four skills are installed in every user skill folder, checked against the
binary, and one source feeds every channel.

**Independent Test**: spec US3, with a temporary home; the FR-031 scenarios.

### Tests (first, failing)

- [ ] T029 [P] [US3] Extend `crates/plumb/tests/cli_skill.rs` with install and check:
  - files written in both folders, and nothing else under `<home>` (FR-024);
  - `--check` with a match, a changed file, a missing file, and the version in `metadata`;
  - a foreign `SKILL.md` exits 5 with nothing written, for install and for `--check`;
  - a plumb-owned skill that is no longer shipped is removed;
  - `no-home`;
  - usage errors: `<name>` with `--install`, and `--check` or `--home` without `--install`.
- [ ] T030 [P] [US3] Write `crates/plumb/tests/skills_docs.rs` (FR-026):
  - `docs/onboarding.md` equals `plumb skill onboard`;
  - the `edit` and `relate` bodies contain the shared fragments byte for byte;
  - the repository skill differs from 0.1.5's only by the pointer sentence.

  Update the guide and plugin goldens in `crates/plumb/tests/cli_guide.rs` and
  `cli_plugin.rs`.
- [ ] T031 [US3] Write `crates/plumb/tests/agent_ready_e2e.rs` (FR-031, SC-002):
  - onboarding runs from `repo/`, using only `judgments/`, to `plumb check`, `plumb lock`,
    `plumb lock --check` and `plumb plugin --check`, all exiting 0;
  - the relate, edit and maintain scenarios run on the onboarded copy;
  - a final assertion compares the recorded commands with the mentions in every skill body.

  Add `tests/fixtures/agent-ready/judgments/review.jsonl`. Add to `shipped_text_commands.rs`
  the `relate`, `edit` and `maintain` bodies and the `skill-foreign` and `no-home` messages.

### Implementation

- [ ] T032 [US3] Add data-model.md `Env.home` (from `HOME`, or `USERPROFILE` on Windows) in
  `crates/plumb/src/lib.rs` and `crates/plumb/src/main.rs`, and keep it in `effective_env` in
  `crates/plumb/src/context.rs`.
- [ ] T033 [US3] Add data-model.md `Host.user_skill_dir` in
  `crates/plumb/src/hook/hosts/mod.rs` and set it in `claude.rs`, `codex.rs`, `gemini.rs`,
  `copilot.rs`, `cursor.rs` and `test_host.rs` (`None`).
- [ ] T034 [US3] Add `install_file(name, version)` and the install plan (research R7) in
  `crates/plumb-core/src/skills/mod.rs`. In `crates/plumb/src/commands/skill.rs` and `cli.rs`,
  add `--install`, `--check` and `--home` (data-model.md `Command.Skill.install`,
  `Command.Skill.check`, `Command.Skill.home`; FR-024, FR-025). Results use data-model.md
  `SkillResult.files` with the six install `action` values, and `SkillResult.check`. Extend
  `schemas/skill.schema.json`, and document the install and check exit codes in
  `docs/exit-codes.md`.
- [ ] T035 [US3] Write the full bodies of `crates/plumb-core/src/skills/relate.md`, `edit.md` and
  `maintain.md` (FR-020). Add the install-check rule to the preamble (FR-021), and the
  `plumb skill --install` step to `onboard.md`. Add the pointer sentence to the onboarding section in
  `crates/plumb-core/src/guide.rs` (FR-026).
- [ ] T036 [US3] Update the docs:
  - regenerate `docs/onboarding.md` from `plumb skill onboard`;
  - in `README.md`, add `plumb skill --install` as install step 7, and make "Set up" point to
    `plumb skill onboard`, `plumb init` and `plumb adopt` instead of writing `plumb.toml` by
    hand;
  - add a "User-level skills" section to `docs/hosts.md` and `docs/claude-code.md`. For each
    host, state whether user-level `.agents/skills` or `.claude/skills` loading is documented
    or unverified (as 005 states gaps).

**Checkpoint**: US1–US3 pass independently; SC-002, SC-003 and SC-006 hold.

---

## Phase 6: User Story 4 - MCP clients find the onboarding (P4)

**Goal**: the `skill` tool and corpus-dependent instructions (contracts/mcp.md).

**Independent Test**: spec US4.

### Tests (first, failing)

- [ ] T037 [P] [US4] Write `crates/plumb/tests/mcp_skill.rs`:
  - `initialize` with and without `plumb.toml`;
  - `tools/list` contains `skill` both ways;
  - the `skill` text equals `plumb skill onboard`, and an invalid name fails;
  - a corpus tool without a corpus returns the FR-001 sentence.

  Update the existing MCP session goldens in `crates/plumb/tests/mcp.rs`. Add both instruction
  texts and the `skill` tool description to `shipped_text_commands.rs`.

### Implementation

- [ ] T038 [US4] Add the `skill` tool definition in `crates/plumb-core/src/mcp_tools.rs`: its
  `name` enum is `skills::list()`, per data-model.md `mcp_tools`. Add the handler in
  `crates/plumb/src/mcp/tools.rs`.
- [ ] T039 [US4] Add `NO_CORPUS_INSTRUCTIONS` and the `skill` sentence in
  `crates/plumb/src/mcp/server.rs`.

**Checkpoint**: US1–US4 pass independently.

---

## Phase 7: Polish

- [ ] T040 [P] Add `draft::build` bench cases in `crates/plumb-core/benches/wallclock.rs` and
  `instructions.rs`, and record the SC-005 result in `docs/benchmarks.md`.
- [ ] T041 Write the `CHANGELOG.md` entry, covering:
  - the new commands;
  - `schema.draft`;
  - the no-corpus sentence;
  - the repository skill pointer (rerun `plumb plugin` or `plumb guide`, as the spec's
    clarifications say).
- [ ] T042 Run quickstart.md by hand on a fresh copy of the fixture and fix any divergence.

---

## Dependencies & Execution Order

- The order is strict: Setup, Foundational, US1, US2, US3, US4, Polish. Each story's checkpoint
  is reviewed before the next story starts.
- US2 needs US1: the draft schema and `skill` print.
- US3 needs US2, because the e2e test runs adopt.
- US4 edits the same files as US1 and US2 (`mcp_tools.rs`, `mcp/tools.rs`, the MCP goldens),
  so it follows them.
- Within a story, tests come first ([P] among themselves), then the implementation in the order
  listed.

## Parallel Example: User Story 1

```text
T006 cli_init.rs | T007 draft-key tests | T008 no-corpus goldens | T009 cli_skill.rs
T010 sweep | T011 us1_path.rs | T012 shipped texts
```

## Implementation Strategy

The MVP is Phase 1, Phase 2 and US1. After that come US2, US3 and US4; each one is releasable at
its checkpoint.
