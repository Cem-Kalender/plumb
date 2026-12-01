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

- [ ] T001 Add the `ignore` dependency (gitignore matcher, research R1), with its one-line
  reason as a comment, in `Cargo.toml` `[workspace.dependencies]` and
  `crates/plumb/Cargo.toml`.
- [ ] T002 [P] Create the synthetic fixture `tests/fixtures/agent-ready/repo/` as plan.md
  "Fixture" lists it, including `.gitignore` and `build/out.md`, with no `plumb.toml`. Add
  `tests/fixtures/agent-ready/README.md`, which states that the fixture is synthetic and what
  each file exercises.

---

## Phase 2: Foundational (blocks all stories)

- [ ] T003 Write the command-mention extractor and clap checker (research R8) in
  `crates/plumb/tests/common/shipped_text.rs`. It provides `mentions(text) -> Vec<Mention>`,
  `check(mention) -> Result`, and a recorder for the argument vectors of commands that ran.
- [ ] T004 Write `crates/plumb/tests/shipped_text_commands.rs` (spec FR-030) over the texts that
  exist today. Those texts are the repository skill for every `tests/fixtures/*/plumb.toml`
  (both `Access` variants), `mcp::server::INSTRUCTIONS`, every MCP tool description, every
  `NextStep.command`, and `docs/onboarding.md`. Fix every wrong mention it finds in the text's
  own source file. Each later story adds its new texts to this test.
- [ ] T005 Create the skill registry and fragment expansion in `crates/plumb-core/src/skills/mod.rs`
  (contracts/skills.md), with unit tests. It holds `Skill`, `SKILLS`, `body(name)` with the
  `{{preamble}}`, `{{workflow}}`, `{{rules}}` and `{{mention-review}}` directives, and `list()`.
  In `crates/plumb-core/src/guide.rs`, move the mention-review steps into a shared constant;
  guide output must stay byte-identical (existing `cli_guide.rs` goldens unchanged).
  Register the module in `crates/plumb-core/src/lib.rs`.

**Checkpoint**: the foundation is ready, and existing goldens are unchanged.

---

## Phase 3: User Story 1 - From nothing to a valid draft (P1) 🎯 MVP

**Goal**: An agent with no `plumb.toml` gets the pointer, the onboarding text, a draft that
parses, the draft findings and the next step.

**Independent Test**: spec US1, run on `tests/fixtures/agent-ready/repo/`.

### Tests (first, failing)

- [ ] T006 [P] [US1] Write `crates/plumb/tests/cli_init.rs`. It covers:
  - text and JSON goldens of `plumb init` on the fixture, with the draft compared to
    `tests/fixtures/agent-ready/expected/plumb.toml` (contracts/draft-toml.md);
  - the edge cases of spec "Edge Cases" (no markdown, unparsed file, symlink skipped,
    non-UTF-8 path exits 5, mixed kinds, null values, invalid dates, reserved type names,
    reserved frontmatter keys `id`/`type`/`refs`, only `CLAUDE.md` present, `--depth 1`);
  - `init-exists` for the target file, for a parent (with and without `--root`) and for
    `--out`;
  - `--out -` in text and JSON;
  - `--depth 0` exits 2.
- [ ] T007 [P] [US1] Write the draft key tests:
  - `tests/fixtures/draft-schema/` (a decided schema plus a variant with draft entries);
  - `crates/plumb/tests/cli_validate.rs`: `schema.draft` findings with line and value, text and
    JSON; an empty `draft` string is a schema error, exit 3;
  - `crates/plumb/tests/cli_check.rs` and `cli_status.rs`: drafts block `check`/`lock` after a
    lock with no file touched; an escalated draft entry gives `wait-on-user`; next step
    `decide-schema` comes after `fix-error`.
- [ ] T008 [P] [US1] Update the no-corpus expectations to end with the FR-001 sentence (spec
  FR-001) in `crates/plumb/tests/cli_paths.rs`, `cli_basics.rs`, `hooks_cwd.rs`,
  `host_copilot.rs` and the `crates/plumb/tests/snapshots/claude_guard__*no_toml*.snap` and
  `claude_guard__cwd_post_without_project_dir.snap` snapshots.
- [ ] T009 [P] [US1] Write `crates/plumb/tests/cli_skill.rs`, list and print part:
  - `plumb skill` lists four names;
  - `plumb skill onboard` prints the body;
  - an unknown name exits 2;
  - `plumb --help` contains the after_help line (FR-027).
- [ ] T010 [P] [US1] Add a `sweep_009` init case (shuffled listing, 1 and 8 threads) to
  `crates/plumb/tests/determinism.rs`.

### Implementation

- [ ] T011 [US1] In `crates/plumb-core/src/schema/mod.rs` and `schema/parse.rs`, add the `draft`
  key to the four tables, with `DraftEntry.table`, `DraftEntry.line`, `DraftEntry.question` and
  `Schema.drafts` as in data-model.md (spanned line: research R3).
- [ ] T012 [US1] Add `RuleCode::SchemaDraft` (`schema.draft`) and its findings in
  `crates/plumb-core/src/validate/finding.rs` and `validate/mod.rs`. In
  `crates/plumb-core/src/completion.rs`, count `plumb.toml` as always touched (FR-007).
- [ ] T013 [US1] Add `NextStepKind::DecideSchema` (data-model.md `NextStepKind`) in
  `crates/plumb-core/src/status.rs`, after `FixError` (FR-015, first half); add the kind to the
  status `next_step.kind` enum in `crates/plumb-core/src/mcp_tools.rs` and to the guidance kind
  mapping in `crates/plumb/src/mcp/tools.rs`, and update the MCP goldens on purpose.
- [ ] T014 [US1] Write `crates/plumb-core/src/draft.rs`: data-model.md `Input` (`files`, `ignored`, `skipped`,
  `unparsed`, `depth`), `FileFacts`, `ValueKind`, `Group` (`type_name`, `dir`, `files`, `cut`,
  `adopt`), `InitResult` (every field listed there) and `build()`, covering grouping, reserved names and collisions, kind inference and TOML
  rendering (FR-002–FR-006, FR-010). Unit tests check that every rendered draft parses with
  `parse_schema`.
- [ ] T015 [US1] Write `crates/plumb/src/commands/init.rs`: the walk, the gitignore matcher,
  frontmatter-only reads, the root and parent checks, `--out`, and the result (research R8a,
  FR-008, FR-009). Add the `Init` command to `crates/plumb/src/cli.rs` (data-model.md `Command.Init`: `out`,
  `depth` ≥ 1, default 2) and register the module
  in `crates/plumb/src/commands/mod.rs`.
- [ ] T016 [US1] Append the FR-001 sentence in `InvocationContext::no_corpus` in
  `crates/plumb/src/context.rs`.
- [ ] T017 [US1] Write the `onboard` skill source `crates/plumb-core/src/skills/onboard.md`
  (FR-020 onboard list, FR-021, FR-022). Add `Skill { name }` list and print to
  `crates/plumb/src/commands/skill.rs` and `cli.rs`, and add the `after_help` line.
- [ ] T018 [US1] Add `schemas/init.schema.json` and `schemas/skill.schema.json` (list and print
  shape). Regenerate `schemas/validate.schema.json` and `schemas/status.schema.json`, and update
  the schema generation test in `crates/plumb-core`.
- [ ] T019 [US1] Add the no-corpus sentence, the `init` next steps and the onboard body to the
  texts in `crates/plumb/tests/shipped_text_commands.rs`.

**Checkpoint**: US1 passes its independent test on its own; MVP.

---

## Phase 4: User Story 2 - IDs for existing files (P2)

**Goal**: one `plumb adopt` per type gives existing files frontmatter.

**Independent Test**: spec US2, on the fixture after `judgments/plumb.toml.patch`.

### Tests (first, failing)

- [ ] T020 [P] [US2] Add `tests/fixtures/agent-ready/judgments/plumb.toml.patch` (draft entries
  decided; the `type: adr` file kept as a refusal case).
- [ ] T021 [P] [US2] Write `crates/plumb/tests/cli_adopt.rs`. It covers:
  - a new block; a merge into existing frontmatter; a kept matching `type`; title from an ATX
    or setext heading or from the stem;
  - CRLF and BOM files;
  - skipped files with valid and invalid IDs; null or empty `id`, `type`, `title` filled in on
    their existing lines;
  - title escaping (quotes, backslash, a control character);
  - the refusals `adopt.type-conflict`, `adopt.collision` (after path fallback),
    `adopt.slug-empty`, `adopt.no-match` and `adopt.frontmatter`; an unknown type exits 2;
  - a non-ASCII stem falls back to the path slug;
  - slug cutting before collision checks;
  - a second run is a no-op;
  - text and JSON goldens.
- [ ] T022 [P] [US2] In `crates/plumb/tests/cli_status.rs`, add the `adopt` next step: folder
  counts, the cap at 10, and touched files after a lock.
- [ ] T023 [P] [US2] Add an adopt case to `sweep_009` in `crates/plumb/tests/determinism.rs`.

### Implementation

- [ ] T024 [US2] Write `crates/plumb-core/src/edit/adopt.rs`: selection, IDs, insertion and
  refusals (FR-011–FR-014, research R4), with data-model.md `Adopted` (`path`, `id`, `wrote`,
  `title`), `AdoptResult` (`doc_type`, `adopted`, `skipped`, `refused`) and `Refusal.kind` (the
  five values listed there). Register it in `crates/plumb-core/src/edit/mod.rs`.
- [ ] T025 [US2] Write `crates/plumb/src/commands/adopt.rs`, add `Adopt` to
  `crates/plumb/src/cli.rs` (data-model.md `Command.Adopt`: `doc_type`, `patterns` ≥ 1), and add `schemas/adopt.schema.json`.
- [ ] T026 [US2] Add `NextStepKind::Adopt` in `crates/plumb-core/src/status.rs` (FR-015, second
  half), with the same `mcp_tools.rs` and `mcp/tools.rs` additions as T013, and regenerate `schemas/status.schema.json`.
- [ ] T027 [US2] Add the adopt step (pattern rule of FR-009, instruction files first) to
  `crates/plumb-core/src/skills/onboard.md`. Add the `adopt` message to
  `shipped_text_commands.rs`.

**Checkpoint**: US1 and US2 pass independently.

---

## Phase 5: User Story 3 - Skills that cover the whole job (P3)

**Goal**: the four skills are installed in every user skill folder, checked against the
binary, and one source feeds every channel.

**Independent Test**: spec US3, with a temporary home; the FR-031 scenarios.

### Tests (first, failing)

- [ ] T028 [P] [US3] Extend `crates/plumb/tests/cli_skill.rs` with install and check. It covers:
  - writing the files in both folders;
  - `--check` with a match, a changed file, a missing file, and the version in `metadata`;
  - a foreign `SKILL.md` exits 5 with nothing written, for install and for `--check`;
  - removal of a plumb-owned skill that is no longer shipped;
  - `no-home`;
  - usage errors (`<name>` with `--install`; `--check` or `--home` without `--install`).
- [ ] T029 [P] [US3] Write `crates/plumb/tests/skills_docs.rs` (FR-026):
  - `docs/onboarding.md` equals `plumb skill onboard`;
  - the `edit` and `relate` bodies contain the repository skill's workflow, rules and
    mention-review text byte for byte;
  - the repository skill differs from 0.1.5's only by the pointer sentence.

  Update the guide and plugin goldens in `crates/plumb/tests/cli_guide.rs` and
  `cli_plugin.rs`.
- [ ] T030 [US3] Write `crates/plumb/tests/agent_ready_e2e.rs` (FR-031):
  - onboarding goes from `repo/` to `plumb lock` and `plumb plugin --check` exit 0 (SC-002),
    using `judgments/plumb.toml.patch` and `judgments/review.jsonl`;
  - the relate, edit and maintain scenarios run on the onboarded copy;
  - a final assertion compares recorded commands with the mentions in every skill body.

  Add `tests/fixtures/agent-ready/judgments/review.jsonl`.

### Implementation

- [ ] T031 [US3] Add data-model.md `Env.home` (from `HOME`, or `USERPROFILE` on Windows) in
  `crates/plumb/src/lib.rs` and `crates/plumb/src/main.rs`, and keep it in `effective_env` in
  `crates/plumb/src/context.rs`.
- [ ] T032 [US3] Add data-model.md `Host.user_skill_dir` in `crates/plumb/src/hook/hosts/mod.rs` and set it in
  `claude.rs`, `codex.rs`, `gemini.rs`, `copilot.rs`, `cursor.rs` and `test_host.rs` (`None`).
- [ ] T033 [US3] Add `install_file(name, version)` and the install plan in
  `crates/plumb-core/src/skills/mod.rs` (research R7). Add `--install`, `--check` and `--home`
  in `crates/plumb/src/commands/skill.rs` and `cli.rs` (data-model.md `Command.Skill`; FR-024,
  FR-025). Results use data-model.md `SkillResult.files` with install `action` (the six values
  listed there) and `SkillResult.check`; extend `schemas/skill.schema.json`.
- [ ] T034 [US3] Write `crates/plumb-core/src/skills/relate.md`, `edit.md` and `maintain.md`
  (FR-020). Add the pointer sentence to the onboarding section in
  `crates/plumb-core/src/guide.rs` (FR-026).
- [ ] T035 [US3] Regenerate `docs/onboarding.md` from `plumb skill onboard`. Add `plumb skill
  --install` as install step 7 in `README.md`, and a "User-level skills" section in
  `docs/hosts.md` and `docs/claude-code.md`.

**Checkpoint**: US1–US3 pass independently; SC-002, SC-003 and SC-006 hold.

---

## Phase 6: User Story 4 - MCP clients find the onboarding (P4)

**Goal**: the `skill` tool and corpus-dependent instructions (contracts/mcp.md).

**Independent Test**: spec US4.

- [ ] T036 [P] [US4] Write `crates/plumb/tests/mcp_skill.rs`. It covers:
  - `initialize` with and without `plumb.toml`;
  - `tools/list` containing `skill` both ways;
  - `skill` text equal to `plumb skill onboard`, and an invalid name;
  - a corpus tool without a corpus returns the FR-001 sentence.

  Update the existing MCP session goldens in `crates/plumb/tests/mcp.rs`.
- [ ] T037 [US4] Add the `skill` tool definition in `crates/plumb-core/src/mcp_tools.rs` and its
  handler in `crates/plumb/src/mcp/tools.rs`.
- [ ] T038 [US4] Add `NO_CORPUS_INSTRUCTIONS` and the `skill` sentence in
  `crates/plumb/src/mcp/server.rs`. Add both instruction texts and the `skill` tool description
  to `shipped_text_commands.rs`.

**Checkpoint**: US1–US4 pass independently.

---

## Phase 7: Polish

- [ ] T039 [P] Add `draft::build` bench cases in `crates/plumb-core/benches/wallclock.rs` and
  `instructions.rs`, and record the SC-005 result in `docs/benchmarks.md`.
- [ ] T040 [P] Document the `init`, `adopt` and `skill` exit codes and the `schema.draft` rule in
  `docs/exit-codes.md`.
- [ ] T041 Write the `CHANGELOG.md` entry: new commands, `schema.draft`, the no-corpus sentence,
  and the repository skill pointer (rerun `plumb plugin` or `plumb guide`, as the spec's
  clarifications say).
- [ ] T042 Run quickstart.md by hand on a fresh copy of the fixture and fix any divergence.

---

## Dependencies & Execution Order

- Setup → Foundational → US1 → US2 → US3 → US4 → Polish. Each story's checkpoint is reviewed
  before the next story starts.
- US2 needs US1 (draft schema, `skill` print). US3 needs US2, because the e2e test runs adopt.
  US4 needs only US1's skill registry, so it can run in parallel with US2 and US3 after the US1
  checkpoint.
- Within a story: tests first ([P] among themselves), then implementation in the order listed.

## Parallel Example: User Story 1

```text
T006 cli_init.rs | T007 draft-key tests | T008 no-corpus goldens | T009 cli_skill.rs | T010 sweep
```

## Implementation Strategy

MVP = Phase 1, Phase 2 and US1. Then US2, US3 and US4, each one releasable at its checkpoint.
