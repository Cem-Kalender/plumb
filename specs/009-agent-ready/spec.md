# Feature Specification: agent-ready plumb (self-setup and shipped skills)

**Feature Branch**: `009-agent-ready`

**Created**: 2026-12-01

**Status**: Draft

**Input**: Owner intent (confirmed verbatim): any agent, in any harness, with any model, in any
repository, existing or new, can use plumb fully without anyone explaining it. plumb sets
itself up: with no `plumb.toml` it drafts the starting point from the repository layout and
leads the agent through IDs, links, lock and connecting the agent; the agent supplies only
judgment, and every spot that needs judgment stays listed until it is filled in. plumb ships
schema-independent, user-level skills that cover the whole job (onboarding, relations, editing
consistently, staleness, maintenance), installed by plumb, kept in step with the binary, and
deferring to the repository's generated skill. A shell-only agent gets the same guidance from
the binary; MCP gets an onboarding tool. One embedded source feeds every channel.

## Overview

Today every command without `plumb.toml` fails with `no-corpus`, and nothing in the binary says
how to start. `plumb mcp` starts without a corpus, but its instructions assume one. The
onboarding walkthrough (`docs/onboarding.md`) exists only in the repository, so an agent that
has just the binary never sees it, and the schema, the frontmatter of every existing file and
the links are written by hand. `plumb guide` and `plumb plugin` need a schema, so their skills
arrive only after onboarding is done.

This feature adds three things, each built from plumb's own rules (Principle II) and producing
byte-identical output for identical input (Principle I):

1. **A draft schema** (`plumb init`): document types from the folders that hold markdown,
   fields from frontmatter keys already in use, the instruction files as their own type,
   dot-folders and git-ignored paths excluded. Every spot that needs the agent's judgment
   carries a `draft` entry, and `plumb validate` reports each one until it is removed.
2. **IDs for existing files** (`plumb adopt`): frontmatter written into existing files of one
   document type, derived from the file name and its first heading.
3. **Shipped skills** (`plumb skill`): four workflow skills embedded in the binary, printed on
   request, installed into the user-level skill folders of the hosts plumb knows, and offered as
   an MCP tool. The no-corpus error and the MCP instructions point to them.

Relations stay explicit (Principle V): the draft declares reference types but no edges, and
links come only from the existing `plumb mentions` review, decided by the agent.

**Users**: AI agents in any harness (primary); repository owners who install plumb; CI.

**Terms used in this spec** (in addition to 001–007's):

- **Draft entry**: a `draft = "<question>"` key in a table of `plumb.toml`; it marks a spot that
  needs the agent's judgment (FR-005).
- **Group**: the files that `plumb init` turns into one document type (FR-002).
- **Shipped skill**: one of the four workflow skills embedded in the binary (FR-020).
- **Repository skill**: the schema-specific skill `plumb guide` or `plumb plugin` generates
  (`.claude/skills/plumb/SKILL.md`, `.agents/skills/plumb/SKILL.md` or the plugin's skill).
- **User skill folder**: `<home>/<dir>`, where `<dir>` is a host's user-level skill directory
  in plumb's host registry (`.claude/skills`, `.agents/skills`) (FR-024).
- **Shipped text**: a text that plumb ships to tell an agent what to run, from the list in
  research R8 ("Texts scanned"): skills, MCP instructions and tool descriptions, the no-corpus
  sentence, and the `init`, `adopt` and `status` messages and commands (FR-030).

## Scope decisions

- **No generic-harness story.** Point 1 is met by three channels every harness has at least
  one of: the CLI (any harness with a shell), the printed skills (`plumb skill <name>`, same text
  as the installed ones), and MCP (the `skill` tool). Hooks only automate what the edit skill
  already prescribes (`plumb requirements <id or address>` before an edit, `plumb impact --changed <file>` after it,
  `plumb check` before finishing), and CI (`plumb check`, `plumb lock --check`) is the backstop.
  An agent-agnostic hook format cannot exist: every host defines its own events and payloads,
  so wiring a host plumb does not know would be a guess (Principle V spirit; 005 rejected the
  same). The onboard skill tells an agent on an unknown host to put the edit skill's rules
  into that host's instruction file (FR-022).
- **`init` and `adopt` are CLI only.** Writing the schema and every file's frontmatter needs
  the binary, and a harness that can run `plumb mcp` can run `plumb`. The MCP server offers the
  skills (FR-040), so an MCP client learns which commands to run.
- **No edge inference.** The draft holds no references; `plumb mentions --review` remains the
  only source of link suggestions.

## Clarifications

### Session 2026-12-01 (lead decisions given with the feature request)

- P1 is usable on its own: an agent in an un-onboarded repository gets from nothing to a valid
  draft and knows the next step. Later stories add adopt, the full skill set with install, and
  MCP.
- Shipped texts are tested mechanically: every `plumb <command> --flag` they mention must exist
  in the CLI, and every documented step runs end to end on a synthetic fixture.
- Fixtures are synthetic only.

### Session 2026-12-01 (clarify run 1; answered by the spec author under the owner's mandate)

- Q: How does `plumb status` choose the `adopt` command when files have no ID? → A: It does not
  guess a type. The message lists the folders with files lacking an ID (counts, byte order) and
  says to run one `plumb adopt` per type, instruction files first; the command is
  `plumb validate`. The exact commands come from `plumb init` (FR-009) and the pattern rule in
  the onboard skill.
- Q: Should `plumb init` also write the IDs in one go? → A: No. Type names and `id_prefix` are
  judgment, and IDs contain the prefix, so IDs are written by `plumb adopt` after the draft
  entries are decided (no `rename-id` churn).
- Q: Should any command install the user-level skills automatically? → A: No. plumb writes into
  the home directory only on `plumb skill --install`; the onboard skill, the README install
  steps and FR-021's per-session check tell the agent to run it.
- Q: Without a corpus, does the MCP tool list change? → A: No. The full tool list stays (plus
  `skill`); corpus tools answer with the no-corpus error, which points to `skill` (FR-001).
- Q: Which git-ignored paths become exclusions? → A: The topmost ignored directories (not
  descended into) and ignored `.md` files outside them, so a large generated folder costs one
  entry and no listing.

### Session 2026-12-01 (clarify run 2)

- Q: Does the no-corpus pointer also appear when `--root` was given and is wrong? → A: Yes, in
  every no-corpus variant. One rule; the existing text already says how to fix `--root`.
- Q: What should a skill's version check say to an agent that got the text from `plumb skill` or
  MCP? → A: The check applies only to installed copies; text from the running binary is always
  current. The rule says "if you read this from an installed skill file".
- Q: Can `plumb skill <name>` be combined with `--install`? → A: No. `<name>` conflicts with
  `--install` and `--check`, a usage error (exit 2); `--check` and `--home` require `--install`.
- Q: When does an end-to-end scenario cover a documented command (FR-031)? → A: When some
  scenario ran the same subcommand with every flag the mention names (extra flags allowed).
- Q: Which first heading gives the title in `plumb adopt`? → A: The first heading of any level
  (ATX or setext), as its plain text with inline markup removed; else the file stem.

### Session 2026-12-01 (clarify run 3; questions from an independent reviewer's scan)

- Q: What does adopt write when a selected file already has `type` or `title`? → A: Only the
  missing keys among `id`, `type`, `title`; a `type` equal to `<doc-type>` stays where it is
  (no duplicate key). A file that already has any `id` (also an invalid one) is skipped and
  listed; an invalid one keeps its `id.format` finding, fixed by hand as `validate` suggests.
  The slug is cut to `slug_max_len` before collisions are checked.
- Q: How does `init` read `--root`, and does it skip the parent check? → A: `--root` is a plain
  directory relative to the working directory (no corpus resolution). The target file
  (`--out`, else `<root>/plumb.toml`) refuses when it exists; the parents of the working
  directory are checked only when neither `--root` nor `--out` is given (FR-008). `--out` is
  relative to the working directory.
- Q: Is malformed frontmatter an input error for `init`? → A: No. As in `validate`, it is not an
  input error: the file is listed under `unparsed`, its keys are not counted, and the draft is
  written; refined by analyze: the run reports `complete: false` and exits 1 (Principle III), as
  `validate` does for the same file. `init` exits 5 for input errors (unreadable files, non-UTF-8 content or paths, a missing
  `--root`, a failed write).
- Q: Which findings does `status` count for `decide-schema` and `adopt`? → A: `decide-schema`
  counts every `schema.draft` finding that is not escalated (refined in run 5; `plumb.toml`
  always counts as touched) and comes after `fix-error`; `adopt` uses the same touched-file set as `fix-findings`.
- Q: Does sharing fragments change the repository skill of onboarded repositories? → A: Only by
  one added sentence in its onboarding section pointing to `plumb skill onboard`; workflow and
  decision rules stay byte-identical (the same constants). `plumb guide --check` and
  `plumb plugin --check` therefore report a mismatch once after the upgrade; CHANGELOG and the
  `maintain` skill say to rerun `plumb plugin` (or `plumb guide`).

### Session 2026-12-01 (clarify run 4)

- Q: How do the fixed names `instructions` and `doc` interact with folder names? → A: Both are
  reserved for the instruction files and the root group. A folder group whose slug is
  `instructions` or `doc` uses its whole-path slug from the start.
- Q: Is the no-corpus pointer one sentence everywhere? → A: Yes. One byte-identical sentence,
  including the MCP parenthetical, appended after the existing text of every variant and
  channel.
- Q: Where do user skill folders come from, given `Host` has no such field? → A: A new
  `Host.user_skill_dir: Option<&'static str>`: `.claude/skills` for Claude Code,
  `.agents/skills` for Codex, Gemini, Copilot and Cursor, `None` for the test host. Install uses
  the distinct values in byte order.

### Session 2026-12-01 (clarify run 5; second independent scan)

- Q: Which patterns does the `instructions` adopt command list? → A: Only the instruction file
  names actually found (in the fixed order `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, each as
  `'**/<name>'`); a group with 0 files gets no adopt command. FR-011 stays strict, so every
  listed command runs.
- Q: Which frontmatter keys does the draft never declare as fields? → A: Every reserved key of
  the schema language (`id`, `type`, `refs`). The `[corpus]` draft entry names the files whose
  `type` differs from their group and the files that use `refs` (plumb reads `refs` as
  references).
- Q: Does an escalated `schema.draft` finding still count? → A: It is a finding like any other:
  `plumb.toml` always counts as touched, so drafts block `check` and `lock` under the existing
  completion rules; an escalated draft entry is excluded from `decide-schema` and leads to
  `wait-on-user` with its question.
- Q: Where does the no-corpus pointer go in wrapped channels? → A: It is appended to the
  `no-corpus` error's own message with `; `, before any text a hook or MCP wrapper adds.
- Q: When is a group "cut at `--depth`", and how are kinds inferred from odd values? → A: Any
  group directory with exactly `--depth` segments uses `'<dir>/**/*.md'`. Null values are
  ignored for kinds; `date` requires every value to be a valid calendar date (the existing
  `date` check).

### Session 2026-12-01 (clarify run 6; third independent scan)

- Q: Does `[corpus]` get a `description`? → A: No; the schema language does not allow one there.
  `[corpus]` holds `include`, `exclude` and `draft`; descriptions go on document types, fields
  and reference types, which require them.
- Q: What does adopt do with an empty or null `id`, `type` or `title`? → A: An empty or null
  value counts as missing: adopt fills the value in on the key's existing line and adds no
  second key. "Has an `id`" means a non-empty value.
- Q: What if a folder group's whole-path slug is still reserved (`doc/`, `instructions/`)? →
  A: Folder groups never get a reserved name: `-2`, `-3` is appended in path order, whether or
  not a root group exists.
- Q: When does the empty-repository fallback apply? → A: Whenever no group other than
  `instructions` exists (also a repository whose only markdown is instruction files).
- Q: What does `plumb skill --install --check` return for a foreign `SKILL.md`? → A: Exit 5 with
  the same `skill-foreign` error as install, because installing would fail too.
- Minor, decided: a field whose values are all null gets kind `string`; adopt titles escape `\`
  and `"` and control characters (`\uXXXX`), other text as written; `--depth` below 1 is a usage
  error (exit 2).

### Session 2026-12-01 (clarify run 7; fourth independent scan)

- Q: What does adopt do when a file stem has an empty slug (a non-ASCII name)? → A: It is
  handled like a collision: that file uses its path slug. Only an empty or still-duplicate path
  slug refuses (`adopt.slug-empty`, `adopt.collision`); the message names each file and says to
  rename it or write its `id` by hand and rerun adopt (which skips it). The onboard skill says
  the same.
- Q: Which channel's wording does the shared mention-review fragment have in the shipped
  skills? → A: The rendering that names both the CLI command and the MCP tool (today's
  `Access::Mcp` text), because one shipped body serves CLI and MCP. The repository skill keeps
  its two variants, built from the same fragment.
- Q: Which files does the `adopt` next step count? → A: Files with `frontmatter.missing` or
  `id.missing`, and files whose `id` is an empty string; folders are each file's parent
  directory (`.` for the root).

### Session 2026-12-01 (clarify run 8; fifth independent scan: no critical ambiguities)

- Minor, decided: after all names are set, the `-2`, `-3` rule runs once more across all groups
  in path order, so a whole-path slug that equals another group's name cannot collide; the
  `onboard` skill tells an MCP client to restart the MCP server after `plumb init` (its
  instructions are fixed at `initialize`).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - From nothing to a valid draft (Priority: P1)

An agent works in a repository with markdown files and no `plumb.toml`. It runs any plumb
command and gets `no-corpus`, whose message names `plumb skill onboard` and `plumb init`.
`plumb skill onboard` prints the onboarding workflow. `plumb init` writes a draft `plumb.toml`
that parses. `plumb validate` then lists every draft entry (`schema.draft`) and every file
without an ID, and `plumb status` names the next step.

**Why this priority**: without it the agent cannot start, and every later step needs a schema.

**Independent Test**: on a synthetic repository (folders with markdown, frontmatter from
another tool, instruction files, a dot-folder, a git-ignored build folder), run any command,
then `plumb skill onboard`, `plumb init`, `plumb validate`, `plumb status`, and compare each
output with a golden file.

**Acceptance Scenarios**:

1. **Given** no `plumb.toml` in the working directory or its parents, **When** `plumb validate`
   runs, **Then** it exits 3 with `no-corpus`, and the message names `plumb skill onboard` and
   `plumb init`.
2. **Given** the same repository, **When** `plumb init` runs, **Then** `plumb.toml` is written
   with one document type per group, `instructions` for the instruction files, fields from the
   frontmatter keys in use, `requires` (hard) and `see-also` (soft), and exclusions for
   dot-folders and git-ignored paths; it exits 0 and `plumb validate` does not exit 3.
3. **Given** the draft, **When** `plumb validate` runs, **Then** each `draft` entry is one
   `schema.draft` finding (path `plumb.toml`, line of the key, the table as value, the question
   as message), together with `frontmatter.missing` or `id.missing` for files without an ID.
4. **Given** the draft, **When** `plumb status` runs, **Then** the next step is `decide-schema`
   with the number of open draft entries and the command `plumb validate`.
5. **Given** only a `draft` line removed, **When** `plumb validate`
   runs, **Then** that finding is gone; the other findings are unchanged except the lines of
   draft keys below the removed line, and the `decide-schema` count drops by one.
6. **Given** `plumb.toml` exists in the working directory or a parent, **When** `plumb init`
   runs without `--root` or `--out`, **Then** it exits 1 (`init-exists`) naming that file, and writes
   nothing.

---

### User Story 2 - IDs for existing files (Priority: P2)

With the schema decided, the agent gives every existing file frontmatter in one command per
document type, instead of a script or hand edits.

**Why this priority**: the step with the most mechanical work; P1 already shows the work list.

**Independent Test**: on the P1 fixture with the draft entries resolved, run the `plumb adopt`
commands that `plumb init` listed until `plumb status` no longer says `adopt`, then
`plumb validate`; compare the changed files and outputs with golden files.

**Acceptance Scenarios**:

1. **Given** files without an ID under `docs/decisions/`, **When** `plumb adopt decisions
   'docs/decisions/**/*.md'` (the command `plumb init` listed) runs, **Then** each gets `id`, `type` and `title` at the top of its
   frontmatter (a new block when it had none); every other byte is unchanged.
2. **Given** two files whose derived IDs collide, **When** adopt runs, **Then** both get the
   path-derived ID (FR-012); if those collide as well, nothing is written and the collision is
   reported (exit 1).
3. **Given** a file whose frontmatter has `type` with another value, **When** adopt selects it,
   **Then** nothing is written and the file is reported (`adopt.type-conflict`, exit 1).
4. **Given** files without an ID and no draft entries, **When** `plumb status` runs, **Then** the
   next step is `adopt`, listing the folders with counts (FR-015).
5. **Given** the same input twice, **When** adopt runs on fresh copies, **Then** the results
   are byte-identical; a second run on the adopted corpus changes nothing.

---

### User Story 3 - Skills that cover the whole job, installed by plumb (Priority: P3)

`plumb skill --install` writes the four shipped skills into every user skill folder, so every
session in every repository has them before any setup. They cover onboarding, relations,
editing and maintenance; they defer to the repository skill; and they report when the binary
has moved on.

**Why this priority**: P1 already prints the onboarding skill; install and the other skills
make the guidance permanent and complete.

**Independent Test**: with a temporary home, run `plumb skill --install`, check the files, run
`plumb skill --install --check` (exit 0), change one file (exit 1), install again (exit 0);
run the end-to-end scenarios of FR-031.

**Acceptance Scenarios**:

1. **Given** an empty home, **When** `plumb skill --install --home <h>` runs, **Then**
   `<h>/.claude/skills/plumb-<name>/SKILL.md` and `<h>/.agents/skills/plumb-<name>/SKILL.md`
   exist for each shipped skill, with `name`, `description` and plumb's `metadata`.
2. **Given** installed skills from another plumb version, **When**
   `plumb skill --install --check` runs, **Then** it exits 1 and lists every differing file.
3. **Given** a `SKILL.md` at a target path that plumb did not write, **When** install runs,
   **Then** nothing is written and it exits 5 naming the file.
4. **Given** a shipped skill, **When** `plumb skill <name>` runs, **Then** stdout is the skill's
   body, identical to the body of the installed `SKILL.md`.
5. **Given** the onboarding skill, **When** `docs/onboarding.md` is compared with
   `plumb skill onboard`, **Then** they are equal.

---

### User Story 4 - MCP clients find the onboarding (Priority: P4)

An MCP client starts `plumb mcp` in a repository without `plumb.toml`. The initialize
instructions say the repository is not set up and point to the `skill` tool, which returns
the same text as `plumb skill`.

**Why this priority**: MCP-only discovery; the CLI channel of P1 already works in every shell.

**Independent Test**: an MCP session (JSON lines in, JSON lines out) in a directory without and
with `plumb.toml`; compare responses with golden files.

**Acceptance Scenarios**:

1. **Given** no `plumb.toml`, **When** the client sends `initialize`, **Then** `instructions`
   is the no-corpus text naming the `skill` tool and `plumb init`.
2. **Given** a corpus, **When** the client sends `initialize`, **Then** `instructions` is
   today's text plus one sentence naming the `skill` tool.
3. **Given** any directory, **When** the client calls `skill` with `{"name": "onboard"}`,
   **Then** the result's body equals `plumb skill onboard`.
4. **Given** no `plumb.toml`, **When** the client calls a corpus tool, **Then** the error is the
   no-corpus message, including the pointer of FR-001.

### Edge Cases

- No group besides `instructions` (a new repository, or one with only instruction files): the
  draft has `instructions` and one `doc` type with
  `dir = "docs"` and a draft entry asking which kinds of documents the repository will hold.
- Markdown only in git-ignored or dot-folders: as with no markdown; the exclusions are listed.
- A file whose frontmatter cannot be parsed: `plumb init` writes the draft, lists the file under
  `unparsed`, reports `complete: false` and exits 1. Its keys are not counted, and
  `plumb validate` reports it as today. After fixing the file, the agent adds its keys to the
  draft by hand, or deletes `plumb.toml` and reruns `plumb init`. An
  unreadable or non-UTF-8 file makes `init` exit 5 (draft written, `complete: false`).
- A frontmatter key with mixed value kinds across a group: kind `string` with a draft entry on
  the field that names the kinds found.
- Frontmatter keys reserved by plumb (`id`, `type`, `refs`) already in use by another tool: never
  declared as fields; the corpus draft entry names the files whose `type` differs from their
  group (`plumb adopt` refuses those, US2-3), the files that use `refs`, and the files that
  already have an `id` from another tool (adopt skips them; one without the type's prefix is an
  `id.format` finding to fix by hand or with `plumb rename-id`).
- Two groups would get the same type name: FR-003's collision rule.
- A symbolic link: not followed, listed in the result (`skipped`) and excluded (FR-006). Only
  links that could put markdown in scope count: a link to a directory, or a link whose name ends
  in `.md`; any other link is never a corpus file and is not listed (decided while building US1).
- A folder name that `dir` cannot hold (`:` or `\`), or one with glob metacharacters or `'`:
  FR-003 and FR-009 handle these.
- `plumb adopt` with a pattern that matches no corpus file: exit 1 (`adopt.no-match`).
- `plumb adopt` on a file that already has an ID: skipped and listed; not an error.
- `plumb skill --install` with no home (no `--home`, no `HOME`/`USERPROFILE`): exit 5
  (`no-home`).
- A shipped skill removed in a later version: install deletes its plumb-written `SKILL.md`, then
  the folder if it is empty; other files stay.

## Requirements *(mandatory)*

### Functional Requirements

**Draft schema (US1; the adopt commands of FR-009 and the `plumb adopt` wording arrive with US2)**

- **FR-001** (exact bytes: contracts/cli.md): Every `no-corpus` error message (every variant, every command, hook and MCP tool)
  MUST end with one byte-identical sentence, appended to the error's own message with `; ` (before
  any text a hook or MCP wrapper adds): to set plumb up here, run `plumb skill onboard` for the
  steps and `plumb init` for a draft schema (MCP: the `skill` tool).
- **FR-002** (a `--root` that does not exist is exit 5, `input`): `plumb init [--root <dir>] [--out <path>] [--depth <n>]` MUST draft `plumb.toml` for the
  directory `--root` names (a plain directory relative to the working directory, without corpus
  resolution), or else the working directory. It lists files without following
  symbolic links. A path is excluded when any segment starts with `.` or a `.gitignore` file
  inside the root ignores it (gitignore semantics; global git configuration is not read); dot
  paths are excluded before the gitignore check, so they are not listed again, and an ignored
  directory is not descended into. The
  instruction files (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, any directory) form the group
  `instructions`. A file that holds only plumb's managed block (006 FR-006, the predicate
  `validate` uses; for example `AGENTS.md` written by `plumb plugin --host all`) is not a
  document: it is in no group, counted nowhere and named by no adopt pattern (decided while
  building US2). Every other `.md` file belongs to the group named by its directory cut to its
  first `--depth` segments (default 2; files in the root form the group `.`).
- **FR-003**: Each group becomes `[doc_types.<name>]`. The name is the slug (`hints::slugify`) of
  the group directory's last segment, `doc` for the root; `doc` and `instructions` are reserved,
  so a folder group whose slug is one of them uses its whole-path slug, and gets `-2`, `-3` in
  path order if that is still reserved. When names collide, every colliding
  group uses the slug of its whole directory path. A name that still collides (with any group's
  final name) gets `-2`, `-3` in path order; an empty slug becomes `group`. A directory that
  `dir` cannot hold (a `:` or `\` in its path) is not a group: it is excluded (FR-006), and the
  `[corpus]` draft entry names it. `id_prefix` equals the name. `dir` is the group directory. `instructions` is
  always declared, with `dir = "."`.
- **FR-004**: Each type MUST declare `title` (string, required) and one field per other
  frontmatter key used in its files, except the reserved keys (`id`, `type`, `refs`). Null values
  are ignored for the kind, but a key with a null value counts as found for FR-005's counts. The
  kind is `date` when every value is a valid `YYYY-MM-DD` date, `string-list` when every value is a list of strings, `string` when
  every value is a scalar (a date counts as a scalar) or every value is null, and otherwise
  `string`, with the kinds found added to the field's draft question (contracts/draft-toml.md).
  Inferred fields are optional (`required = false`).
- **FR-005**: The draft MUST give every document type, field and reference type a factual
  `description`, so the schema parses (`[corpus]` has none). The exact texts are in
  contracts/draft-toml.md.
  These tables also get a `draft` entry (and `[corpus]` one, FR-006, whose question
  ends with the file lists of contracts/draft-toml.md):
  each document type (meaning, keep, merge or exclude), each inferred field (meaning), and the two
  reference types (meaning; hard only if a change to the target may require changing the
  source). `[ref_types.requires]` is `hard`, `[ref_types.see-also]` is `soft`. The draft
  declares no constraints, terms, mentions or numberings.
- **FR-006**: `[corpus]` MUST hold `draft` and `include = ["**/*.md"]` and `exclude` = `"**/.*/**"`, `"**/.*"`,
  then in byte order: each topmost git-ignored directory and each directory FR-003 cannot hold
  as `<dir>/**`, each skipped symbolic link to a directory as `<path>/**`, and each git-ignored
  `.md` file outside them and each skipped symbolic link to a file as its path. Every entry gets
  FR-009's glob escaping (not its shell quoting), so the draft parses and nothing below a
  skipped symlink is in scope for `validate` or `adopt`.
- **FR-007**: The schema language MUST accept `draft` (a string that is not empty after trimming) in `[corpus]`,
  `[doc_types.<t>]`, `[doc_types.<t>.fields.<f>]` and `[ref_types.<r>]`. `plumb validate` MUST
  report each one as finding `schema.draft`: path `plumb.toml`, the key's line, value the table
  key (`doc_types.decisions`), and the question as message. `plumb.toml` always counts as touched,
  so these findings block `plumb lock` and `plumb check` under the existing completion rules
  (an escalated one waits on the user like any escalated finding). Nothing else reads `draft`.
- **FR-008**: `plumb init` MUST refuse (exit 1, `init-exists`, nothing written) when the target
  file (`--out`, relative to the working directory, or `<root>/plumb.toml`) exists, or, when
  neither `--root` nor `--out` is given, when a parent of the working directory has
  `plumb.toml`; the parent case names that file and says `--root` makes nesting explicit.
  `--out -` writes the draft to stdout and never refuses.
- **FR-009**: The `init` result MUST list the path written, the groups (type, directory, file
  count, adopt command), the exclusions, the number of draft entries, the skipped and `unparsed`
  paths and the
  next steps: `plumb validate`, `plumb status`, then `plumb skill onboard`. Groups are listed
  `instructions` first, then by type name in byte order. The adopt command of a group is
  `plumb adopt <type> <pattern>...`: for `instructions` (listed first), `'**/<name>'` for each
  instruction file name found among the files of the `instructions` group (a skipped symlink or
  an excluded file is not found), in the order `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`; `'*.md'` for
  the root; `'<dir>/**/*.md'` for a group directory with exactly `--depth` segments; otherwise
  `'<dir>/*.md'`. Glob escaping: each glob metacharacter (`*?[]{}\`) in `<dir>` is
  written as a one-character class (`[*]`, `[\\]`, …). Shell quoting: a `'` is written as `'\''`, so each pattern matches exactly its group. A group with 0 files has no
  adopt command. These patterns never overlap except with instruction
  files, which FR-011 protects. With `--format json` it uses the standard
  envelope and a new JSON schema `schemas/init.schema.json`.
- **FR-010**: The draft MUST be byte-identical for identical files and arguments, whatever the
  listing order, and stable in layout. Tables come in byte order of their names, fields in byte
  order, and each table's description comes before its draft.

**Adopt (US2; FR-015's `decide-schema` arrives with US1)**

- **FR-011**: `plumb adopt <doc-type> <pattern>...` MUST select the corpus files (in `[corpus]`
  scope) that match any pattern (glob syntax of `[corpus]`, corpus-relative) and have no `id`.
  An instruction file is selected only by a pattern whose last segment is its literal file name
  (so `'*.md'` never gives `CLAUDE.md` a folder type; it is listed as skipped with reason
  `instruction-file`). Adopt runs whether or not draft entries are open. A pattern that
  matches no corpus file is `adopt.no-match` (exit 1, nothing written; the refusal's `path` is
  the pattern). A file that holds only plumb's managed block (006 FR-006) is never selected:
  it is listed as skipped with reason `plumb-owned` (checked first; decided while building
  US2). Files that
  already have a non-empty `id` (valid or not) are listed as skipped with it (`has-id`, checked
  before the instruction-file rule). A null or empty
  `id`, `type` or `title` counts as missing (FR-013 fills it in on its existing line).
- **FR-012**: The ID MUST be `<id_prefix>-<slug>`, where slug is the file stem made into a slug
  and cut to `[id] slug_max_len` by `plumb new`'s rule (`edit::new::slug`: at the last hyphen
  that fits, at the limit when there is none), before any collision check.
  When the stem slug is empty, or the ID collides with an existing ID or another selected file's
  ID, every file involved uses the slug of its corpus-relative path without extension, cut the
  same way. An empty path slug is `adopt.slug-empty`, a still-duplicate ID `adopt.collision`
  (exit 1, nothing written); the message names each file and says to rename it, or to write its
  `id` by hand and rerun adopt.
- **FR-013**: For each file, adopt MUST write the missing keys (FR-011) among `id`, `type` and
  `title` (`title` only when the type declares it). Absent keys are inserted, in that order, as
  the first lines of the frontmatter, creating the block when there is none; a null or empty key
  gets its value on its existing line (a trailing comment on that line stays); a present `type` equal to `<doc-type>` stays where it
  is. `title` is the plain text of the first heading of any level (ATX or
  setext, inline markup removed), else the file stem, as a double-quoted YAML string (`\`, `"` and control characters escaped,
  the rest as written). All other bytes and the file's line endings stay unchanged.
- **FR-014**: Adopt MUST be all or nothing. The commands of FR-009, the skills and the
  messages use POSIX shell quoting. A file whose `type` differs from `<doc-type>` is
  `adopt.type-conflict`, a file with malformed frontmatter `adopt.frontmatter`; an unknown
  doc type is refused with `new`'s code, message and suggestion (`type.unknown` with the closest
  declared type), in adopt's own refusal shape (data-model.md);
  each refusal exits 1 and writes nothing. The result lists each file with its ID
  (JSON: `schemas/adopt.schema.json`).
- **FR-015**: `plumb status` MUST gain two next-step kinds after `fix-error` and before
  `fix-findings`. `decide-schema` applies when any `schema.draft` finding that is not escalated
  exists: the message gives their number, the command is
  `plumb validate`. Otherwise `adopt` applies when any file has a `frontmatter.missing` or
  `id.missing` finding or an empty-string `id` (its `id.format` finding with an empty value;
  decided while building US2): the message gives the number of files and lists
  their parent directories (`.` for the root) with counts in
  byte order (at most 10, then "and N more"), and says to run one `plumb adopt` per document type,
  instruction files first; it counts the findings `fix-findings` would count (touched files after
  a lock). The command is `plumb validate`. Existing kinds and their order are unchanged, so an
  escalated draft entry leads to `wait-on-user` only when no `adopt`, `fix-findings` or `review`
  step applies.

**Shipped skills (US1: `onboard`, FR-027; US3: `relate`, `edit`, `maintain`, install, FR-022,
FR-026)**

- **FR-020**: The binary MUST embed four skills, named `onboard`, `relate`, `edit` and
  `maintain`, installed as `plumb-<name>`. Each has a description that says when to use it.
  - `onboard`: survey, `plumb init` (and what to do after its exit 1 or 5: fix the files, then
    edit the draft or delete it and rerun), `plumb status` for the next step at any point,
    deciding the draft entries (`id_prefix` before any adopt), the optional schema parts with
    their syntax deferred to the repository skill (registers as `[numberings]`, sub-projects
    as `[mentions] path_roots`, `[terms]`), keeping `.claude/**` and `.agents/**` excluded
    (`plumb plugin` refuses with `plugin-in-corpus`), `plumb adopt` (from US2) with init's
    patterns and the decided type names (skip excluded groups, use the surviving type for merged
    ones, and rebuild a pattern by FR-009's rule when unsure), `plumb validate` until clean, the mentions review, `plumb lock`, restarting an MCP server started before `plumb init`, connecting the agent with
    `plumb plugin`
    (and FR-022), CI, `plumb skill --install`.
  - `relate`: `plumb mentions` (single and `--review`/`--apply`), `plumb link`, `plumb notlink`,
    markers, hard versus soft, `plumb ref-profile`, `plumb coverage`.
  - `edit`: start of session with `plumb status`; `plumb requirements <id or address>` before an
    edit, `plumb impact --changed <file>` after it; stale pairs through update, `plumb ack` or
    `plumb escalate`; `plumb check` before finishing; the decision rules.
  - `maintain`: schema changes (`plumb validate`, `plumb guide`, `plumb plugin --check`),
    `plumb rename-id`, re-lock, upgrading plumb (re-install skills, `plumb plugin` again,
    re-copy `plumb skill edit` wherever FR-022 pasted it), CI, `plumb view`.
  - Decided while building US3: the connect step names `plumb plugin --project` (plain
    `plumb plugin` writes only the plugin folder, which Claude Code does not load by itself;
    docs/claude-code.md), and `edit` also covers `plumb mentions --touched` after an edit, a
    move and a deletion; `maintain` also covers catching staleness (`plumb status`,
    `plumb stale`, `plumb stale --baseline <lock file>` in CI), the union-merge repair
    (`--normalize`) and the cleanups (`--prune`). FR-031 also checks the skill descriptions.
  - Decided in the US3 review: the optional schema parts are not deferred to the repository
    skill, which describes them only once a schema uses them. `relate` has a section "Make
    plumb find more relations" with minimal TOML for `[mentions]` (`addresses`, `names`,
    `terms`, `path_roots`), `[terms]` and `[numberings.<name>]`, and `onboard` points to it.
    Every TOML snippet in a shipped body is parsed with the schema parser (`skills_docs.rs`),
    and the e2e relate scenario uses them to surface name, term, key and path mentions.
    `onboard`'s CI step points to `maintain`'s CI list.
- **FR-021** (second rule from US3): Each skill body MUST begin, after its title, with two rules. First, the repository skill, when one
  exists (or `plumb guide --out <file outside the repository>` succeeds), is the authority on
  types, fields, reference types and syntax; the shipped skill covers the workflow. Second, if read from an installed
  skill file, run `plumb skill --install --check` once per session; on exit 1, run
  `plumb skill --install` and reread the skill. Bodies hold no version number and no repository-specific name.
- **FR-022**: `onboard` MUST cover connecting a host that `plumb plugin --host` does not list:
  copy the output of `plumb skill edit` into that host's instruction file, and rely on CI.
- **FR-023**: `plumb skill` without a name MUST list the skills (name, description); with
  `<name>` it prints that body. An unknown name, or `<name>` together with `--install`, is a usage
  error (exit 2); `--check` and `--home` require `--install`. JSON:
  `schemas/skill.schema.json`.
- **FR-024** (`--home` is relative to the working directory): `plumb skill --install [--home <dir>] [--check]` MUST write
  `<home>/<dir>/plumb-<name>/SKILL.md` for every shipped skill and every user skill folder.
  `<dir>` is each distinct `user_skill_dir` of the host registry (a new field, see
  Clarifications), in byte order, so a new host adds its folder with no other change. The file holds frontmatter (`name: plumb-<name>`, `description`,
  `metadata: {generator: plumb, plumb-version: <version>}`) and then the body. `--home` defaults
  to `HOME` on Unix and `USERPROFILE` on Windows. The command writes nothing outside these folders.
- **FR-025**: Install MUST plan every refusal before any write (all or nothing for refusals). A target `SKILL.md` without plumb's `metadata`
  exits 5 (`skill-foreign`) and nothing is written (a write error midway is exit 5 too, and
  rerunning install repairs it); `--check` exits 5 for it too. Plumb-written `SKILL.md` files of skills no longer
  shipped are removed, then their folder if it is empty (other files stay). `--check` writes nothing and exits 1 when any file is missing, differs
  or would be removed, listing them.
- **FR-026**: There MUST be one source per passage. The repository skill's workflow and decision
  rules sections and its mention-review steps are the same embedded fragments as in the `edit`
  and `relate` bodies (the shipped bodies use the wording that names both the CLI command and
  the MCP tool); its onboarding section gains one sentence pointing to
  `plumb skill onboard` and otherwise stays byte-identical. `docs/onboarding.md` equals `plumb skill onboard` (tested).
- **FR-027**: `plumb --help` MUST name `plumb skill` as the starting point for agents.

**Shipped-text checks (FR-030 from the foundation on; FR-031 from US3 on. Through US2 only the
init-to-status path and the adopt chain run end to end.)**

- **FR-030**: A test MUST extract every command mention from every shipped text: a code span or
  code block line that starts with `plumb ` (with a space), with its subcommand path and `--flags`. Each one is
  checked against the clap definition: the subcommand exists, and each flag is a flag of that
  subcommand or a global flag, and, when the mention has anything after the subcommand path,
  every positional clap requires is present (as a value or a `<placeholder>`); a bare
  `plumb <command>` is a reference to the command and is checked for existence only. A mention
  of root flags only (`plumb --version`) is checked against the root command. Shipped texts include `docs/onboarding.md`, `README.md` and the repository
  skill generated for every fixture schema that parses. Any mismatch fails the test, which names the text and
  the mention.
- **FR-031**: A test MUST run every step of every shipped skill end to end on a synthetic
  fixture repository. Onboarding goes from no `plumb.toml` to a lock and `plumb plugin --check`
  exit 0. Relate, edit and maintain each get a scenario. The test fails when a command mentioned in a shipped
  skill was not run by any scenario with the same subcommand and at least the flags it names.

**MCP (FR-040 with US1, because FR-001 names the tool; FR-041 in US4)**

- **FR-040**: `plumb mcp` MUST list a `skill` tool at all times. Its argument is `name` (enum of
  the shipped skills in the registry). Its result follows 002's tool-result shape, and
  `structuredContent.result.body` equals the output of `plumb skill <name>` (contracts/mcp.md).
- **FR-041**: When the root resolves to no corpus at `initialize`, `instructions` MUST be a
  fixed text (contracts/mcp.md): no `plumb.toml` at the resolved corpus root (project directory
  or `--root`), call `skill` with `onboard`, set up with
  `plumb init`. Otherwise the existing text gains one sentence naming the `skill` tool.

**Cross-cutting**

- **FR-050**: Every new command and finding MUST follow the existing contracts. That means JSON
  envelopes with format versions, exit codes added to `docs/exit-codes.md`, and goldens for text
  and JSON output.
- **FR-051**: `plumb init` and `plumb adopt` MUST read only the files below the root and their
  arguments (plus FR-008's existence check, and for `adopt` the usual `plumb.toml` discovery, in parent
  directories). `plumb skill --install` uses `HOME` or `USERPROFILE` only when `--home` is absent
  (Principle I: an explicit, overridable input).

### Key Entities

- **Draft entry**: table key, line, question (FR-007).
- **Group**: directory, type name, files, frontmatter keys with kinds (FR-002 to FR-004).
- **Shipped skill**: name, description, body built from fragments (FR-020, FR-026).
- **User skill folder**: home plus a host-registry skill directory (FR-024).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the synthetic fixture, a scripted agent reaches a schema that parses and a
  named next step. It uses only commands named in plumb's own output, starting from one failing
  command: at most 4 commands (`validate`, `skill onboard`, `init`, `status`).
- **SC-002**: The full onboarding scenario (FR-031) ends with `plumb check`, `plumb lock`,
  `plumb lock --check` and `plumb plugin --check` exiting 0. Its only inputs from outside plumb
  are the scripted judgments: draft-entry edits, the frontmatter fixes the draft entries ask for
  (a foreign `type` key), and review decisions.
- **SC-003**: 100% of the command mentions in the shipped texts of research R8 pass FR-030, and 100% of the
  command mentions in shipped skills are covered by FR-031.
- **SC-004**: `plumb init` and `plumb adopt` output and written files are byte-identical across
  runs with shuffled listing order (the determinism sweep).
- **SC-005**: `plumb init` on the 2,000-file generated corpus finishes in under 2 seconds on the
  reference laptop (Principle VI target).
- **SC-006**: After a version change, `plumb skill --install --check` exits 1. After
  `plumb skill --install`, it exits 0.

## Assumptions

- Partly unverified (documented per host in `docs/hosts.md` "User-level skills", as 005 states
  gaps): hosts read user-level
  skills from `~/.claude/skills` (Claude Code) and `~/.agents/skills`
  (hosts that read `.agents/skills`). Files that differ only in folder are harmless.
- Skill frontmatter `metadata` is a string map (Agent Skills format), so hosts ignore it.
- Release archives ship the binary only. The README install steps gain `plumb skill --install`.
  plumb cannot run code at install time.
- Gitignore parsing adds one dependency (the `ignore` crate's gitignore matcher; reason in
  research R1).

### Non-goals

- Inferring references, constraints, terms, mentions configuration or numberings in the draft.
- MCP tools for `init` or `adopt`; hook wiring for hosts outside the host registry.
- Changing what `status` says before the first lock about mentions (003 decision kept).
