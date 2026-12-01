# Data model: agent-ready plumb

Behavior is defined in [spec.md](spec.md); this file names the types and fields only.

## Core (`plumb-core`)

| Type | Fields | Spec |
|------|--------|------|
| `schema::DraftEntry` | `table: String` (dotted key, e.g. `doc_types.decisions`), `line: u32`, `question: String` | FR-007 |
| `Schema.drafts` | `Vec<DraftEntry>`, in line order | FR-007 |
| `RuleCode::SchemaDraft` | `schema.draft` (appended) | FR-007 |
| `draft::FileFacts` (input) | `path: RelPath`, `keys: BTreeMap<String, ValueKind>` (the kind of the value in this file), `type_value: Option<String>`, `instruction_file: bool`, `has_id: bool` (a non-empty `id`) | FR-002, FR-004 |
| `draft::ValueKind` | `Date`, `StringList`, `Scalar`, `Null`, `Other` | FR-004 |
| `draft::Input` | `files: Vec<FileFacts>`, `ignored: Vec<Ignored>`, `skipped: Vec<Ignored>` (symlinks; `dir` set for a link to a directory), `unparsed: Vec<RelPath>` (malformed frontmatter), `depth: usize` | FR-002, FR-006 |
| `draft::Ignored` | `path: String`, `dir: bool` | FR-006 |
| `draft::Group` | `type_name: String`, `dir: String` (`.` for the root), `files: usize`, `cut: bool` (FR-009), `adopt: Option<String>` (command; `None` for 0 files; filled from US2 on) | FR-002, FR-003, FR-009 |
| `draft::InitResult` (JSON `result`) | `path: String` (`-` for stdout), `groups: Vec<Group>`, `excluded: Vec<String>`, `drafts: usize`, `skipped: Vec<String>`, `unparsed: Vec<String>`, `next: Vec<String>`, `text: Option<String>` (draft, only with `--out -`), `refused: Option<{kind: "init-exists", path, message}>` (exit 1; nothing written) | FR-009 |
| `edit::adopt::Adopted` | `path`, `id`, `wrote: Vec<String>` (keys written, FR-013), `title: Option<String>` | FR-013 |
| `edit::adopt::AdoptResult` (JSON `result`) | `doc_type`, `adopted: Vec<Adopted>`, `skipped: Vec<{path, reason, id: Option<String>}>` (`reason`: `plumb-owned` (only plumb's managed block, 006 FR-006), `has-id` with the `id` (`null` for a list or mapping), or `instruction-file`; FR-011), `refused: Vec<Refusal>` | FR-011–FR-014 |
| `edit::adopt::Refusal` | `path` (the pattern for `adopt.no-match`; the doc type for `type.unknown`), `kind` (`adopt.no-match`, `adopt.collision`, `adopt.slug-empty`, `adopt.type-conflict`, `adopt.frontmatter`, `type.unknown`), `message`, `suggestion: Option<String>` (`type.unknown` only, the closest declared type) | FR-011–FR-014 |
| `status::NextStepKind` | gains `DecideSchema`, `Adopt` (serialized `decide-schema`, `adopt`), ordered after `FixError`, before `FixFindings` | FR-015 |
| `skills::Skill` | `name: &'static str` (`onboard` …), `description: &'static str`, `source: &'static str` | FR-020 |
| `skills::SkillResult` (JSON `result`) | every member is `Option`, and only the current mode's members are non-null. List: `skills: Vec<{name, description}>`; one: `name`, `body`; install: `files: Vec<{path, action}>` (`path` relative to the home, e.g. `.agents/skills/plumb-edit/SKILL.md`; folders in byte order, then paths in byte order; removal candidates are sorted before use, so enumeration order cannot matter), `check: Option<CheckStatus>` (`guide::CheckStatus`: `"match"`/`"mismatch"`; `null` when writing) | FR-023–FR-025 |
| install `action` (`skills::InstallAction`, in `skills::InstallFile {path, action}`) | `written`, `unchanged` (install and check), `removed`, `differs` (check), `missing` (check), `remove` (check) | FR-025 |
| `skills::InstallPlan` | `files`, `writes` (path, text), `foreign` (paths, byte order); built by `skills::plan_install(folders, found, version, check)` from `skills::Found` (`File(text)` or `Other`) | FR-025, R7 |

Optional members that are absent serialize as `null`; they are never omitted.

## CLI (`plumb`)

| Type | Change | Spec |
|------|--------|------|
| `cli::Command` | `Init { out: Option<String>, depth: usize = 2 (≥ 1) }`, `Adopt { doc_type: String, patterns: Vec<String> (≥1) }`, `Skill { name: Option<String>, install: bool, check: bool, home: Option<PathBuf> }` | FR-002, FR-011, FR-023 |
| `Env` | `home: Option<PathBuf>` (from `HOME`/`USERPROFILE` in `main.rs`); the `Env { … }` literals in `crates/plumb/tests` gain `home: None` | FR-024, FR-051 |
| `hook::hosts::Host` | `user_skill_dir: Option<&'static str>` | FR-024 |
| `context::InvocationContext::no_corpus` | appends the FR-001 sentence (`NO_CORPUS_SETUP`) | FR-001 |
| `mcp::server` | `NO_CORPUS_INSTRUCTIONS`; `INSTRUCTIONS` gains the `skill` sentence | FR-041 |
| `mcp_tools` | `skill` tool definition (`name`: enum of skill names) | FR-040 |

## Files

| File | Written by | Owner check |
|------|-----------|-------------|
| `<root>/plumb.toml` (or `--out`) | `plumb init` | refuses when it exists (FR-008) |
| corpus files (frontmatter only) | `plumb adopt` | all or nothing (FR-014) |
| `<home>/<user_skill_dir>/plumb-<name>/SKILL.md` | `plumb skill --install` | `metadata.generator: plumb` (FR-025) |
| `docs/onboarding.md` | generated, checked by test | equals `plumb skill onboard` (FR-026) |
