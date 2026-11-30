# Feature Specification: register precision (declared definition forms and sections, emphasis-line definitions, path roots)

**Feature Branch**: `007-register-precision`

**Created**: 2026-11-30

**Status**: Draft

**Input**: User description: "Feature 007: close three gaps that spec 006 left in numberings and
path mentions, found by rerunning plumb 0.1.2 on a real knowledge base" — (1) definitions inferred
from position produce false `numbering.duplicate` errors that block `plumb lock`; (2) registers
that define keys by an emphasized paragraph line are not recognized; (3) a sub-project inside the
corpus writes paths relative to its own directory, which FR-012 resolves against the wrong root.
No other functionality.

## Overview

Spec 006 (released as 0.1.2) added numberings (006/FR-030–FR-036), entries (006/FR-050–FR-055)
and path mentions (006/FR-010–FR-014). Running 0.1.2 on a real, confidential knowledge base
showed three gaps. The evidence is restated generically; none of its content appears in this
spec or its fixtures.

1. **Definitions inferred from position.** 006/FR-031 makes every top-level table row, list item
   or level 2–6 heading of a register that starts with a key a definition. A register that also
   holds an "open questions" table whose first cells *cite* decisions (`ADR-1 (scope of …)`)
   yields `numbering.duplicate` errors at the real definition and at the citation. Those errors
   block `plumb lock` (an escalated finding does not unblock it), so the corpus could not be
   locked at all. Other keys counted as "defined" only because a list item in an unrelated list
   started with them.
2. **Emphasized definition lines.** Large registers define each key by a paragraph that starts
   with emphasis, for example `*ADR-12 · accepted*` on its own line, followed by the decision
   text. 006/FR-031 does not accept that form, so about 3,100 citations were reported as
   undefined and no `key` mention reached those registers; a really dangling key could not be told
   apart from a format miss.
3. **No sub-project path root.** A corpus that contains a sub-project (`services/billing/`, with
   its own instruction file and its own `docs/decisions.md`) writes paths relative to the
   sub-project. From `services/billing/docs/guide/x.md`, `` `docs/decisions.md` `` resolved
   through 006/FR-012 step 2 to the corpus root's `docs/decisions.md`, a different file that also
   exists: 25 wrong suggestions that had to be rejected and relinked by hand.

All three are fixed the same way (Principle V, explicit over inferred): the schema author
declares what defines keys and where paths are rooted; plumb applies fixed rules and guesses
nothing.

**Users**: AI coding agents maintaining or onboarding a knowledge base (primary); schema authors
(often agents); human reviewers reading diffs and lock results; CI.

**Terms used in this spec** (in addition to 001–006's):

- **Defining form**: one of the block forms that can define a key in a register: `table-row`,
  `list-item`, `heading` (006/FR-031) and the new `emphasis-line` (FR-010).
- **Definition section**: an anchored section of a register (001 address `<doc-id>#<anchor>`)
  declared by a numbering as a place where its definitions count (FR-002).
- **Emphasis-line definition**: a top-level paragraph whose first inline element is emphasis or
  strong emphasis whose text starts with a key token (FR-010).
- **Path root**: a directory of the corpus, declared in the schema, against which path mentions
  written in files below it resolve before the corpus root (FR-020).

## Clarifications

### Session 2026-11-30 (lead decisions given with the feature request)

- Three stories, independently testable: P1 declared definition forms and sections (it blocks
  `plumb lock`), P2 emphasis-line definitions, P3 path roots.
- The schema author declares what defines keys; plumb does not guess (Principle V). The default
  `forms` is 006's three forms, so existing schemas define keys as before.
- Path resolution order: the mentioning file's directory, then the nearest declared path root
  containing the mentioning file, then the corpus root; a leading `/` still means the corpus root
  only. No automatic detection of sub-projects (nothing is inferred from instruction files).
- Same pattern as 006 for everything else: descriptions (Principle II), JSON schemas when output
  changes, determinism, synthetic fixtures, goldens, unchanged performance budget (bench-gate
  3%), docs, CHANGELOG 0.1.3.

### Session 2026-11-30 (clarify; answered by the spec author under the lead's mandate)

- Q: Should a path mention's JSON output say which resolution step (file directory, path root,
  corpus root) matched? → A: No. The mentioned item and the matched text already identify the
  mention; no output field is added, so path mention outputs for schemas without the new keys stay
  byte-identical (FR-024, FR-030).
- Q: How often is `numbering.unknown-section` reported, and with what suggestion? → A: Once per
  (numbering, address), in (numbering, address) order, at `plumb.toml` line 1 with the address as
  value; the suggestion is the closest anchor of that register, or the closest register ID when
  the document is unknown, by the existing deterministic closest-name hint (FR-003).
- Q: Should `path-root.unknown` block `plumb lock` although path mentions are advisory? → A: Yes.
  plumb findings have one severity, error; `numbering.unknown-register` is the precedent; and a
  misspelled root would otherwise silently resolve nothing differently (Principle III) (FR-022).
- Q: Which blocks end an emphasis-line entry? → A: Only the next heading of any level, the next
  counting definition of any numbering in the same document, or the end of the document. Thematic
  breaks, HTML blocks, tables and emphasized paragraphs that define nothing stay inside the entry
  (FR-012, Edge Cases).
- Q: What happens to a key that was a definition in 0.1.2 and is a citation under `forms` or
  `sections`? → A: It is an ordinary citation under 006/FR-033, unchanged: it resolves to the
  register's own definition when one counts; otherwise it is resolved like any citation in that
  file, so it is undefined (advisory, or `citation.undefined` with `undefined = "finding"`) when the
  register file is in the numbering's scope and no counting definition exists (FR-004).

Every other choice is made in this spec and recorded under Assumptions.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A register declares which forms and sections define its keys (Priority: P1)

As a schema author, I declare for a numbering which defining forms count and, optionally, in which
sections of a register definitions live. A key at the start of a table row, list item or heading
outside those forms or sections is a citation, not a definition. So an "open questions" table
that cites decisions no longer produces `numbering.duplicate` errors, and `plumb lock` succeeds.

**Why this priority**: The false duplicates are errors, and error findings make `plumb lock`
refuse. The evidence corpus had no lock at all; every staleness feature depends on one.

**Independent Test**: On the synthetic register-precision fixture (SC-001) with the 0.1.2
behaviour (no `forms`, no `sections`), `plumb validate` reports the planted false duplicates and
`plumb lock` refuses; after adding the declared definition section of the root register, validate
reports 0 `numbering.duplicate` findings and `plumb lock` exits 0 (the broken variant's real
duplicate, two `ADR-7` rows inside the definition section, is still reported at both lines).

**Acceptance Scenarios**:

1. **Given** register `decisions` with an anchored section `adr-log` whose table rows define
   `ADR-1` … `ADR-30` and a later section "Open questions" whose table rows start with `ADR-3
   (scope of …)`, **When** the numbering declares `sections = ["decisions#adr-log"]`, **Then** the
   open-question rows define nothing, `ADR-3` in them is a citation of the register's own
   definition, and no `numbering.duplicate` is reported.
2. **Given** the same register and no `sections`, **Then** behaviour is exactly 0.1.2's: both rows
   define `ADR-3` and `numbering.duplicate` is reported at both lines.
3. **Given** a numbering with `forms = ["table-row"]` and a register whose unrelated list item
   starts with `ADR-40` (no table row defines it), **When** a policy cites `ADR-40`, **Then** the
   citation is undefined (advisory, or `citation.undefined` with `undefined = "finding"`); with
   the default `forms` it is defined by the list item, as in 0.1.2.
4. **Given** two table rows inside the declared definition section that both start with `ADR-7`,
   **Then** `numbering.duplicate` is still reported at both lines (error).
5. **Given** `sections` naming a register that is not a register of the numbering, an anchor that
   the register does not declare, or a document ID that names no document, **When** `plumb
   validate` runs, **Then** it reports the finding `numbering.unknown-section` (error) naming the
   address; **Given** a `sections` value that is not a section address (`decisions`,
   `decisions@ADR-1`, `#adr-log`) or a `forms` value that is unknown, empty or repeated, **Then**
   it is a schema error (exit 3) with a suggestion.
6. **Given** a register that has a declared definition section and a second register of the same
   numbering that is not named in `sections`, **Then** definitions in the second register count in
   the whole document (its restriction is only what `forms` says).
7. **Given** `entries = true` and a definition section, **Then** only definitions inside the
   section are entries; a former entry outside it is no longer an entry node, and a reference to
   its address is an unknown target (006/FR-054).

---

### User Story 2 - A register defines keys by an emphasized line (Priority: P2)

As a schema author whose register writes each decision as an emphasized first line followed by
its text, I add the `emphasis-line` form to the numbering. Every key so written is then defined:
its citations are `key` mentions, it is checked for duplicates, and with `entries = true` each
decision is its own entry, from its emphasized line to the next definition or heading.

**Why this priority**: Without it, a whole register's citations are reported as undefined, which
hides the citations that really dangle. P2 because it is opt-in per numbering and nothing is
blocked by it.

**Independent Test**: On the fixture's emphasis-line register (`RFC-1` … `RFC-40` written as
`*RFC-12 · accepted*` paragraphs, plus planted dangling citations), list the undefined citations
before and after adding `emphasis-line` to `forms`: before, every `RFC-` citation is undefined;
after, exactly the planted dangling ones are.

**Acceptance Scenarios**:

1. **Given** a numbering `rfc` with `forms = ["emphasis-line"]` and register
   `billing-decisions` containing the paragraph `*RFC-12 · accepted*` (optionally followed in the
   same paragraph by the decision text after a line break), **When** a guide cites `RFC-12`,
   **Then** the citation is a `key` mention of the innermost addressable item containing the
   definition.
2. **Given** strong emphasis (`**RFC-12** · accepted`), nested emphasis, or a code span or link
   inside the emphasis around the key (`` *`RFC-12` · accepted* ``), **Then** it is a definition;
   **Given** a paragraph that starts with plain text (`See *RFC-12*`), with a link around the
   emphasis, or whose emphasis text does not start with a key token (`*Status: RFC-12*`,
   `*RFC-12a*`), **Then** it is no definition.
3. **Given** the same emphasized paragraph inside a blockquote, a list item or a footnote,
   **Then** it is no emphasis-line definition (006/FR-031 container rule).
4. **Given** a numbering without `emphasis-line` in `forms` (including every 0.1.2 schema),
   **Then** emphasized paragraphs define nothing, exactly as in 0.1.2.
5. **Given** `entries = true`, **Then** each emphasis-line definition is an entry whose text runs
   from its paragraph to the start of the next heading (any level), the next definition of any
   numbering in that document, or the end of the document; **When** only the text of entry
   `RFC-13` changes, **Then** dependents of `RFC-12` are not stale.
6. **Given** an emphasis-line entry, **When** `plumb link billing-decisions@RFC-12 requires
   <target>` runs, **Then** the inline reference marker is written at the end of the defining
   paragraph's first line and validation accepts it there; an inline marker in a later paragraph
   of the same entry is the entry's marker too.
7. **Given** `RFC-5` defined both by an emphasis line and by a table row of the same register
   (both forms declared), **Then** `numbering.duplicate` is reported at both lines.

---

### User Story 3 - A sub-project's paths resolve against its own root (Priority: P3)

As a schema author for a repository that contains sub-projects, I declare each sub-project's
directory as a path root with a description. A path mention in a file below that directory then
resolves against the sub-project after the file's own directory and before the corpus root, so
`` `docs/decisions.md` `` written in the billing service's docs names the billing service's
register, not the root register.

**Why this priority**: Wrong path suggestions are advisory and can be rejected, so nothing is
blocked; but each one costs a review decision and a hand relink, and a wrong accept links the
wrong document.

**Independent Test**: On the fixture, list the path mentions of the files below
`services/billing/` with and without `path_roots = [{ dir = "services/billing", … }]` and compare
with the hand-written truth set: without the root the planted ambiguous paths resolve to the root
files; with it, 0 path mentions resolve to the wrong file.

**Acceptance Scenarios**:

1. **Given** the path root `services/billing`, the corpus files `docs/decisions.md` and
   `services/billing/docs/decisions.md`, **When** `services/billing/docs/guide/invoicing.md`
   contains `` `docs/decisions.md` ``, **Then** it is a path mention of
   `services/billing/docs/decisions.md`.
2. **Given** the same file containing `` `docs/policies.md` `` and only the corpus root having
   `docs/policies.md`, **Then** it resolves to the root's `docs/policies.md` (step 3 still
   applies).
3. **Given** `` `/docs/decisions.md` `` in that file, **Then** it resolves to the corpus root's
   `docs/decisions.md` only (a leading `/` is the corpus root).
4. **Given** a file outside every path root (`policies/retention.md`), **Then** resolution is
   exactly 006/FR-012's.
5. **Given** nested path roots `services` and `services/billing`, **Then** a file below
   `services/billing/` uses `services/billing` only (the nearest), never `services`.
6. **Given** a path root that contains no corpus file (a typo such as `services/biling`), **When**
   `plumb validate` runs, **Then** it reports the finding `path-root.unknown` (error) naming the
   root; **Given** a root that is not a clean relative directory (`/services`, `services/`,
   `../x`, `services/*`, `.`, an empty string, a backslash) or is listed twice, or an entry
   without a description, **Then** it is a schema error (exit 3).
7. **Given** a schema without `path_roots`, or a corpus where no instruction file or other file
   lies below a declared root, **Then** every path mention result is exactly 0.1.2's (apart from the finding of
   scenario 6).

---

### Edge Cases

- **Header row in a definition section**: still never a definition (006 contract); its key is a
  citation.
- **Definition section with subsections**: the section's range includes its subsections (001
  section range), so definitions in a subsection count.
- **Definition section heading that itself starts with a key**: the heading is inside its own
  section's range; with `heading` in `forms` it defines that key.
- **Anchor declared twice in a register** (`anchor.duplicate`, already an error): the address
  names no single section; definitions count in neither copy, and `numbering.unknown-section` is
  not reported in addition (the existing finding already names the problem).
- **`rename-id` of an address that `sections` names**: `rename-id` never edits `plumb.toml`, so
  renaming the ID of a document that is the document part of a `sections` address, or a section
  address that `sections` names, would leave the address naming no section (the register's keys
  would be defined everywhere again, entries and their references lost). It refuses, changing
  nothing, with rule `numbering.unknown-section` and a fix to change `sections` together with the
  ID or anchor by hand (FR-008; 006's guard for `registers` with entries is checked first).
- **Same key cited inside the register outside the definition section**: resolves to the
  register's own definition (006/FR-033 step 1); no mention is reported for it (as today).
- **Emphasis-line definition followed by a table of the same numbering without a heading**: the
  entry ends at the first defining row; non-defining rows (outside `forms`) stay part of the
  entry's text.
- **Thematic break, HTML block or table after an emphasis-line definition**: stays inside that
  entry; only a heading, the next counting definition or the end of the document ends it.
- **Emphasis paragraph whose emphasis contains only part of the key** (`*ADR*-12`): the emphasis
  text is `ADR`, which does not start with a key token; no definition.
- **Emphasis-line definition with `sections`**: counts only inside a declared section, like every
  other form.
- **Two numberings sharing a register with different `forms`**: each numbering applies its own
  forms and sections; entries of the two never overlap because an emphasis-line entry ends at the
  next definition of any numbering.
- **Path root equal to the mentioning file's own directory**: steps 1 and 2 try the same path;
  the result is the same.
- **`..` in a path resolved against a path root** (`../shared/x.md` from root
  `services/billing`): normalized lexically like 006 step 1; it may leave the path root but not
  the corpus root.
- **Path root containing only excluded files**: contains no corpus file; `path-root.unknown`.
- **Link destinations below a path root**: the same order applies to code spans and link
  destinations (006/FR-010 sources); a destination relative to the file usually resolves in
  step 1.

## Requirements *(mandatory)*

Requirement numbers are new in this spec. "001/FR-0xx" … "006/FR-0xx" refer to earlier specs.
Every earlier requirement stays in force except where "Changes to 001–006" says otherwise.

### Functional Requirements

**Declared definition forms and sections (User Story 1)**

- **FR-001**: A numbering MAY declare `forms`, a non-empty list of distinct defining forms from
  `table-row`, `list-item`, `heading` and `emphasis-line`. Only blocks of a listed form can define
  its keys. The default, when `forms` is absent, is `["table-row", "list-item", "heading"]`, which
  is exactly 006/FR-031. An unknown, repeated or empty value is a schema error (exit 3) with a
  suggestion for a close unknown name.
- **FR-002**: A numbering MAY declare `sections`, a non-empty list of distinct section addresses
  `<doc-id>#<anchor>` (001 address syntax). For a register document named by at least one of them,
  only blocks whose start lies inside one of the named sections' ranges (001 section range:
  heading to the next heading of the same or higher level, subsections included) can define keys;
  a register document named by none of them is unrestricted (FR-001 still applies). A value that
  is not a section address (a file address, an entry address, a bare anchor, an invalid ID or
  anchor) is a schema error (exit 3).
- **FR-003**: A `sections` address whose document ID names no document, whose document is not a
  register of the numbering (by `registers` or `register_types`), or whose anchor that document
  does not declare MUST be the validation finding `numbering.unknown-section` (error), reported
  at `plumb.toml` like `numbering.unknown-register`, because the schema is valid without a corpus:
  once per (numbering, address), in (numbering, address) order, value the address, with the
  closest anchor of that register (or the closest register ID when the document is unknown) as
  the deterministic suggestion.
  An anchor the document declares twice is not reported again (`anchor.duplicate` is), and it
  names no definition section.
- **FR-004**: A key token at the start of a table row, list item, heading or emphasized paragraph
  that is not a definition under FR-001 and FR-002 MUST be read as a citation (006/FR-032,
  FR-033), not a definition, and is resolved exactly as any citation in that file: to the
  register's own counting definition of the key when there is one, otherwise per 006/FR-033 (so it
  can be undefined). It never produces `numbering.duplicate`.
- **FR-005**: `numbering.duplicate` MUST stay an error and MUST be reported at every definition of
  a key that is defined more than once in one register under the numbering's forms and sections,
  whatever forms the definitions have.
- **FR-006**: Entries (006/FR-050) MUST be made only from definitions that count under FR-001 and
  FR-002; `forms` and `sections` therefore also decide which entry nodes exist.
- **FR-007**: Definitions decided by `forms` and `sections` feed every place definitions are used
  today: citation resolution and `key` mentions, undefined citations and `citation.undefined`,
  `numbering.duplicate`, entries, lock and snapshot entry lines, the containing-address
  suggestion of 006/FR-054, the guide.
- **FR-008**: `rename-id` MUST refuse, changing nothing (exit 1), to rename a document ID that is
  the document part of any numbering's `sections` address, or a section address named in any
  numbering's `sections`, whatever `entries` is: the refusal (rule `numbering.unknown-section`,
  value the old address) says `<old>` is named in `sections` of `[numberings.<name>]` and that
  nothing was changed, with the fix to change the ID or anchor in the document and in `sections`
  of `plumb.toml` by hand, then run `plumb rename-id` to rewrite the references (006's
  `registers` guard, checked first, keeps its text).

**Emphasis-line definitions (User Story 2)**

- **FR-010**: With `emphasis-line` in a numbering's `forms`, a register paragraph MUST define a key
  when (a) it is top-level (006/FR-031 container rule: not inside a blockquote, list item,
  footnote or definition list), (b) its first inline element, with no text before it, is emphasis
  or strong emphasis (any nesting), and (c) that element's rendered text, trimmed, starts with a
  key token followed by a token boundary inside the element (006 contract "Definitions": code
  spans and links inside the emphasis are rendered as their text). The key's position is the
  match.

  *0.1.4 amendment (2026-11-30)*: condition (b) also holds in a second position, the title-line
  layout of real registers (a bold title line, then the emphasized key line in the same
  paragraph). A paragraph satisfying (a) defines a key when EITHER (1) (b) and (c) hold as written
  above, OR (2) its first line starts with strong emphasis (a title: its first inline element,
  with no text before it, is strong emphasis, or emphasis whose content starts with strong
  emphasis as in `***Title***`; the element holds no line break; any text may follow it on that
  line; the paragraph's source up to that first break holds no line ending, so any inline
  construct whose source spans a line ending there cancels (2)), and its
  second line (after the first soft or hard line break, which lies outside every inline element)
  satisfies (b) and (c) for its own first inline element (emphasis or strong
  emphasis with no text before it on that line, whose rendered text, trimmed, starts with a key
  token followed by a token boundary inside the element); the key must start on the second
  physical line (in the source, no line ending between the first break and the key). Only these
  two positions count: an
  emphasized key at the start of a third or later line, or on a second line after a first line
  that does not start with strong emphasis, is a citation. (1) is tried first; a paragraph defines
  at most one key. The key's position is the match (on the second line for (2)). Schemas without
  `emphasis-line` are unaffected.
- **FR-011**: The `emphasis-line` form is **opt-in**: it is not in the default `forms`. A schema
  that does not list it gets exactly 0.1.2's definitions, citations, findings, entries, lock and
  snapshot, with one deliberate exception: the entry fingerprint fix (a table-row or list-item
  entry's fingerprint covers exactly its own text, not tokens of the next row or item; 0.1.2's
  fingerprints were wrong there and could miss or misplace staleness). For such layouts a 0.1.2
  lock gives a one-time difference in entry fingerprints, resolved with `plumb ack` and
  `plumb lock`; section fingerprints and every fixture of this repository are unaffected (SC-006).
- **FR-012**: With `entries = true`, each emphasis-line definition that counts MUST be an entry
  (006/FR-050) contained in its innermost section (or file). Its text and fingerprint range runs
  from the start of its paragraph to the start of the first of: the next heading of any level,
  the next block that is a counting definition of any numbering in the same document, or the end
  of the document (the managed block excluded, 006/FR-002). Nothing else ends it: thematic breaks,
  HTML blocks, tables and emphasized paragraphs that define nothing stay inside. Trailing blank
  lines belong to it and are removed by 001 canonicalization.
  *0.1.4 amendment (2026-11-30)*: for a definition by FR-010 (2) the range starts at its
  paragraph's first byte, so the title line belongs to the entry; an entry that ends at the next
  counting definition ends at the start of that definition's paragraph (block), never at its key,
  so it never includes the next decision's title line (0.1.3 already cut at the block start).
- **FR-013**: An inline reference marker (inside a paragraph, table row or list item) anywhere in
  an emphasis-line entry's text (FR-012) MUST be that entry's marker (006/FR-053 extended to this
  form); `plumb link <entry> <type> <target>` writes it at the end of the defining paragraph's
  first line. A marker on a line of its own (an HTML block) inside the entry keeps 006's rule
  (`marker.misplaced`).
- **FR-014**: An emphasis-line definition of a key that another counting definition of the same
  numbering in the same register also defines is a `numbering.duplicate` (FR-005).
- **FR-015**: Without `entries = true`, a citation of an emphasis-line-defined key resolves to the
  innermost addressable item containing the defining paragraph (anchored section, enclosing
  section or file), as for the other forms.

**Path roots (User Story 3)**

- **FR-020**: `[mentions]` MAY declare `path_roots`, a list of tables each with `dir` (a directory
  relative to the corpus root) and `description` (required, Principle II: which sub-project it is
  and that its files write paths relative to it). `dir` MUST be one or more `/`-separated
  segments, each not empty, `.` or `..`, without whitespace, backslash, `*`, `?`, `[`, `]`, `:` or
  `#`, with no leading or trailing `/`. An empty `path_roots` list, an invalid `dir`, a `dir` listed
  twice, a missing or empty description, or an unknown key is a schema error (exit 3).
- **FR-021**: 006/FR-012 MUST become: a candidate path resolves, in this order, (1) relative to the
  directory of the mentioning file, (2) relative to the nearest declared path root that contains
  the mentioning file (the root with the longest `dir` that is a whole-segment prefix of the
  file's directory), (3) relative to the corpus root. A leading `/` means relative to the corpus
  root only. The first step that yields a corpus file wins; normalization, byte-exact matching and
  the no-mention cases of 006/FR-012 are unchanged; a path may leave the path root but not the
  corpus root.
- **FR-022**: A path root that contains no corpus file MUST be the validation finding
  `path-root.unknown` (error) at `plumb.toml`, naming the root and the closest directory that
  contains corpus files as a hint, because the schema is valid without a corpus (as
  `numbering.unknown-register`). Like every finding it is an error and makes `plumb lock`
  refuse.
- **FR-023**: plumb MUST NOT detect sub-projects or path roots itself: no root is derived from
  instruction files, build files, repository layout or anything else not written in `path_roots`.
- **FR-024**: Path roots change only which document a path mention names, and add
  `path-root.unknown`; no output field is added (which resolution step matched is not reported).
  Like every path mention (006/FR-014) the result stays advisory: no other
  validation outcome, edge, impact or requirements entry, staleness, lock decision or exit code
  changes because of them.

**Cross-cutting**

- **FR-030**: For a schema that declares none of `forms`, `sections` and `path_roots`, every output
  of every command MUST be byte-identical to 0.1.2's on the same input, apart from the release
  version string (0.1.3) in generated plugin, hook and version output, and every exit code
  unchanged, with the one exception of FR-011's entry fingerprint fix (a 0.1.2 lock of an
  affected table-row or list-item layout gives a one-time entry difference in `stale`, `lock` and
  the written lock and snapshot). Committed JSON Schemas change only additively (new rule codes in the enumerations);
  the JSON format version stays 1.
- **FR-031**: The new rule codes `numbering.unknown-section` and `path-root.unknown` MUST be listed
  in the findings contract, the JSON Schemas that enumerate rule codes, and `docs/`.
- **FR-032**: The generated guide (`plumb guide`, the MCP guide sections) MUST state, only for
  numberings whose `forms` differ from the default set or that declare `sections`, the numbering's
  defining forms and definition sections; for numberings with `entries = true` and
  `emphasis-line`, which blocks are entries and where their markers go; and, only
  when path roots are declared, each root's `dir`, its description and the resolution order. For
  schemas without these keys the guide is byte-identical to 0.1.2's (FR-030).
- **FR-033**: All new behaviour MUST be deterministic: byte-identical output for the same input,
  independent of file enumeration order and thread count.
- **FR-034**: Performance budgets are unchanged (Principle VI; 006/FR-063): full validation and
  graph build of the 2,000-file corpus with the onboarding register under 2 s, the post-edit hook
  under 200 ms; the instruction-count merge gate (`bench-gate`, 3% `ir` against the merge base)
  applies to every existing benchmark, and new benchmark cases cover a register with
  `emphasis-line` definitions and `sections`, and path resolution with path roots.
- **FR-035**: Fixture corpora MUST be synthetic (Principle VII): a new hand-written fixture with a
  sub-project and its path root, an emphasis-line register, and a register with an open-questions
  table that cites keys, with a hand-written truth set; and a broken variant with every new schema
  error and finding.
- **FR-036**: Documentation MUST cover the new schema keys and rules (`docs/mentions.md`, the
  schema contract, README where it lists schema features), and `CHANGELOG.md` MUST have a 0.1.3
  entry stating the new keys, that every 0.1.2 schema behaves unchanged apart from the entry
  fingerprint fix (FR-011) and its upgrade step, the two new rule codes,
  and the forward-compatibility note that a schema using `forms`, `sections` or `path_roots` is
  rejected by 0.1.2 (`unknown-key`, exit 3), while lock and snapshot formats are unchanged.
- **FR-037**: No part of this feature may use an LLM, embeddings, fuzzy matching, heuristics that
  affect results, git, network access or a running service; the closest-directory hint of FR-022
  is advisory (Principle I).

### Changes to 001–006

| Item | Change |
|------|--------|
| 006/FR-031 (definitions) | Forms are the numbering's `forms` (default the three of 006); optional `sections`; new form `emphasis-line` (FR-001, FR-002, FR-010). |
| 006/FR-012 (path resolution) | New step 2: nearest declared path root (FR-021). |
| 006/FR-050, FR-051, FR-053 (entries) | Entries from counting definitions only; emphasis-line entries with their own text range and marker placement (FR-006, FR-012, FR-013). |
| 006 schema-toml contract | `forms`, `sections` in `[numberings.<name>]`; `path_roots` in `[mentions]` (FR-001, FR-002, FR-020). |
| 001 findings contract | New rules `numbering.unknown-section`, `path-root.unknown` (FR-003, FR-022). |
| 006 guide "Numbered items" and path-mention text | Forms, sections and path roots when declared (FR-032). |

### Key Entities

- **Numbering** (006, extended): adds `forms` (set of defining forms, default three) and
  `sections` (set of section addresses, default none).
- **Defining form**: `table-row`, `list-item`, `heading`, `emphasis-line`.
- **Definition** (006, extended): its form may be `emphasis-line`; it counts only when its form is
  listed and its block lies in a definition section of its register (when that register has any).
- **Entry** (006, extended): for an emphasis-line definition, the range of FR-012.
- **Path root**: `dir`, `description`; the nearest one containing a file is used in step 2.

## Success Criteria *(mandatory)*

### Measurable Outcomes

All criteria are measured on a **synthetic register-precision fixture** committed with the
feature, written by hand to reproduce the evidence's three patterns and nothing of its content: a
root register `docs/decisions.md` (table rows `ADR-1` … `ADR-30` in a definition section, an
open-questions table citing at least 5 of those keys, an unrelated list starting with a key), a
sub-project `services/billing/` with its own `CLAUDE.md` and an emphasis-line register
`services/billing/docs/decisions.md` (`RFC-1` … `RFC-40`), guides below `services/billing/docs/`
that cite keys and write at least 10 sub-project-relative paths of which at least 5 also exist at
the corpus root, at least 3 planted dangling citations per numbering, and a hand-written expected
outcome for every planted item.

- **SC-001** (no false duplicates): with the fixture's declared `sections`, `plumb validate`
  reports 0 `numbering.duplicate` findings on the clean fixture (0.1.2 behaviour on the same
  corpus: at least 10, two per planted open-question citation), and the broken variant's planted
  real duplicates are reported at both lines each (two `ADR-7` table rows for US1; `RFC-5` as an
  emphasis line and a table row for US2).
- **SC-002** (lock unblocked): `plumb lock` exits 0 on the clean fixture and `plumb lock --check`
  then matches (0.1.2 behaviour: refused).
- **SC-003** (emphasis-line keys defined): with `emphasis-line` in `forms`, 100% of `RFC-` citations
  of defined keys are `key` mentions of the right item and the undefined citations are exactly
  the planted dangling ones (without the form: every `RFC-` citation undefined).
- **SC-004** (path roots): with the declared path root, 0 path mentions in the fixture resolve to a
  different file than the truth set says, and 100% of the truth set's path mentions are found.
- **SC-005** (entries): with `entries = true` on the emphasis-line register, a change to one
  entry's text makes exactly that entry's dependents stale (0 false stale) and `plumb
  requirements` of a dependent shows only that entry's text.
- **SC-006** (no regression): every existing fixture with its unchanged schema produces
  byte-identical output and identical exit codes for every command covered by the goldens and
  the 006 guard tests, the guide included.
- **SC-007** (determinism and budget): all new outputs are byte-identical across runs with varied
  file order and 1 and 8 threads; the instruction-count gate passes (no benchmark above 3% `ir`
  against the merge base) and FR-034's targets hold on reference hardware.

## Assumptions

- **Scope is fixed** to the three gaps; nothing else is added.
- **Sections by anchor, not heading slug**: plumb's address model (001) names sections only by
  explicit anchors; heading slugs are not addresses anywhere in plumb (006/FR-013 ignores them)
  and would change whenever a heading is retitled. A register therefore needs one anchor marker
  on its definition section; that is a single, reviewed, stable edit.
- **`sections` is per register by address**, not a bare anchor applied to all registers: each
  address names exactly one register document, so a numbering with several registers restricts
  each one explicitly and unnamed registers keep 006 behaviour.
- **Unknown section or path root is a finding, not a schema error**: both depend on the corpus,
  and the schema stays valid without one (006's reasoning for `numbering.unknown-register`). Both
  are errors (they make the declaration useless, and a useless restriction would silently drop
  definitions or roots: Principle III).
- **`emphasis-line` is opt-in** because turning it on by default would add definitions (and, with
  `entries = true`, entry lines) to existing corpora whose registers contain prose paragraphs that
  happen to start with an emphasized key: new `numbering.duplicate` errors, changed citation
  targets and a lock that no longer matches (`plumb lock --check` failing in CI after an upgrade).
- **Emphasis-line entry ends at any heading**, not only at a heading of the same or higher level:
  a paragraph has no level, and ending at every heading keeps each entry inside exactly one
  innermost section (006/FR-050 containment), so entries never contain sections and change
  propagation stays entry → section → file. A sub-heading inside a decision is its own section.
- **Path roots live in `[mentions]`**, because they affect only path mentions; they are not
  corpus membership (`[corpus]`).
- **Path root existence is decided from the corpus file list** (contains at least one corpus
  file), not the file system, so the finding is deterministic and independent of untracked
  directories.
- **Descriptions (Principle II)**: `forms` and `sections` are explained by the numbering's existing
  description and rendered into the guide per numbering; each path root carries its own required
  description.
- **Version**: released as 0.1.3; generated hook and MCP commands carry `--expect-version 0.1.3`
  as each release does.

### Non-goals

- Inferring definitions from anything not declared (heading text, table headers, "open
  questions" wording, emphasis inside prose).
- Heading-slug section addressing.
- Detecting sub-projects automatically, or resolving paths against git or the working directory.
- New mention kinds, new output fields, new commands.
