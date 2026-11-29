# Feature Specification: onboarding an existing knowledge base (instruction files, path mentions, bulk review, numbering, entries)

**Feature Branch**: `006-corpus-onboarding`

**Created**: 2026-11-29

**Status**: Draft

**Input**: User description: "Feature 006: make plumb practical to apply to an existing knowledge
base" — the product owner approved six items, and no others: (1) agent instruction files in the
corpus, with plumb's managed block owned by plumb; (2) file paths in inline code and markdown link
targets count as mention evidence; (3) undefined cited IDs, through a numbering pattern declared
in the schema; (4) less name noise: scoped names, defined case handling, and a recorded "not a
link" decision; (5) addressing a single entry inside a large document (lowest priority, built
last); (6) bulk review of mention suggestions in one command, every link still explicitly
approved.

## Overview

Specs 001–005 are built and released as 0.1.1. plumb works well on a knowledge base that was
written for it. A test that applied plumb to an **existing** knowledge base (a real-world corpus
of about 600 markdown files with decision registers, a glossary and agent instruction files)
showed where adoption breaks down. All evidence is restated here generically; the corpus itself
is confidential and none of its content appears in this spec or its fixtures.

1. **Setup cost.** Declaring the corpus's relations took about 1,250 separate `plumb link` calls,
   each after a `plumb mentions` suggestion had been reviewed one by one.
2. **Instruction files are hubs, and plumb cannot see their links.** Agent instruction files
   (`CLAUDE.md`, `AGENTS.md`, …) point to most other documents, almost always as a file path in
   inline code (`` `docs/decisions.md` ``). `plumb mentions` skips code by design (003/FR-003), so
   it found 2 of about 30 links from those files. The corpus held about 1,000 backticked file
   references and about 110 markdown link targets that are not used as evidence today. Since 0.1.1
   the example schema even excludes instruction files from the corpus, because `plumb plugin`
   writes a managed block into `AGENTS.md` and `GEMINI.md` and refuses to write generated files
   inside the corpus (005, `plugin-in-corpus`).
3. **Name noise.** Names (003/FR-001a) are corpus-wide and case-sensitive. A name such as a
   common file name matches in every document; a numbering scheme reused by two registers (an
   entry `B1` in each, meaning different things) can only be dropped as ambiguous or matched
   everywhere; and a reviewed false suggestion cannot be dismissed except by a mention marker in
   the text, so about 300 false suggestions stayed listed for good.
4. **Decisions live inside large registers.** Decisions were rows or list entries in register
   files (the largest was 8,668 lines). plumb can address a whole file or a heading section only,
   so `plumb requirements` returned the whole register where one decision was meant, and any edit
   anywhere in a register made every dependent of it stale.
5. **Undefined citations are invisible.** Text that cites an ID following a register's numbering
   (for example `ADR-100` while the register stops at `ADR-99`) names nothing, and plumb says
   nothing about it.

**Users**: AI coding agents onboarding or maintaining a knowledge base (primary); schema authors
(often agents); human reviewers reading diffs; CI.

**Terms used in this spec** (in addition to 001–005's):

- **Instruction file**: an agent host's instruction file: `CLAUDE.md`, `AGENTS.md` or `GEMINI.md`,
  in any directory. (`AGENTS.md` and `GEMINI.md` are the files `plumb plugin` writes a managed
  block into; `CLAUDE.md` is Claude Code's, which plumb never writes.)
- **Managed block**: as 005: the region of `AGENTS.md` or `GEMINI.md` between plumb's begin and
  end markers, written only by `plumb plugin`.
- **Path mention**: a mention (003) whose evidence is a file path in an inline code span or a
  markdown link or image target that resolves to a corpus file (FR-010–FR-014).
- **Numbering**: a schema declaration of a key pattern (for example `ADR-` followed by digits),
  the documents (registers) where keys of that pattern are **defined**, and the scope in which
  they are **cited** (FR-030).
- **Definition**: the place in a register where a key is defined: a table row whose first cell
  starts with the key, a list item whose text starts with it, or a heading whose text starts
  with it (FR-031).
- **Citation**: an occurrence of a key of a numbering in the text of a file in that numbering's
  scope. A citation is **defined** when the key has a definition in scope, **undefined** otherwise.
- **Entry**: a table-row or list-item definition made addressable as its own graph node (User
  Story 6); heading definitions resolve to their section instead.
- **Not-a-link record**: a reviewed decision, committed in `plumb.notlinks`, that a mention is
  not a link (FR-020–FR-026).
- **Review file**: the list of mention suggestions with one explicit accept or reject decision
  each, applied by one command (FR-040–FR-047).

## Clarifications

### Session 2026-11-29 (session lead, holding the owner's mandate for 006 clarifications)

- Q: Do instruction files in the corpus need frontmatter written into them, or may the schema
  assign their identity by path? → A: Frontmatter (ID and type), like every other document; no
  identity-by-path mechanism. Frontmatter is the first thing in the file; `plumb plugin` preserves
  existing frontmatter when it writes or updates its block, never writes before it, and never adds
  or changes frontmatter itself (FR-001a, FR-007a).
- Q: How long does a not-a-link record apply? → A: As long as a mention with the same key
  (mentioning item, mentioned item, matched text) exists, whatever else changes in the item; no
  fingerprint pinning. Once no such mention exists it is unused, listed by `plumb mentions --all`
  and removed by `plumb notlink --prune` (FR-023).
- Q: Is an undefined citation advisory or a finding? → A: Advisory by default; a numbering may set
  a schema option that makes its undefined citations validation findings (FR-034).

### Session 2026-11-29 (lead decisions after planning)

- US6 (entries) is built in this spec: lowest priority, starts after the US5 checkpoint passes,
  not optional.
- The lock-format change for entries is accepted as designed: only schemas with `entries = true`
  produce entry lines; an older plumb rejects such a lock (and already rejects such a schema).
- A combined constraint violation in bulk apply is reported on every contributing line, nothing
  written (US4 scenario 7).
- The post-edit hook lists undefined citations of the edited file only; full lists stay in
  `plumb mentions` and `plumb status` (FR-036).
- SC-007 targets confirmed as written.

### Session 2026-11-29 (lead decisions during analysis rounds 2 and 3)

- The `instructions` type uses `dir = "."`, with a `plumb new` fix; fixtures follow the example
  schema (FR-008).
- Unknown register types are schema errors; unknown register IDs are the finding
  `numbering.unknown-register` (FR-030, FR-062).
- A first block write refreshes the file's `src` in `plumb.lock` and its `plumb.snapshot`
  records when the file was untouched; an unreadable lock or snapshot makes plugin refuse when
  such a first write is planned (FR-007; scope narrowed in round 4).
- Managed-block marker lines inside code are content (FR-002a); no percent-decoding (FR-011).
- `plumb.notlinks` is read only by the readers of FR-025; a malformed line is an input error in
  the mention-state readers; validate, lock, stale, check and the stop hook never read it. (The
  advisory-list behaviour was superseded in round 4: `complete: false`, see below.)
- Undefined citations of strict numberings cannot be dismissed (FR-035).
- Open undefined citations never select `plumb status`'s next step (FR-036).

### Session 2026-11-29 (lead decisions during analysis round 4)

- In `impact`, `requirements` (CLI and MCP) and the post-edit hook, a malformed `plumb.notlinks`
  line sets `complete: false` and is listed; the exit code is unchanged. This is a recorded
  deviation from Principle III (plan.md, Complexity Tracking) (FR-025).
- Plugin reads the lock and snapshot only when a first block write into a corpus file is planned
  (FR-007); block files keep every byte outside the block, mixed line endings included.
- The `notlinks` input error in `mentions` and `status` is an FR-062 exception amending
  003/FR-008 and FR-012.
- Heading-defined keys are not entry nodes; only levels 2–6 define keys; 001/FR-007b is
  unchanged (FR-031, FR-051, FR-053).
- `review.strict-numbering` takes precedence over every code except `review.header` and
  `review.malformed` (contracts/files.md).

### Session 2026-11-29 (lead decisions during analysis round 5)

- No heading alias: `<doc-id>@<key>` addresses entry nodes only (table-row and list-item
  definitions with `entries = true`). A heading-defined key matters only for citation
  resolution and is never an address (FR-051).
- `plumb plugin` writes block files, `plumb.lock` and `plumb.snapshot` in one `fs::apply_plan`
  batch with a raw-content file kind; all refusal checks happen before any write (FR-007).
- FR-025 (b)'s `complete: false` is an FR-062 exception and amends 003/FR-008's completion
  clause.
- Round 6: only corpus files (block files inside the corpus, `plumb.lock`, `plumb.snapshot`) go
  into that batch, written last; every other path keeps 005's write path and order unchanged.
- Strict-numbering rules apply to **undefined** citations only; `key` mentions of strict
  numberings are reviewed, linked and dismissed like any mention (FR-035).

Every other choice is made in this spec and recorded under Assumptions.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Instruction files are ordinary corpus documents; plumb's block is plumb's own (Priority: P1)

As an agent working in a repository whose knowledge base is the repository root, I keep
`CLAUDE.md`, `AGENTS.md` and `GEMINI.md` in the corpus, like every other document: they are
validated, linked, mentioned, locked and checked for staleness. `plumb plugin` still writes its
managed block into `AGENTS.md` and `GEMINI.md`, and that block is invisible to everything else
plumb does: it never makes a file touched or stale, never produces a mention, never holds a
reference.

**Why this priority**: The instruction files are the hubs of an agent-maintained knowledge base.
Excluding them (0.1.1) hides the most-linked documents; including them is refused today. Every
other story's value on hubs depends on this one.

**Independent Test**: On a fixture whose corpus root is the repository root, remove the
instruction files from `[corpus] exclude`, give them frontmatter, and run `plumb plugin --host
all`: it is not refused; `validate` is clean; `plumb lock`, then `plumb plugin` again with a
different plumb version: `plumb lock --check` still matches and nothing is stale; then edit the
text outside the block of `AGENTS.md` and confirm its dependents are reported as by any edit.

**Acceptance Scenarios**:

1. **Given** the 006 example schema (instruction files not excluded) and a corpus root equal to the
   repository root, **When** `plumb plugin --host all` runs, **Then** it writes the managed blocks
   into `AGENTS.md` and `GEMINI.md` and is not refused with `plugin-in-corpus`.
2. **Given** `AGENTS.md` in the corpus with frontmatter and a managed block, **When** `plumb
   validate` runs, **Then** no finding comes from the block's content, and `plumb graph` lists
   `AGENTS.md` as a file node with its sections.
3. **Given** a lock, **When** only the managed block changes (regenerated by a newer plumb, or
   edited by hand), **Then** the file is not touched, no section of it is stale, no dependent of
   it is stale, and `plumb lock --check` still matches; `plumb plugin --check` reports the
   mismatch for a hand edit, as 005. **Given** a locked, untouched `AGENTS.md` without a block
   (ending with or without a final newline, LF or CRLF), **When** `plumb plugin` writes the first
   block, **Then** `plumb.lock`'s `src` and the file's `plumb.snapshot` records are updated in
   the same write, the file is not touched and `plumb lock --check` matches (FR-007).
4. **Given** text in the managed block that names a document ID, a file path or a configured name,
   **When** `plumb mentions --all` runs, **Then** nothing in the block is reported.
5. **Given** a `plumb:` reference or anchor marker written inside the managed block, **When**
   validation runs, **Then** it is a finding at that line saying that the managed block is
   plumb-owned and markers there are not read, and no edge is created from it.
6. **Given** damaged block markers (a begin without an end, or two blocks) in a corpus file,
   **When** validation runs, **Then** it is a finding at the marker line, and `plumb plugin` still
   refuses with exit 5 (`managed-block`), as 005.
7. **Given** a generated file other than the managed-block files (the skill, a host's settings
   file) would land inside the corpus, **When** `plumb plugin` runs, **Then** it is still refused
   with `plugin-in-corpus`, naming the exclude pattern, as 0.1.1.
8. **Given** a 0.1.1 schema that still excludes the instruction files, **When** any command runs,
   **Then** behaviour is exactly 0.1.1's (they stay outside the corpus; plugin writes the block).
9. **Given** an instruction file newly included in the corpus without frontmatter, **When** `plumb
   validate` runs, **Then** it reports `frontmatter.missing` with a fix that shows the frontmatter
   to add (ID and type) and lists the schema's document types (with the example schema,
   `instructions` among them); plumb does not guess which type an instruction file should have.

---

### User Story 2 - File paths in code and link targets count as mentions (Priority: P1)

As an agent onboarding a knowledge base, when a document points to another document by its path
(in inline code, as is usual in instruction files, or as a markdown link target), `plumb mentions`
reports it as a mention of that document, linked or unlinked like any other mention, so the hub
links are found without reading every file.

**Why this priority**: This is the single largest gap in the evidence: 2 of about 30 hub links
found, about 1,100 path references unused. It needs no new authoring by anyone.

**Independent Test**: On the synthetic onboarding fixture (SC-001), run `plumb mentions` on the
instruction files and compare the path mentions with the hand-written list of hub links.

**Acceptance Scenarios**:

1. **Given** `CLAUDE.md` (a corpus document) containing `` `docs/decisions.md` `` and the corpus
   file `docs/decisions.md` with ID `decisions`, **When** `plumb mentions` runs, **Then** it lists a
   `path` mention: mentioning item the enclosing section of `CLAUDE.md`, mentioned item
   `decisions`, the matched text `docs/decisions.md`, its line and column, and both resolutions.
2. **Given** `policies/retention.md` containing `[the register](../docs/decisions.md#adr-log)` and
   `decisions` having the anchor `adr-log`, **Then** it is a `path` mention of `decisions#adr-log`;
   with a fragment that is not a plumb anchor, it is a mention of `decisions`.
3. **Given** a code span `` `decisions.md` `` in `docs/overview.md`, **Then** it resolves first
   relative to `docs/`, then relative to the corpus root; with neither existing it is no mention.
4. **Given** code spans `` `docs/decisions.md:12` ``, `` `see docs/decisions.md` ``,
   `` `docs/*.md` ``, `` `docs/` ``, `` `Docs/Decisions.md` `` (case differs), a path to an excluded
   or non-corpus file, or a path that leaves the corpus root, **Then** none of them is a mention.
5. **Given** a path inside a fenced or indented code block, **Then** it is no mention; **Given** a
   `<!-- plumb:requires x -->` inside a code span, **Then** it is still content and not a marker.
6. **Given** a path mention and a declared reference from the mentioning item to the mentioned
   document, **Then** the mention is linked (003/FR-005); ordinary markdown links still create no
   reference and no edge (001/FR-008).
7. **Given** any corpus, **When** path mentions are added or removed, **Then** no result or exit
   code of `validate`, `check`, the stop hook, `lock`, `stale`, `impact` or `requirements` changes.

---

### User Story 3 - A reviewed false suggestion stays dismissed; names are scoped and case is defined (Priority: P1)

As an agent reviewing suggestions, I record that a mention is not a link, with a reason, in one
committed, sorted file, so the suggestion stops appearing for everyone. As a schema author, I limit
where a name is matched (to folders or document types) and choose whether it matches regardless of
case, so a reused label or a common word is matched only where it means the document.

**Why this priority**: About 300 false suggestions stayed listed forever in the test, which makes
the mentions list useless as a to-do list. 003 allowed only an in-text marker, which means editing
the document for every false match.

**Independent Test**: On the onboarding fixture, record not-a-link decisions for the planted false
suggestions and confirm `plumb mentions` no longer lists them, that they reappear only as defined
by the lifecycle, and that scoped and case-insensitive names match exactly the hand-written set.

**Acceptance Scenarios**:

1. **Given** an unlinked mention of `glossary` by `policies-retention#scope` with text `Glossary`,
   **When** the agent runs `plumb notlink policies-retention#scope glossary --text Glossary
   --reason "the word, not the document"`, **Then** `plumb.notlinks` gains one sorted line, and
   `plumb mentions` lists the mention as `dismissed` only with `--all`.
2. **Given** a not-a-link record, **When** the agent edits other text of the same section,
   **Then** the record still applies and the mention stays dismissed (FR-023).
3. **Given** a record whose mention no longer exists, **When** `plumb mentions --all` runs,
   **Then** it is listed as unused; `plumb notlink --prune` removes exactly the unused records.
4. **Given** a union-merged `plumb.notlinks` with unsorted or duplicate lines, **When** `plumb
   mentions` runs, **Then** it reports `notlinks.not-canonical` in `notlinks_problems`, `plumb
   validate` is unaffected, and `plumb notlink --normalize` repairs it.
5. **Given** `plumb rename-id decisions adr-register`, **Then** records naming `decisions` are
   rewritten in the same single step as references, acknowledgements and the lock.
6. **Given** a name field declared with scope `policies/**`, **When** another folder's text
   contains the name, **Then** it is not matched there; **Given** two documents carrying the same
   name with disjoint scopes, **Then** each is matched in its own scope and neither is ambiguous.
7. **Given** a name field declared with case `ignore`, **Then** `glossary`, `Glossary` and
   `GLOSSARY` all match; with the default (`exact`) only the exact bytes match, as 003.
8. **Given** a not-a-link record or scope, **When** any non-mention command runs, **Then** its
   results and exit code are unchanged.

---

### User Story 4 - Review all suggestions as a list and apply them in one command (Priority: P1)

As an agent onboarding a knowledge base, I get every unlinked mention as a review list, mark each
one accept (with a reference type) or reject (with a reason), and apply the whole list in one
command: every accepted mention becomes a declared reference, every rejection a not-a-link record.
Nothing is linked unless the list says so for that suggestion.

**Why this priority**: 1,250 separate link calls is the main setup cost in the evidence, and the
dominant cost of onboarding by an agent (tool calls, tokens, time).

**Independent Test**: On the onboarding fixture, write a review file deciding every suggestion,
apply it, and confirm the resulting references and records equal those of the equivalent
individual `plumb link` and `plumb notlink` calls, byte for byte.

**Acceptance Scenarios**:

1. **Given** unlinked mentions, **When** the agent runs `plumb mentions --review`, **Then** it
   gets one review line per unlinked mention with a stable suggestion key, the context needed to
   decide (mentioning item, mentioned item, kind, text, location, suggested type) and an empty
   decision.
2. **Given** a review file with every decision filled in, **When** `plumb mentions --apply
   <file>` runs, **Then** each accept is written exactly as `plumb link` would write it, each
   reject exactly as `plumb notlink` would, and the result lists every edit; a second run changes
   nothing.
3. **Given** a review file with a line whose decision is empty, an accept without a type, a reject
   without a reason, a key that names no current mention or undefined citation, or two
   conflicting lines for one key, **When** it is applied, **Then** nothing at all is written and
   every bad line is reported with its line number. A key that is already linked or already
   dismissed (for example by an earlier apply of the same file) is not an error: it is counted and
   nothing is written for it.
4. **Given** a review file that contains only some of the suggestions, **Then** only those are
   applied; the rest stay unlinked and are not touched.
5. **Given** the same corpus and review file, **Then** the edits are byte-identical across runs and
   file enumeration orders.
6. **Given** the MCP server, **Then** the same review and apply are available as tools.
7. **Given** a schema constraint `max = 1` for a reference type from a document type, and a review
   file accepting two links of that type from one source document (each acceptable alone),
   **When** it is applied, **Then** it is refused with `review.link-refused` on both contributing
   lines, naming the `constraint.max` finding, and nothing is written.

---

### User Story 5 - Citations of numbered items that exist nowhere are reported (Priority: P2)

As a schema author, I declare a register's numbering (its key pattern, the documents that define
keys, and the scope where keys are cited). plumb then reports every citation of a key that no
register defines, and treats a citation of a defined key as a mention of its definition, scoped
like a name.

**Why this priority**: Undefined citations are silent broken references in prose. P2 because it
needs a schema declaration per register and helps fewer turns than US1–US4.

**Independent Test**: On the onboarding fixture with a numbering declared for `docs/decisions.md`
(keys `ADR-1` … `ADR-1999`) and planted undefined citations such as `ADR-2500`, confirm exactly
the planted undefined citations are reported, that `ADR-7a` is no citation at all (no token
boundary after the match), and that every defined citation is a `key` mention of the right item.

**Acceptance Scenarios**:

1. **Given** a numbering `adr` with pattern `ADR-[0-9]+`, register `decisions`, and a table whose
   rows start with `ADR-1` … `ADR-99`, **When** `policies/retention.md` cites `ADR-100`, **Then**
   it is reported as an undefined citation with path, line, column, key, numbering and the
   nearest defined keys as a hint, as advisory output; **Given** the numbering sets `undefined =
   "finding"`, **Then** it is also a `citation.undefined` validation finding and `plumb validate`
   exits 1.
2. **Given** the same text citing `ADR-12`, **Then** it is a `key` mention of the innermost
   addressable item containing the definition of `ADR-12` (the entry when the definition is a table row or list item and `entries = true`,
   otherwise its section or file), unlinked unless a reference covers it.
3. **Given** two registers each defining `B1` with numberings scoped to `policies/**` and
   `procedures/**`, **Then** `B1` in a policy cites the first register's `B1`, in a procedure the
   second's; inside a register file, its own definition always wins.
4. **Given** `ADR-12` inside a code span, a marker, frontmatter or a longer token (`ADR-123` when
   only `ADR-12` is defined is its own citation of `ADR-123`), **Then** matching follows FR-033.
5. **Given** a key defined twice in one register, **Then** it is a finding at both definitions.
6. **Given** a numbering whose register ID names no document, **Then** validation reports the
   finding `numbering.unknown-register`; **Given** a numbering whose pattern is invalid or whose
   register document type is not declared, **Then** it is a
   schema error (exit 3) with a suggestion.

---

### User Story 6 - Address a single entry of a large register (Priority: P3)

As an agent, I target one decision row or list entry of a register as its own item: link to it,
ask its requirements and impact, and get staleness only when that entry changes, not when any
other part of the register does.

**Why this priority**: Largest item and the deepest change (new node kind, lock and snapshot
entries, marker placement). P3: built last, after the US5 checkpoint passes (lead decision
2026-11-29: built in this spec, not optional); US5's definitions work without it.

**Independent Test**: On the onboarding fixture's 10,000-line register, link a policy to the entry
`ADR-12`, lock, change row `ADR-13`: nothing is stale; change row `ADR-12`: exactly the policy is
stale, and `plumb requirements` of the policy shows only the row's text.

**Acceptance Scenarios**:

1. **Given** a numbering with addressable entries and row `ADR-12` in `decisions`, **When** `plumb
   link policies-retention#scope requires <entry address of ADR-12>` runs, **Then** the reference
   is written and resolves to the entry.
2. **Given** that reference and a lock, **When** only row `ADR-13` changes, **Then** the policy is
   not stale; **When** row `ADR-12` changes, **Then** the policy is stale against the entry, with
   the entry's old and new text only.
3. **Given** `plumb requirements policies-retention#scope`, **Then** the entry's own text is shown,
   not the register's.
4. **Given** `plumb impact <entry address of ADR-12>`, **Then** the dependents of the entry, of its
   enclosing section and of the register file are listed, as for a section (001/FR-015).
5. **Given** an entry that should itself declare a reference, **When** `plumb link <entry> requires
   <target>` runs, **Then** an inline reference marker is written inside that row or list item and
   validation accepts it there.
6. **Given** a reference to an entry whose key was renumbered by hand, **Then** validation reports
   the unknown target (or "deleted since last lock" with the old location), and `plumb rename-id`
   accepts entry addresses.

---

### Edge Cases

- **Instruction file that is only a managed block** (plugin created `AGENTS.md` in a corpus that
  includes it): a file whose content outside the managed block is empty or whitespace is
  plumb-owned and not a document: no finding, no node. Once anyone adds text, it is a document and
  needs frontmatter.
- **Managed block in the middle of a section**: the block's lines are removed before canonical
  rendering, fingerprints, source hashes, snapshots and mention scans; the text before and after it
  belongs to its section as if the block were absent.
- **Managed block in a file that is not `AGENTS.md` or `GEMINI.md`** (copied by hand): the same
  markers are recognized in every corpus file and treated the same; `plumb plugin --check` only
  checks the files it generates.
- **Path mention of the mentioning file itself** (`` `CLAUDE.md` `` inside `CLAUDE.md`): a self
  mention; not reported (003/FR-004).
- **Address and path in one link** (`[rule-x](rules/x.md)`): the link text is an address mention,
  the destination a path mention; both are reported, and one declared reference links both.
- **Same path written twice in one block**: two occurrences, each its own location; one review
  decision covers all occurrences with the same suggestion key.
- **Percent-encoded link targets** (`my%20file.md`): not decoded, so they do not resolve to
  `my file.md` (FR-011).
- **Windows separators** (`` `docs\x.md` ``): not resolved; only `/` is a separator.
- **Not-a-link record for a mention that later gets a declared reference**: the mention is
  linked; the record is unused and listed for pruning.
- **Review file produced against an older corpus state**: keys whose mention changed are refused
  (nothing written), so a stale review cannot link the wrong thing.
- **Review accepting a link that `plumb link` would refuse** (unknown type, self reference, a
  constraint `forbid`): the whole apply is refused, each refusal reported.
- **Numbering pattern matching ordinary words** (a pattern too wide): each match is a citation;
  the schema author narrows the pattern or the scope. Advisory output is capped in hooks and MCP
  like other lists, never silently.
- **Key in a register's row that is cited by the same row** ("ADR-12: replaces ADR-9"): the first
  token is the definition, `ADR-9` is a citation.
- **Register in a table with a header row**: the header row never defines a key, even when its
  first cell matches the pattern (contracts/schema-toml.md); a key in it is a citation.
- **Entry text** (US6): a table row is the row's cells; a list item is the item including its
  nested content up to the next sibling item; a heading definition is no entry and resolves to
  its section (FR-051).
- **Very large registers**: one register of 10,000 lines with 2,000 entries stays within the
  performance budget (SC-009).

## Requirements *(mandatory)*

Requirement numbers are new in this spec. "001/FR-0xx" … "005/FR-0xx" refer to earlier specs.
Every earlier requirement stays in force except where "Changes to 001–005" says otherwise.

### Functional Requirements

**Instruction files and the managed block (User Story 1)**

- **FR-001**: Instruction files MUST be ordinary corpus files when the schema's `[corpus]` patterns
  include them: same frontmatter, ID, validation, references, mentions, lock, staleness and hook
  behaviour as any other document. plumb MUST NOT treat them specially except for the managed
  block (FR-002–FR-005) and the plumb-owned file case (FR-006).
- **FR-001a**: An instruction file in the corpus MUST carry frontmatter (ID and document type) like
  every other document, as the first thing in the file, before any content and before a managed
  block. There is no other way to give an instruction file an identity (no assignment by path).
  The example schema declares an instruction-file document type (FR-008).
- **FR-002**: The managed block (005: plumb's begin and end markers in Markdown form) MUST be
  plumb-owned content in every corpus file: its lines, markers included, are removed before the
  canonical rendering, so they are excluded from fingerprints (001/FR-019, FR-020d), from the source
  hash that decides whether a file is touched (001/FR-024), from `plumb.snapshot` text, and from
  section boundaries and section text.
- **FR-002a**: A managed block is recognized only where its marker lines are top-level HTML
  comment lines of the document. Marker lines inside a fenced or indented code block are content,
  like markers inside code (001/FR-007e); marker lines inside a blockquote or list item are not a
  block either. Neither is ever a block or damaged.
- **FR-003**: Nothing inside the managed block MAY produce a mention (003), a citation (FR-033), a
  path mention, an anchor, a reference or an edge.
- **FR-004**: A `plumb:` marker inside the managed block MUST be a validation finding (new rule
  `marker.in-managed-block`) at its line, with the fix "move it outside plumb's block, which
  `plumb plugin` rewrites"; the marker is not read.
- **FR-005**: Damaged managed-block markers in a corpus file (an end without a begin, a begin
  without an end, nested or repeated blocks) MUST be a validation finding (new rule
  `managed-block.damaged`) at the marker's line, and the file's content is then read as if no block
  existed (fail loudly; no line of the file is silently dropped). `plumb plugin` keeps 005's exit-5
  refusal for such files, and also refuses (exit 5, `managed-block`) when its line-based block
  location and the corpus reading of FR-002a disagree (for example marker lines inside a fenced
  code block), so it never rewrites text the corpus reads as content. Before a first write it
  also applies the corpus reading to the planned new text and refuses the same way when the
  appended block would not be read as a block (for example a file ending inside an unclosed
  fenced code block or an open HTML comment).
- **FR-006**: A corpus file whose content outside a well-formed managed block is empty or only
  whitespace MUST be skipped as plumb-owned: no finding, no node, not counted as a file without an
  ID.
- **FR-007**: `plumb plugin` MUST NOT refuse with `plugin-in-corpus` for `AGENTS.md` and
  `GEMINI.md`, the files it changes only through a managed block. It MUST keep the refusal for
  every other generated or edited path (the skill, settings and hook files, `.codex/config.toml`,
  the Claude Code plugin files), because those files are entirely generated and are not
  documents. Rewriting an existing block MUST NOT change any lock or touched state (FR-002). A
  first write (appending a new block) also adds bytes outside the block: a line break when the
  last line is unterminated and one blank separator line, as 005 writes it. Because several
  different original files end up with the same bytes after a first write, no range definition
  can make the source hash or the snapshot text unchanged for all of them. Instead, when the
  file was untouched against the committed lock before the write (the rule `rename-id` follows,
  001/FR-005a), `plumb plugin` MUST in the same write update that file's `src` in `plumb.lock`
  and the text of that file's records in `plumb.snapshot` (the hard-reference targets among the
  file and its sections) to the written content; their fingerprints are unchanged by
  construction. A file that was already touched stays touched and neither the lock nor the
  snapshot is changed for it; without a lock (or snapshot) nothing is written to it. Only when
  such a first write into a corpus file is planned does plugin read `plumb.lock` and
  `plumb.snapshot`; if one exists but cannot be read or parsed then, it refuses before writing
  anything (exit 5, input error naming the file). Every other plugin run, including `--check`,
  never reads them and behaves as in 005. All refusal checks run before any write; paths outside
  the corpus are always written exactly as in 005 (first, in 005's order), and the corpus block
  files with `plumb.lock`/`plumb.snapshot` are written last as one batch (contracts/cli.md). So a first write never makes `plumb lock --check` fail
  and never makes a file touched. `plumb.lock` and `plumb.snapshot` are listed in the plugin
  result only when their bytes change (contracts/cli.md). Every byte of a block file outside the
  block is preserved exactly, including mixed line endings (no line-ending normalization).
- **FR-007a**: `plumb plugin` MUST preserve an instruction file's frontmatter byte for byte: it
  appends a new block at the end of the file (as 005) or replaces an existing block in place, never
  writes before or inside the frontmatter, and never adds, removes or changes frontmatter. A file
  it creates holds only the block (plumb-owned, FR-006). A block found before the frontmatter
  leaves the frontmatter unparsed; validation then reports `frontmatter.missing` with the fix
  "move plumb's block below the frontmatter".
- **FR-008**: The example schema (`examples/schema/plumb.toml`) MUST no longer exclude `AGENTS.md`,
  `CLAUDE.md` and `GEMINI.md`, and MUST declare a document type for instruction files with a
  description that tells agents when to use it, and `dir = "."` (instruction files live at the
  corpus root or anywhere; `plumb new instructions <title>` then writes `<slug>.md` at the corpus
  root, after a fix to `plumb new`, which today fails on `dir = "."`). `README.md` and the other
  exclusions stay. The 001 contract's copy of the example schema changes with it.
- **FR-009**: Migration from 0.1.1 MUST be documented (changelog, README "Set up", docs/hosts.md):
  a schema that still excludes instruction files behaves exactly as in 0.1.1; to include them,
  remove them from `[corpus] exclude`, add the document type, run `plumb validate` and follow its
  fixes (FR-001a), re-run `plumb plugin` (now not refused), then `plumb lock`. Nothing is migrated
  automatically and no file is rewritten by an upgrade.

**Path mentions (User Story 2)**

- **FR-010**: plumb MUST detect **path mentions** (new mention kind `path`) from exactly two
  sources: (a) an inline code span whose entire content, with leading and trailing spaces
  removed, is a candidate path; (b) the destination of a markdown inline link or image, or of a
  reference-style link or image through the definition it uses (location: the link; an unused
  definition yields nothing). Fenced and indented code blocks, autolinks, raw HTML and HTML comments are
  not sources. A `plumb:` comment inside a code span remains content, not a marker (001/FR-007e).
- **FR-011**: A **candidate path** is a relative or root-relative path using `/` as separator,
  ending in the file name of a corpus file (extension included), optionally followed (link
  destinations only) by `#<fragment>`. Not candidates: anything with a URL scheme, a query
  (`?`), whitespace, glob characters (`*`, `?`, `[`), a trailing `/`, a `:line` or
  other suffix, or a backslash. There is no percent-decoding: a destination such as
  `my%20file.md` is taken literally and resolves only if a corpus file has that literal name.
- **FR-012**: A candidate path MUST resolve, in this order, (1) relative to the directory of the
  mentioning file, (2) relative to the corpus root; a leading `/` means relative to the corpus root
  only. `.` and `..` segments are normalized; a path that leaves the corpus root does not resolve.
  The first step that yields a corpus file wins. Matching is byte-exact (no case folding, also on
  case-insensitive file systems). A path that resolves to a file that is not a corpus file, is
  excluded, has no usable ID or is ambiguous yields no mention (no finding: paths in text are not
  references).
- **FR-013**: The mentioned item of a path mention is the resolved file's node; when the fragment
  equals an anchor of that file, it is that section. Other fragments (heading slugs) are ignored.
- **FR-014**: Path mentions are mentions in every 003 sense: same mentioning item, linked/marked/
  unlinked rules (003/FR-005, FR-007), self-mention rule, advisory status (003/FR-008), output
  places (mentions command, post-edit hook, impact, requirements, status, MCP). A path mention
  never overlaps another mention, because code spans and link destinations are not scanned as
  text. 001/FR-008 stays: a markdown link never creates a reference.

**Not-a-link records, scoped names, case (User Story 3)**

- **FR-020**: plumb MUST keep reviewed "not a link" decisions in one file, `plumb.notlinks`, at the
  corpus root next to `plumb.acks`: one JSON line per record after a header line, sorted by key,
  deduplicated, written in canonical form by every command that writes it, mergeable by a union
  merge, in the style of `plumb.acks` (001 lock-format contract).
- **FR-021**: A record MUST hold the mentioning item, the mentioned item (for an undefined citation:
  the numbering and the key), the matched text as written, and a non-empty reason. Its key is
  (mentioning item, mentioned item, matched text); this key is also the review suggestion key of
  FR-041.
- **FR-022**: A mention whose key has a record is **dismissed** (new mention status next to
  unlinked, linked and marked): not listed by `plumb mentions` without `--all`, not shown by hooks,
  impact, requirements or MCP, not counted in status's unlinked counts and not driving its next
  step.
- **FR-023**: A record's lifecycle when text changes:
  a record applies as long as an unlinked (then dismissed) mention or open undefined citation
  with its key (mentioning item, mentioned item, matched text) exists, whatever else changes in
  the mentioning item; it does not pin a fingerprint. A record that matches no such mention or
  citation (the text is gone, or a reference or mention marker now covers it), and every record
  for an undefined citation of a numbering with `undefined = "finding"` (FR-035), is **unused**: listed by
  `plumb mentions --all` and removed by `plumb notlink --prune`; a record never changes any
  non-mention result.
- **FR-024**: plumb MUST provide `plumb notlink <mentioning> <mentioned> --text <text> --reason
  <reason>` (refused unless that mention or undefined citation currently exists and is unlinked
  or open, as `ack` refuses a pair that is not stale; an undefined citation of a numbering with
  `undefined = "finding"` is refused with `notlink.strict-numbering`, exit 1, fix "define the key or correct
  the citation"), `plumb notlink --prune` and `plumb notlink --normalize` (refuses on
  conflicting lines), with JSON output and exit codes as `ack`'s.
- **FR-025**: `plumb.notlinks` is read only by (a) the **mention-state readers**: `plumb mentions`
  (all modes, including `--review` and `--apply`), `plumb notlink`, `plumb status`, and the MCP
  `mentions`, `mentions_apply`, `notlink` and `status` tools; (b) the **advisory mention lists**
  of `impact`, `requirements` and the post-edit hook; and (c) `plumb rename-id`, which rewrites
  it. Its problems (`notlinks.not-canonical`, `notlinks.conflict`, `notlinks.malformed`, defined
  as the corresponding `acks.*` cases) are reported by the readers in a `notlinks_problems` list,
  never as validation findings.
  - In (a), a malformed line is the input error `notlinks`: exit 5, `complete: false`, the result
    still printed (as `status` does for other input errors); `notlink` and `mentions --apply`
    refuse to write (exit 5; exit 1 for a conflict, as `ack`). Not-canonical lines and conflicts
    are reported without changing the exit code of the read-only readers.
  - In (b), which includes the MCP `impact` and `requirements` tools, a malformed line sets
    `complete: false` and is listed in `notlinks_problems` (the post-edit hook prints one notice
    line in its mention block and marks its output incomplete the way it reports other input
    problems); the exit code is unchanged (the hook exits 0, as all hooks do). Outside their
    advisory mention lists, `notlinks_problems` and `complete`, the results of `impact` and
    `requirements` never depend on the file. This unchanged exit code is a recorded deviation
    from Principle III (plan.md, Complexity Tracking).
  - In (c), `rename-id` rewrites well-formed records in the same single step (001/FR-005a), keeps
    malformed lines byte for byte, never refuses because of this file, and lists the malformed
    lines it kept in its result's `notlinks_problems`.
  - `validate`, `lock`, `stale`, `check` and the stop hook never read it.
- **FR-026**: 003/FR-007's "no other way to dismiss a mention" is replaced: a mention can be
  dismissed by a mention marker in the text (unchanged) or by a not-a-link record. Both are
  reviewed in the diff.
- **FR-027**: Each entry of `[mentions] names` MAY be written as a table with a field name and two
  optional keys: `scope`, a list of path globs and/or document types of the **mentioning** files in
  which the names are matched (default: the whole corpus, as 003); and `case`, `exact` (default,
  byte-exact, as 003) or `ignore` (001's term normalization: Unicode default lowercase,
  whitespace runs as one space). The plain string form keeps 003's meaning. Unknown fields,
  document types or values are schema errors (exit 3) with a suggestion.
- **FR-028**: A name occurrence in mentioning file F MUST be resolved among the candidate documents
  whose name source has F in scope: one candidate → a name mention; several → ambiguous for F only
  (listed once per name and scope set, as 003/FR-001a), never matched. A name ambiguous in one
  scope is not ambiguous in another.

**Numbering and undefined citations (User Story 5)**

- **FR-030**: `plumb.toml` MAY declare numberings: each has a name, a description (Principle II), a
  key pattern, the registers (document IDs and/or document types whose documents define keys), an
  optional `scope` (path globs and/or document types of citing files; default the whole corpus),
  an optional `case` (`exact` default, or `ignore`), an optional `undefined` (`advisory` default, or `finding`, FR-034), and an optional `entries` switch for User
  Story 6. The pattern language MUST be a deterministic regular-expression subset with no
  backreferences or lookaround, matched as a whole token (003/FR-001 boundaries); its exact
  grammar is fixed in the schema contract. An invalid pattern, an unknown register **document
  type** or an unknown key is a schema error (exit 3). An unknown register **document ID** is the
  validation finding `numbering.unknown-register` (error), because the schema is valid without a
  corpus.
- **FR-031**: In a register, a key MUST be **defined** by exactly these forms, at top level (not
  nested in a blockquote, per 001's container rule): a table row whose first cell's text starts
  with a key token; a list item whose text starts with a key token; a heading of level 2 to 6
  whose text starts with a key token (a level-1 heading is the document title, never a
  definition). A key defined twice in one register is a finding (`numbering.duplicate`) at
  both places. Keys defined in several registers of the same numbering are resolved per FR-033.
- **FR-032**: Citations MUST be found with 003/FR-003's text rules: only text (not code, markers,
  frontmatter, link destinations, the managed block), non-overlapping, leftmost-longest. A
  definition is not a citation of itself.
- **FR-033**: A citation of key K in file F resolves as follows: if F is a register defining K, its
  own definition; otherwise the definitions of K in registers whose numbering has F in scope: one
  → the citation is **defined** and is a mention (new kind `key`) of the innermost addressable item
  containing the definition (the entry under US6, otherwise its section or file); several →
  ambiguous for F (listed once, as names); none → **undefined**. At equal position and length, an
  address wins over a key, a key over a name, a name over a term.
- **FR-034**: Undefined citations MUST be reported with path, line, column, mentioning item, key,
  numbering, and as a deterministic hint the defined keys nearest in the numbering's order.
  Severity: advisory by default (like unlinked mentions: no exit code changes). A numbering MAY
  set `undefined = "finding"`; its undefined citations are then validation findings (rule
  `citation.undefined`, error) with the fix "define the key in a register or correct the
  citation". Validation never reads `plumb.notlinks` (FR-025), so for such a numbering a
  not-a-link record does not remove the finding (strict numbering stays strict).
- **FR-035**: In a numbering with advisory undefined citations, an intentional citation of an
  undefined key (a reserved number) MAY be recorded in `plumb.notlinks` (mentioned item:
  numbering and key) with a reason; it then stops being reported and is unused once the key
  becomes defined. In a numbering with `undefined = "finding"`, **undefined** citations cannot
  be dismissed: `plumb notlink` refuses them (`notlink.strict-numbering`), `mentions --review`
  writes no line for them, `mentions --apply` refuses a line naming one
  (`review.strict-numbering`), and an existing record for one is never applied and is listed as
  unused. Defined citations (`key` mentions) of a strict numbering are reviewed, linked and
  dismissed like any other mention.
- **FR-036**: Undefined citations MUST appear in full in `plumb mentions` (own list, with counts),
  in `plumb status` (counts for touched files and the corpus) and in the MCP `mentions` result.
  The post-edit hook lists only the undefined citations in the edited file itself (never inbound
  ones from other files), under the same cap and truncation notice as mentions. Open undefined
  citations never select `plumb status`'s next step on their own: status shows them in their own
  advisory line ("<n> citations of undefined keys in touched files"), and its `link-mentions`
  step (003/FR-012) is chosen by unlinked mentions only.

**Bulk review (User Story 4)**

- **FR-040**: `plumb mentions --review [<target>…] [--touched]` MUST output the unlinked mentions
  (and the open undefined citations of advisory numberings, reject-only; FR-035) as a review list: JSON Lines, one line per suggestion key,
  sorted by key, each with the key, mentioning item, mentioned item, kind, matched text, every
  location (path, line, column), the suggested reference type (003/FR-006, or none), and
  `"decision": null`. It is a rendering of `plumb mentions`'s result and writes no file.
- **FR-041**: A suggestion key is (mentioning item, mentioned item, matched text); all occurrences
  with that key are decided together. Keys do not contain line numbers, so they survive edits
  elsewhere in the file.
- **FR-042**: `plumb mentions --apply <file>` MUST read a review file in which each line names a
  key and a decision: `accept` with a reference type of the schema, or `reject` with a non-empty
  reason. Lines may be omitted (undecided suggestions are left alone); a line with
  `"decision": null` is an error. Other fields on a line are ignored.
- **FR-043**: Apply MUST check every line before writing anything: the key must be a current
  suggestion (an unlinked mention, or an open undefined citation of an advisory numbering; an
  undefined citation of a strict numbering is refused with `review.strict-numbering`, FR-035), or one
  already linked or already
  dismissed, which is counted (`already_linked`, `already_dismissed`) and written nothing for, so
  re-applying a file is idempotent; an accept must be a link `plumb link` would accept (001/FR-035 and its
  refusals); a reject must have a reason; a key may appear once (exact duplicates allowed). Any
  failure refuses the whole file (exit 1), lists every bad line with its line number and reason,
  and writes nothing.
- **FR-044**: Every accept MUST be written exactly as `plumb link <mentioning item> <type>
  <mentioned item>` would write it, and every reject exactly as `plumb notlink`. The result lists
  every written path once, sorted (as `link`'s `edits`), the counts `accepted`, `rejected`,
  `already_linked`, `already_dismissed` and `undecided` (current suggestions the file does not
  name), and is idempotent: re-applying the same file writes nothing.
- **FR-045**: plumb MUST NOT create any reference without an `accept` line for that suggestion key
  (Principle V). There is no "accept all", no default decision, and no automatic acceptance of the
  suggested type.
- **FR-046**: MCP tools `mentions` (gaining a `review` option) and a new `mentions_apply` taking the
  decisions as structured input MUST give the same results as the CLI.
- **FR-047**: The guide MUST describe the onboarding workflow: include instruction files, run
  `plumb mentions --review`, decide each line (declare a reference when the text depends on or
  refers to the item; reject with a reason otherwise; never reject to silence a real dependency),
  apply, validate, lock.

**Entries (User Story 6, built last)**

- **FR-050**: When a numbering enables `entries`, each table-row or list-item definition (FR-031)
  MUST be an **entry** (heading definitions never are, FR-051): a
  graph node of a new kind `entry`, contained in its innermost section (or file), with an address
  formed from the register's ID and the key. The exact address syntax is fixed in the contracts; it
  MUST be distinguishable from a section address without reading the corpus, and the key appears
  byte-exact as written in the register.
- **FR-051**: Only table-row and list-item definitions become entries. An entry's text is: for a
  table row, the row's cells; for a list item, the item with its nested content up to the next
  sibling item. The lock and snapshot MUST record a fingerprint and text per entry, with 001's
  canonicalization. A heading-defined key is not an entry node and is never an address:
  `<doc-id>@<key>` addresses entry nodes only. A heading-defined key matters only for citation
  resolution (FR-033): a citation of it resolves to the innermost addressable item containing
  the heading (anchored section, enclosing section or file). Markers under such a heading stay
  001 section markers, unchanged.
- **FR-052**: References MAY target entries (frontmatter and markers). A change to an entry is a
  change to the entry, its enclosing sections and its file (001/FR-015 extended); a dependent of
  the entry is stale only when the entry's fingerprint changes.
- **FR-053**: An entry MAY declare references with inline reference markers inside its row or list
  item; that is the only new marker placement, and `plumb link` writes there for an entry source.
  An entry's mentions have the entry as mentioning item. 001/FR-007b is unchanged.
- **FR-054**: `link`, `impact`, `requirements`, `stale`, `ack`, `escalate`, `rename-id`, `graph`,
  `coverage` (node kind `entry` in selectors), `view` and the MCP tools MUST accept and report
  entry addresses; `<doc-id>@<key>` naming no entry node (for example a heading-defined key)
  is an unknown target, refused with a suggestion naming the address it is contained in.
  `requirements` and `stale` show the entry's text, not the register's.
- **FR-055**: Entry addresses and section addresses MUST NOT be ambiguous. This holds by
  syntax: the entry form uses a separator that never occurs in a section address
  (contracts/syntax.md), so no collision finding is needed.

**Cross-cutting**

- **FR-060**: Every new or changed output (`mentions` with kinds `path` and `key`, status
  `dismissed`, undefined citations, review lists, apply results, `notlink`, entries in `graph`,
  `impact`, `requirements`, `stale`, `status`, hooks, MCP) MUST have JSON with an explicit format
  version and a committed JSON Schema; all changes are additive within format 1 (new fields and
  new enumeration values, documented as 003 did for `next_step.kind`). Text output stays a
  rendering of the JSON.
- **FR-061**: All new behaviour MUST be deterministic: byte-identical output and edits for the
  same input, independent of file enumeration order and thread count; review keys, record order
  and apply edits included.
- **FR-062**: Everything except FR-034's opt-in, the findings named in FR-004, FR-005, FR-030
  (`numbering.unknown-register`) and FR-031, the `notlinks` input error of FR-025 (a) (exit 5 in
  `mentions` and `status`), and FR-025 (b)'s `complete: false` in `impact`, `requirements`
  and the post-edit hook (exit code unchanged), both only when a `plumb.notlinks` file exists and has a malformed line,
  is advisory: it MUST NOT change validation outcomes, graph
  edges, impact or requirements entries, staleness, completion, lock decisions or exit codes of
  existing commands.
- **FR-063**: Performance (Principle VI): on the 2,000-file corpus plus one 10,000-line register
  with about 2,000 definitions and 1,000 path references, full validation and graph build stay under 2 s,
  the post-edit hook under 200 ms, `mentions` (all kinds) and `mentions --apply` of 1,500
  decisions under 2 s, on reference hardware, gated by instruction-count benchmarks. For
  `mentions --apply` the budget covers plumb's own work (reading, checking, the in-memory apply,
  validation and writing); the operating system's durable flush of each written file
  (`File::sync_all`, `F_FULLFSYNC` on macOS) is excluded, because it scales with the number of
  files written and plumb keeps the per-file durability of every other write (decided in Polish,
  2026-11-29).
- **FR-064**: Fixture corpora MUST be synthetic (Principle VII), including the onboarding fixture of
  SC-001 and broken variants (damaged block markers, markers in the block, malformed and
  conflicting `plumb.notlinks`, invalid numbering patterns, duplicate definitions, bad review
  files), with hand-written expectations.
- **FR-065**: No part of this feature may use an LLM, embeddings, fuzzy matching, heuristics that
  affect results, git, network access or a running service.

### Changes to 001–005

| Item | Change |
|------|--------|
| 001/FR-019–FR-020d, FR-024 (fingerprints, source hash) | The managed block is removed before canonical rendering and before the source hash (FR-002). |
| 001 findings contract | New rules `marker.in-managed-block`, `managed-block.damaged`, `numbering.duplicate`, `numbering.unknown-register`, `citation.undefined` (opt-in) (FR-004, FR-005, FR-030, FR-031, FR-034); `notlinks.*` are reported by the readers of FR-025, not by validate. |
| 001 lock-format contract | New file `plumb.notlinks` (FR-020); entries in lock and snapshot (FR-051, US6 only). |
| 001 schema-toml contract | `[mentions] names` table form with `scope` and `case` (FR-027); numberings with `undefined` (FR-030, FR-034); the example schema copy: instruction files no longer excluded, new `instructions` type with `dir = "."` (FR-008). |
| 001 output-json contract | `validate` gains `plumb_owned_files` (FR-006); `graph` node kind `entry` (US6). |
| 001 `plumb new` | `dir = "."` writes at the corpus root instead of failing (FR-008). |
| 002 snapshot contract (`plumb.snapshot`) | Managed block cut from node text (FR-002); entry lines (FR-051, US6). |
| 001/FR-006–FR-007b (reference targets) | Targets may also be entry addresses `<doc-id>@<key>` (FR-052, US6); `<doc-id>@<key>` naming no entry node is an unknown target. |
| 003/FR-001 (address mentions) | Address mentions include entry addresses `<id>@<key>` of existing entry nodes (US6). |
| 003/FR-003 (tie order) | Key inserted: Address > Key > Name > Term (FR-033). |
| 003/FR-010 (post-edit block) | Adds path and key mentions and the edited file's undefined citations; hides dismissed mentions (FR-022, FR-036). |
| 003/FR-011 (impact, requirements lists) | Include path and key mentions; exclude dismissed ones (FR-014, FR-022). |
| 003/FR-012 (status) | Undefined-citation counts and advisory line; dismissed not counted; next-step rule unchanged (FR-036). |
| 003/FR-014–FR-017 (coverage) | Selector node kind `entry` (FR-054, US6). |
| 004 `view` | Shows entry nodes (FR-054, US6). |
| 001 markers contract | Inline reference markers inside an entry (a table row or list item; FR-053, US6). Headings and their marker blocks are unchanged. |
| 001/FR-005a (rename-id) | Also rewrites `plumb.notlinks` and entry addresses (FR-025, FR-054). |
| 001/FR-015 (change propagation) | Entries propagate to their sections and file (FR-052, US6 only). |
| 003/FR-003, Non-goals | Code spans and link destinations are read as path evidence (FR-010); "mentions of files by path or by markdown link destination" is no longer a non-goal. |
| 003/FR-007 | Not-a-link records are a second way to dismiss a mention (FR-026). |
| 003/FR-001a, FR-006 | Scoped and case-insensitive names (FR-027, FR-028). |
| 003/FR-009, FR-013 | `--review`, `--apply`; new kinds and status; MCP `mentions_apply` (FR-040–FR-046). |
| 002/005 `plumb plugin` | `plugin-in-corpus` not raised for `AGENTS.md` and `GEMINI.md`; a first block write into an untouched corpus file refreshes its `src` in `plumb.lock` and its `plumb.snapshot` records, and the result's `paths` then lists the files whose bytes changed; refusal when block locations disagree, or when such a first write is planned and the lock or snapshot is unreadable; every other run, including `--check`, and every non-corpus path in any run, as 005; the corpus block files, lock and snapshot are written last as one batch (FR-005, FR-007; contracts/cli.md). |
| 003/FR-008, 003/FR-012 | Amended: a malformed `plumb.notlinks` line is the input error `notlinks` (exit 5, `complete: false`) in `mentions` and `status`; in `impact`, `requirements` and the post-edit hook it sets `complete: false` (003/FR-008's completion clause amended) with unchanged exit codes (003/FR-008's exit-code clause kept) (FR-025, FR-062). Occurs only when the file exists and is malformed. |
| Example schema, README, CHANGELOG 0.1.1 note | Instruction files included again; migration documented (FR-008, FR-009). |

### Key Entities

- **Instruction file**: a corpus document named `CLAUDE.md`, `AGENTS.md` or `GEMINI.md`; may hold a
  managed block.
- **Managed block**: begin marker, end marker, content; plumb-owned; excluded from all corpus
  reading.
- **Path mention**: source (code span or link destination), candidate path, resolved file, optional
  anchor; a mention of kind `path`.
- **Name source**: field, scope, case.
- **Numbering**: name, description, key pattern, registers, scope, case, undefined severity,
  entries switch.
- **Definition**: numbering, key, register, form (row, list item, heading), location.
- **Citation**: key, location, mentioning item, resolution (defined → definition, ambiguous,
  undefined).
- **Entry** (US6): address, register, key, text, fingerprint, parent.
- **Not-a-link record**: mentioning item, mentioned item (or numbering and key), matched text,
  reason; status used or unused.
- **Review line**: suggestion key, context, decision (`accept` + type, or `reject` + reason).
- **Apply result**: edits, counts, refusals per line.

## Success Criteria *(mandatory)*

### Measurable Outcomes

All criteria are measured on a **synthetic onboarding fixture** committed with the feature,
written to reproduce the evidence's patterns and nothing of its content: about 300 markdown files
including root and nested instruction files that point to documents mainly by backticked paths
(at least 40 hub links, written down as the truth set), markdown links between documents, two
registers that reuse one numbering scheme (`B1`, `B2`, … in each), a 10,000-line decision register
(`docs/decisions.md`, keys `ADR-1` … `ADR-1999`) cited from policies, planted undefined citations,
a glossary with common-word names that produce planted false suggestions, and a hand-written
expected outcome for every planted item.

- **SC-001** (hub links found): `plumb mentions` reports at least 90% of the truth set's hub links
  from instruction files (0.1.1: 2 of about 30 on the real corpus, about 7%), with zero mentions
  reported from code blocks, globs, line suffixes or paths outside the corpus.
- **SC-002** (false suggestions clear): after the planted false suggestions are rejected once, 0 of
  them are listed by `plumb mentions`, before and after an unrelated edit to their sections
  (FR-023), and 100% of genuinely new mentions are still listed.
- **SC-003** (scoped numbering): every citation of the reused `B` numbering resolves to the
  register in scope (100% against the expected outcome); 0 are reported as ambiguous.
- **SC-004** (setup effort): declaring the fixture's full truth set of links and rejections takes
  at most 5 plumb invocations (review, apply, validate, lock, and one correction round) instead
  of one `plumb link` call per link (0.1.1 baseline on the fixture: at least as many invocations
  as links, recorded by running the same onboarding with 0.1.1).
- **SC-005** (undefined citations): 100% of planted undefined citations are reported with the
  correct location and key, and 0 defined citations are reported as undefined.
- **SC-006** (instruction files): with the 006 example schema, `plumb plugin --host all` succeeds
  on the fixture with instruction files in the corpus; the first block write and regenerating
  the block for another plumb version both leave `plumb lock --check` matching, no file touched
  and nothing stale (100% of runs).
- **SC-007** (agent A/B): an agent onboarding the fixture (Claude, same harness, model and prompt
  for both arms, at least 3 runs per arm) with 006 versus 0.1.1: at least 80% fewer plumb tool
  calls and lower cost per run with 006; recall of declared links against the truth set at least
  equal to the 0.1.1 arm; 0 references written without an explicit accept decision; 0
  instruction-file links missed that the fixture's truth set marks as path-referenced.
- **SC-008** (entries, US6): on the 10,000-line register, a change to one entry makes only
  that entry's dependents stale (0 false stale), and `plumb requirements` of a dependent shows at
  most that entry's text (not the register's).
- **SC-009** (budget): the targets of FR-063 hold on reference hardware; instruction-count
  benchmarks cover path mentions, numbering, apply and entries.
- **SC-010** (no regression, determinism): for corpora without instruction files, numberings,
  `plumb.notlinks` or path references, every existing golden and fixture result is unchanged
  except for the additive fields and fixed guide text listed in contracts/cli.md and
  contracts/mcp.md, the example-schema lines every fixture schema copies (FR-008), the guide
  section for the new `instructions` document type, the new `frontmatter.missing` fix text
  (FR-001a, US1 scenario 9; T022), and the `instructions` type wherever a fix, hint or output
  lists the schema's document types (checked by a test that diffs old and new
  goldens and allows only those; fixtures that contain markdown links or code spans naming
  corpus files are corpora with path references and get hand-written expectations instead);
  every exit code and every finding is unchanged; all new outputs are byte-identical across runs
  with varied file order and thread counts.

## Assumptions

- **Scope is fixed** by the product owner to the six items; no other feature is added. User Story
  6 (entries) is P3 and built last, after US5 (lead decision 2026-11-29: in scope, not
  optional); User Story 5 works without it (citations then point to the section or file containing the definition).
- **Instruction-file set**: `CLAUDE.md`, `AGENTS.md`, `GEMINI.md` in any directory. These are
  the files of the hosts plumb plugin supports (005); other hosts' instruction files are ordinary
  markdown files and need no special case, because only the managed block is special.
- **Managed block excluded from the source hash** as well as fingerprints: otherwise every plumb
  upgrade (the block carries `--expect-version`) would touch the files and break `plumb lock
  --check` in CI. `plumb plugin --check` remains the check for the block itself.
- **Keep `plugin-in-corpus` for other generated files**: they are wholly generated (no human
  content), would be documents without frontmatter, and gain nothing from being in the corpus.
- **Path resolution** (FR-012): relative to the mentioning file first, as markdown renderers do,
  then the corpus root, as instruction files usually write paths. Paths relative to a repository
  root that differs from the corpus root are not resolved (no git, no project-directory input in
  the core); a corpus root equal to the repository root covers the evidence's case.
- **Explicit over inferred**: paths, keys and names only create advisory mentions; references come
  only from accepted review lines or `plumb link`. Numberings and entries are declared in the
  schema, so their recognition is explicit configuration, applied by fixed rules (Principle II).
- **Not-a-link file style** follows `plumb.acks` (one JSON line per record, union-merge friendly,
  canonical writes, `--prune`, `--normalize`) so reviewers and tools see a familiar shape.
- **Reasons are required** for rejections and records, as for acknowledgements; a review file may
  repeat one reason on many lines.
- **Case `ignore`**: for names, 001's term normalization (names are prose, as terms are); for
  numbering keys, ASCII case folding only (keys are identifiers, and US6 entry keys are ASCII).
  Two rules, each matching what it compares.
- **Agent eval** (SC-007) runs Claude only, with the existing eval harness on branch
  `002-agent-eval`; fixtures are synthetic and committed.

### Non-goals

- Linking anything automatically, or accepting suggestions by default or in bulk without a
  per-suggestion decision.
- Inferring relations from prose meaning; fuzzy, stemmed or partial matching of names, keys or
  paths.
- Paths in fenced code blocks, paths with line suffixes, globs, URLs, or paths resolved against a
  directory other than the mentioning file's and the corpus root.
- Writing generated content into corpus documents other than the managed block (FR-007's
  refresh of `plumb.lock` and `plumb.snapshot` changes state files, not documents).
- Automatic migration of 0.1.1 schemas or instruction files.
- Entries defined by anything other than a declared numbering (no per-row anchors derived from
  text).
