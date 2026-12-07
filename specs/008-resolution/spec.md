# Feature Specification: four resolution fixes (path ranking, missing files, key bindings, section titles and code spans)

**Feature Branch**: `008-build`

**Created**: 2026-11-30 (specify re-run in this folder 2026-12-02)

**Status**: Locked (2026-12-02; refreshed for 0.1.6, releases as 0.1.7)

**Input**: User description: "Feature 008: close four gaps an agent found when using plumb 0.1.4 on
a real knowledge base, each with one general, deterministic rule stated on the structure of the
source, not a list of special cases" — (1) path resolution with path roots drops a path silently
when its first match is the mentioning file itself, and gives the author no per-occurrence way to
point at another file; (2) references by heading text or section number, and names written in code
spans, are not mentions; (3) short numbering keys collide across unrelated numberings and with
local list numbering, because a numbering's scope is only path and type based; (4) a path that
names no file is never reported. The owner's direction: each fix is a general rule, not a
hardcoded special case, that provably passes its edge cases. No other functionality.

## Overview

Specs 006 (0.1.2) and 007 (0.1.3, 0.1.4) added path mentions, path roots, numberings with declared
definition forms and sections, and scoped names. An agent applying 0.1.4 to a real, confidential
knowledge base found four gaps. The evidence is restated generically; none of its content appears
in this spec or its fixtures.

1. **Paths.** 007/FR-021 tries the file's directory, the nearest path root, then the corpus root,
   and takes the first file it finds. When that first file is the mentioning file itself
   (`CLAUDE.md` written in a sub-project's own `CLAUDE.md`, meaning the root's), the path is dropped
   as a self mention: a silent drop (Principle III). An author who means the root file inside a
   sub-project that has a file of the same name can only rewrite the path with `/`.
2. **Sections and code spans.** "See Retention periods", "§8.2" and a backticked ID
   (`` `rule-payment-terms` ``) produce no mention.
3. **Short keys.** `E4`, `B7` match several unrelated numberings and local list numbering inside
   ordinary documents; `scope` (globs and types) cannot say "in this document or section, `E`-keys
   belong to that numbering".
4. **Missing files.** A path naming no existing file yields nothing (006/FR-012), so stale paths
   left by a rename stay invisible.

The four fixes are independent: each story has its own rule, requirements and edge-case table. US2
builds on US1's path readings; US4's code-span rule asks only whether a span resolves as a path
(whatever path rule is in force); nothing else is shared.

**Baseline** (refreshed 2026-12-02): 008 is implemented on 0.1.6 (0.1.5: onboarding docs; 0.1.6:
spec 009) and releases as 0.1.7. Neither changed mention resolution, so "0.1.4" in the rules and
tables below names the pre-008 resolution behaviour, which 0.1.6 still has; byte-identity
(FR-040) is against 0.1.6.

**Users**: AI coding agents maintaining or onboarding a knowledge base (primary); schema authors
(often agents); human reviewers; CI.

**Terms** (in addition to 001–007's):

- **Reading** (US1): one base a written path is resolved against (the file's directory, a path
  root, the corpus root); readings are ranked.
- **Occurrence marker** (US1): a mention marker inline in the path's own block (003 markers: a
  marker inside a paragraph, heading, list item or table row covers that block).
- **Corpus domain** (US2): the paths corpus discovery would load if a file existed there (inside
  the corpus root, matched by `[corpus] include`, by no `exclude`).
- **Binding** (US3): a numbering's declaration (`binds`) that its keys are the ones meant in a
  region (a file set, a document or a section).
- **Heading title** (US4): the name an anchored section carries: its heading text without a key
  the heading defines.

## Clarifications

### Session 2026-11-30 (decisions, consolidated)

Decided by the spec author under the owner's mandate and by the lead; earlier drafts of this spec
(one shared algorithm for every mention kind, unranked path readings) were withdrawn.

- **Four independent fixes, not one master algorithm.** The owner asked that each fix be a general
  rule that passes its edge cases; uniformity across mention kinds was not asked for. Only US2
  depends on US1 (it needs the readings).
- **Paths are ranked by declared structure** (file directory, then containing path roots nearest
  first, then the corpus root). `path_roots` is an explicit declaration, so preferring it is not a
  guess; unranked readings would turn every sub-project path with a same-named root file into an
  ambiguity and undo 007 US3 (25 of 25 sub-project paths resolved correctly on the evidence
  corpus). Every containing root is a reading, not only the nearest.
- **Self tie.** When the nearest-ranked file is the mentioning file and a farther reading names
  another candidate (a file with a usable ID), the path is a listed ambiguity, not a dropped self mention and not a silent pick of
  the other file (a file naming its own path, "keep `CLAUDE.md` short", is as plausible as a
  sub-project naming the root's). A mentioning file that is the only candidate stays a self
  mention.
- **Occurrence markers select.** A mention marker inline in the path's block that names one of its
  candidates selects it over rank: per occurrence, explicit, and the way to point a sub-project
  path at the root file besides writing `/x`. A marker naming no candidate selects nothing and
  keeps 003's behaviour (it marks other mentions of its target, or is unused). Declared references
  do not select (they are file- or section-level and made for other reasons).
- **A path is read by its own syntax, not by where it is written**: link destinations are read
  like code spans (instruction files below the root write root-relative destinations for agents;
  reading them file-relative only would report them unresolved). Percent-escapes are decoded in
  every path, as renderers do for destinations.
- **Missing files are advisory by default; blocking is opt-in** (`[mentions] unresolved_paths =
  "finding"`), as 006 made undefined citations. A path is reported only when every reading lies in
  the corpus domain (excluded and non-corpus files are invisible to plumb). A marker never rescues
  an unresolved path (it can only choose among candidates).
- **Default-on advisory changes are accepted**: decoding, the `./` rule, the self tie, occurrence
  markers selecting, outer path roots, unresolved paths. Results, edges, staleness, lock and exit
  codes stay byte-identical for schemas without new keys (FR-040).
- **Keys: `binds` chooses numberings, not registers.** Where a numbering binds the innermost region
  containing a key token, only the binding numberings are read there; elsewhere 0.1.4's resolution
  is unchanged. Ambiguous citations stay listed (006); `ambiguous = "finding"` opts in to a
  finding, separately from `undefined = "finding"` so existing strict schemas gain no errors.
- **Section numbers are keys** of a numbering whose `forms` include `heading` (006/007); no built-in
  number grammar. Heading titles and code-span mentions are opt-in.
- **The 007 guide text for path roots stays byte-identical** (it is true for bare paths up to the
  listed root; `./`, outer roots and the self tie are accepted omissions), so upgraded corpora see
  only the usual `--expect-version` change from `plumb plugin --check`.
- Release 0.1.7 (0.1.5 and 0.1.6 shipped other work).

### Session 2026-11-30 (clarify after the restructure)

- Q: When a heading title has the same text as a frontmatter name value, are they one candidate
  set, and does the mentioning document's own section still win? → A: One set of all in-scope
  carriers (documents and sections); if sections of the mentioning document carry it, only they
  count (one → self mention, several → ambiguous among them); otherwise one carrier → mention, several → ambiguous. Sets with no
  section carrier keep 0.1.4 exactly. Reason: own-section-first is the local reading (as a
  document's own key definition first in 006), and limiting it to section carriers leaves every
  0.1.4 name result unchanged.
- Q: Does a mention marker naming a section of a candidate file select that file for a whole-file
  path? → A: No. A marker selects a candidate when it names the candidate's target (the file, or
  its section for a destination with a fragment) or a node enclosing that target, which is 003's
  marked rule; a section marker therefore selects only a destination pointing into that section.
  Reason: no new coverage rule; the marker's meaning stays the one 003 defined.
- Q: When numberings read at a bound key token match it with different lengths, which extent and
  which numberings count? → A: The longest match among the numberings read there; only those
  matching at that extent are read (006's longest-match rule applied to the bound set). Reason:
  the same extent rule as 0.1.4, applied after the binding narrows the set.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A path resolves by its declared rank, or plumb says why not (Priority: P1)

As an agent reading mention lists in a corpus with sub-projects, a path resolves to the
nearest-ranked file it names, an inline mention marker can point one occurrence at another of its
files, and a path whose nearest file is the mentioning file while another reading names a different
file is listed as ambiguous instead of dropped.

**Why this priority**: a silently dropped path is a missing edge (Principle III), and without a
per-occurrence choice an author must rewrite paths to point them elsewhere.

**Independent Test**: on the synthetic fixture (SC-001) the path outcomes of `services/billing/`
equal the truth set: sub-project paths keep their 0.1.4 targets, marked paths name the marker's
file, the self-named sub-project `CLAUDE.md` path is an ambiguity.

**Acceptance Scenarios**:

1. **Given** path root `services/billing` and files `docs/decisions.md` and
   `services/billing/docs/decisions.md`, **When** `services/billing/docs/guide/invoicing.md` writes
   `` `docs/decisions.md` ``, **Then** it is a mention of the billing file (as 0.1.4); **When** the
   same paragraph carries `<!-- plumb:mention decisions-log -->` (the root file's ID), **Then** it is
   a marked mention of the root file.
2. **Given** `` `/docs/decisions.md` `` or `` `../decisions.md` `` there, **Then** only the corpus
   root, respectively only the file's directory, is read.
3. **Given** `services/billing/CLAUDE.md` writes `` `CLAUDE.md` `` and the root has `CLAUDE.md`,
   **Then** it is a listed ambiguity of both files (a prose remark "(repo root)" changes nothing);
   **When** the root `CLAUDE.md` writes `` `CLAUDE.md` ``, **Then** it is a self mention (not
   reported).
4. **Given** nested roots `services` and `services/billing` and `docs/common.md` below both and at
   the root, **Then** a file below `services/billing/` naming it gets the billing file.
5. **Given** any of these, **Then** no validation result, edge, staleness, lock or exit code
   changes (advisory), unless `unresolved_paths = "finding"` (US2).
6. **Given** scenario 3's sub-project `` `CLAUDE.md` `` (a self tie) and `[mentions]
   unresolved_paths = "finding"`, **When** `plumb lock` runs, **Then** it is refused with the
   finding `path.ambiguous` at the occurrence, and the ambiguity is never silently resolved to
   either file (must fail)

---

### User Story 2 - A path that names no file is reported (Priority: P1)

As an agent or reviewer, a path in a code span or link destination that names no file, where plumb
can know that, is listed with its location; a reviewed exception is recorded as not a link; a
schema can make such paths validation findings.

**Why this priority**: a dangling path in an instruction file sends every agent to nothing, and no
command reports it today.

**Independent Test**: `plumb mentions` lists exactly the planted dangling paths and none of the
paths to excluded, non-corpus or out-of-root files; with `unresolved_paths = "finding"`,
`validate` reports exactly them (and US1's ambiguities) and `plumb lock` refuses.

**Acceptance Scenarios**:

1. **Given** `` `docs/retired.md` `` with no such file under any reading and `include =
   ["**/*.md"]`, **Then** it is an unresolved path with location, mentioning item, text and a hint
   (closest corpus path).
2. **Given** `` `README.md` `` (exists, excluded), `` `src/main.rs` `` (not `*.md`) or a path leaving
   the corpus root, **Then** nothing is reported.
3. **Given** the listed `notlink_command` (`plumb notlink <from> path: --text <path> --reason
   <why>`) is run, **Then** the occurrence is dismissed; `--review` offers reject-only `unresolved`
   lines.
4. **Given** `[mentions] unresolved_paths = "finding"`, **Then** unresolved paths are
   `path.unresolved` and US1 ambiguities `path.ambiguous` (errors), `plumb lock` refuses, and
   `plumb notlink` and `--review` refuse them.
5. **Given** an open `unresolved` review line for `` `docs/retired.md` ``, **When** it is applied
   as an accept (`--apply`), **Then** it is refused with `review.accept-unresolved` and
   nothing is recorded; **When** `unresolved_paths = "finding"`, **Then** `plumb notlink <from>
   path: --text docs/retired.md --reason …` is refused with `notlink.strict-paths` and no record
   is written (must fail)

---

### User Story 3 - A schema binds which numbering a region's keys belong to (Priority: P2)

As a schema author whose corpus reuses short keys, I declare `binds` on a numbering: inside its
regions its keys are the ones meant; a document's local list can be its own bound numbering.

**Why this priority**: wrong key mentions and wrong undefined citations cost review and hide real
dangling keys; nothing is blocked by default.

**Independent Test**: with the fixture's `binds`, key outcomes equal the truth set; without them,
0.1.4's.

**Acceptance Scenarios**:

1. **Given** `exc` (`E[1-9][0-9]*`, register `exceptions-register`, whole corpus) and
   `intake-steps` (same pattern, register `procedure-intake`, `scope =
   ["procedures/intake.md"]`, `binds = ["doc:procedure-intake"]`), **When** `procedure-intake`
   cites `E4` (its list defines `E1`–`E6`), **Then** its own definition (nothing reported); `E9`
   **Then** an undefined citation of `intake-steps`, never `exc`'s `E9`.
2. **Given** `exc` also binds `doc:procedure-intake#external-references`, **When** that section
   cites `E4`, **Then** a `key` mention of `exceptions-register`'s `E4` (the section is inner).
3. **Given** two numberings both defining `B7` for the citing file, **Then** an ambiguous key
   (listed); with `ambiguous = "finding"` on either, `citation.ambiguous`.
4. **Given** an unknown ID or anchor, or a glob or type matching nothing, in `binds`, **Then**
   `numbering.unknown-bind` (error); a malformed entry is a schema error (exit 3).
5. **Given** `binds = ["doc:procedure-intake"]` on `intake-steps`, **When** `plumb rename-id
   procedure-intake …` runs, **Then** it is refused (exit 1, rule `numbering.unknown-bind`,
   nothing changed); **Given** `binds = []` or a repeated entry, **Then** the schema is rejected
   (exit 3) (must fail)

---

### User Story 4 - Section titles, section numbers and code spans are mentions (Priority: P3)

As a schema author, I let anchored sections carry their heading title as a name, use a
heading-form numbering for section numbers, and let code spans holding exactly an ID, key or name
count as mentions.

**Why this priority**: missing advisory mentions, all opt-in.

**Independent Test**: with the US4 variant, title, section-number and code-span outcomes equal the
truth set; without `headings` and `code_spans`, no title or code-span mention appears.

**Acceptance Scenarios**:

1. **Given** `names = [{ headings = true, case = "ignore" }]` and `## Retention periods` (anchor
   `retention`) only in `policy-retention`, **When** another document writes "retention periods",
   **Then** a `name` mention of `policy-retention#retention`; in `policy-retention` itself, nothing.
2. **Given** `## 8.2 Storage limits` defining key `8.2` of numbering `section` (`forms =
   ["heading"]`), **Then** the title is "Storage limits" and "§8.2" in that document cites its own
   definition.
3. **Given** `[mentions] code_spans = true`, **Then** `` `rule-payment-terms` ``, `` `ADR-12` `` and
   `` `Billing API` `` are mentions; `` `see ADR-12` `` is not.
4. **Given** `code_spans = true` and `undefined = "finding"` on the `ADR` numbering, **When** a
   document writes `` `ADR-404` `` (undefined), **Then** `validate` reports `citation.undefined`
   and `plumb lock` refuses; **Given** `` `see ADR-12` ``, **Then** no mention is reported for it
   (must fail)

### Edge Cases

Each story's requirements end with its edge-case table; every row is a required test (SC-006).
Common to all stories: prose around an occurrence is never read; fenced and indented code, HTML
comments, frontmatter and the managed block are never sources (006).

## Requirements *(mandatory)*

"001/FR-0xx" … "007/FR-0xx" refer to earlier specs; every earlier requirement stays in force unless
changed here.

### US1: path ranking

**Rule.** A path's readings come from its own syntax and are ranked (file directory, containing
path roots nearest first, corpus root); the nearest-ranked file wins, unless an occurrence marker
names another of its files, or the winner is the mentioning file while a farther reading names
another candidate, a file with a usable ID (then a listed ambiguity).

- **FR-001**: A path occurrence (006/FR-010 sources; the syntactic grammar of 006's
  contracts/syntax.md, checked on the text as written) MUST have
  these readings,
  nearest rank first, the same for a code span and a link or image destination: starting with `/`:
  the corpus root only; first segment `.` or `..`: the file's directory only; otherwise the file's
  directory, then each declared path root containing the file (whole segments) longest first, then
  the corpus root. Segments are percent-decoded (`%` and two hex digits) before this
  classification; a segment decoding to invalid UTF-8 or containing `/`, or a decoded last segment
  `.` or `..`, makes the occurrence name nothing. `.`/`..` normalize lexically per base; a reading
  leaving the corpus root names nothing. Two readings with the same path are one reading. The
  occurrence's `text` is the path as written.
- **FR-002**: The candidates MUST be the corpus files with a usable, unambiguous ID that readings
  name, byte-exact, each at its nearest reading's rank (a file without a usable ID is no candidate,
  as 0.1.4).
- **FR-003**: An occurrence marker that names exactly one candidate's target (the file, or its
  section for a destination with a fragment) or a node enclosing that target (003's marked rule)
  MUST select that candidate whatever its rank; the mention's status is then marked (or linked
  when a reference also covers it, 003), and the marker counts as used, also when the selected
  candidate is the mentioning file (a self mention). Markers in the block that select different
  candidates select none, and FR-004 applies. A marker naming no candidate selects nothing and
  keeps 003's behaviour.
- **FR-004**: Otherwise the nearest-ranked candidate MUST win, except the **self tie**: when it is
  the mentioning file and a farther reading names another candidate, the occurrence is an
  **ambiguous path**. A mentioning file that wins otherwise (sole candidate, or selected by a
  marker) is a self mention, not reported (003/FR-004).
- **FR-005**: Ambiguous paths MUST be listed in `plumb mentions` (every listing mode; no
  `--review` lines) as `ambiguous_paths` with path, line, column, mentioning item, text and
  candidates (path, address, `link_command`, `null` for the mentioning file), counted in `status`
  (one advisory line, never the next step) and listed by the post-edit hook for the edited file
  only. Link destinations keep 006/FR-013's fragment rule.
- **FR-006**: FR-001–FR-004 replace 007/FR-021 (every containing path root is a reading; a root
  equal to the file's directory is the directory's reading), 006/FR-011's "ending in the file name
  of a corpus file" and "no percent-decoding" clauses, 006/FR-012's first-step order, and
  007/FR-024's "roots change only which document a path names" (roots also decide ambiguous and
  unresolved paths, FR-004, FR-011, FR-014); FR-011 replaces 006/FR-012's "no finding" for paths
  that name nothing.

| # | Occurrence (F = `services/billing/docs/guide/invoicing.md` unless stated; roots `services`, `services/billing`) | Candidates, nearest first | Outcome |
|---|---|---|---|
| P1 | `` `docs/decisions.md` `` | billing, root | mention of billing (as 0.1.4) |
| P2 | P1 + occurrence marker naming the root file's ID | as P1 | marked mention of root (FR-003) |
| P3 | P1 + only a reference from F's section to the root file | as P1 | mention of billing; references never select |
| P4 | `` `/docs/decisions.md` `` | root | mention of root |
| P5 | `` `../decisions.md` `` | billing | mention of billing |
| P6 | `` `./invoicing.md` `` | F | self mention |
| P7 | `` `CLAUDE.md` `` in `services/billing/CLAUDE.md` | itself, root `CLAUDE.md` | ambiguity (self tie) |
| P8 | P7 followed by "(repo root)" | as P7 | ambiguity (prose not read) |
| P9 | P7 + occurrence marker naming the root file | as P7 | marked mention of root |
| P10 | P7 + occurrence marker naming the file's own ID | as P7 | self mention; marker used |
| P11 | `` `CLAUDE.md` `` in root `CLAUDE.md` (and `docs/CLAUDE.md` exists) | itself | self mention |
| P12 | `` `docs/guide/invoicing.md` `` in F, root has that path too | F, root | ambiguity (self tie) |
| P13 | `` `docs/policies.md` ``, only at root | root | mention of root |
| P14 | `` `docs/shared.md` ``, at `services/docs/` and root | services, root | mention of `services/docs/shared.md` (outer root; C6) |
| P15 | `` `docs/common.md` `` at billing, services and root | billing, services, root | mention of billing |
| P16 | P15 + occurrence marker naming `services/docs/common.md`'s ID | as P15 | marked mention of it |
| P17 | P1 + occurrence marker naming a non-candidate | as P1 | mention of billing; marker per 003 |
| P18 | `[log](docs/decisions.md)` | as P1 | as P1 (destinations read like code spans) |
| P19 | `[log](../decisions.md#adr-log)`, anchor `adr-log` | billing | mention of its section |
| P20 | `` `my%20notes.md` `` with `.../guide/my notes.md` | that file | mention (C1) |
| P21 | `` `%2E%2E/decisions.md` `` | billing | mention (decoded `..`: file directory only) |
| P22 | nearest reading names an ID-less file, root reading a document | the document | mention of it (as 0.1.4) |
| P23 | `` `docs/decisions.md:12` ``, `` `docs/*.md` ``, a path in fenced code | — | nothing (006) |
| P24 | `` `docs/decisions.md` `` in `services/billing/CLAUDE.md` | billing, root | mention of billing |
| P25 | P1 + two occurrence markers in the block, naming the billing and the root file | as P1 | marked mention of billing (no selection; 003 marking); the root marker unused |

### US2: missing files

**Rule.** A path with no candidate is an unresolved path when no reading names a corpus file and
every reading lies in the corpus domain; otherwise it is silent.

- **FR-010**: A reading MUST lie in the **corpus domain** when its path stays inside the corpus
  root and matches `[corpus] include` and no `exclude` (discovery's rule for a path that need not
  exist; a pruned directory's paths match `exclude` by construction).
- **FR-011**: A path occurrence MUST be an **unresolved path** when no reading names a corpus file
  (with or without a usable ID) and every reading lies in the domain; else, with no candidate, it is
  silent. An occurrence that names nothing by FR-001's decoding rule is silent. A marker never makes it resolve. Occurrences in a file without a usable ID produce
  nothing (as every mention there, 0.1.4).
- **FR-012**: Unresolved paths MUST be listed in `plumb mentions` as `unresolved_paths`, sorted by
  (`path`, `line`, `column`) (path,
  line, column, mentioning item, text, status `open`/`dismissed`, advisory `hint` = the closest
  corpus path to the decoded path as written (the existing `hints::closest` rule) or `null`,
  `notlink_command`), counted in `status` and listed by the post-edit hook for the
  edited file only, like ambiguous paths (FR-005); MCP `mentions` equals the CLI, narrowing
  (`<target>…`, `--touched`) applies by mentioning item, and `impact`/`requirements` mention lists
  never include them.
- **FR-013**: A not-a-link record with `to` = `path:` and `text` = the path as written MUST dismiss
  every unresolved occurrence with that key; `--review` writes one reject-only line per open key
  (`"kind": "unresolved"`; an accept is `review.accept-unresolved`), as 006 for undefined citations.
- **FR-014**: `[mentions]` MAY set `unresolved_paths = "advisory"` (default) or `"finding"`. With
  `"finding"`: every unresolved path is the finding `path.unresolved` and every ambiguous path
  (FR-004) `path.ambiguous` (errors, at the occurrence, value the path as written), `plumb lock`
  refuses, `plumb notlink` refuses (`notlink.strict-paths`), `--review` writes no line and
  `--apply` refuses one (`review.strict-paths`), and an existing record is unused (validation never
  reads `plumb.notlinks`).

| # | Occurrence | Outcome |
|---|---|---|
| U1 | `` `docs/retired.md` ``, no file under any reading | unresolved, hint `null` (no corpus path close enough) |
| U2 | `` `README.md` ``, root `README.md` excluded | silent (one reading outside the domain) |
| U3 | `` `src/main.rs` `` with `include = ["**/*.md"]` | silent |
| U4 | `` `../../../../../x.md` `` from F | silent (leaves the root) |
| U5 | `` `Docs/Decisions.md` `` (case differs) | unresolved (byte-exact), hint `docs/decisions.md` |
| U6 | `` `100%25.md` `` | unresolved (decoded `100%.md`) |
| U7 | `` `a%2Fb.md` `` | silent (a decoded `/`) |
| U8 | `` `./docs/policies.md` `` in F, only the root has it | unresolved (C2: file directory only) |
| U9 | U1 twice in one section | two entries; one record dismisses both |
| U10 | U1 + occurrence marker naming a document | unresolved; marker per 003 |
| U11 | a path naming only an ID-less corpus file | silent (the file exists) |
| U12 | U1 in a file without a usable ID | nothing |
| U13 | U1 with `unresolved_paths = "finding"` | `path.unresolved`; `notlink` refuses |
| U14 | P7 with `unresolved_paths = "finding"` | `path.ambiguous` |
| U15 | `` `8.2` `` in a root file with `include = ["**"]` (core test) | unresolved (it is a path: a reading in the domain) |

### US3: key bindings

**Rule.** At a key token, if a numbering whose pattern matches it binds a region containing the
token, only the numberings with the innermost such regions are read there; otherwise 0.1.4's
resolution is unchanged.

- **FR-020**: A numbering MAY declare `binds`, a non-empty list of distinct entries: a glob,
  `type:<doc_type>`, `doc:<doc-id>` or `doc:<doc-id>#<anchor>`. Empty, repeated or malformed
  entries are schema errors (exit 3); an undeclared type is `unknown-doc-type`.
- **FR-021**: An entry's **region** is the matching corpus files (glob, type), the document, or the
  section's range (an anchor declared twice, or an ID that is not a unique document ID, names
  nothing). Region A is **inner** to B at a
  position when both contain it and A is a strict subset of B on the corpus.
- **FR-022**: At a token at position p: let B be the numberings whose pattern matches at p and that
  bind a region containing p. If B is not empty, only the numberings in B owning a containing
  region with no inner containing region of another numbering in B (ties keep all) are read at
  p, at the longest match among them (only those matching at that extent), with 006/FR-033's
  resolution restricted to them (own register's definition first, as
  0.1.4; else the definitions of their registers: one → mention, several → ambiguous, none →
  undefined). If B is empty, 006/FR-033 as 0.1.4. `binds` never changes `scope`; a numbering is
  also read in its bind regions, also where its `scope` does not contain the file.
- **FR-023**: A counting definition (007) is never a citation, whatever the bindings.
- **FR-024**: A `binds` entry with an empty region MUST be the finding `numbering.unknown-bind`
  (error, `plumb.toml` line 1, value the entry; hint the closest document ID or anchor for `doc:`
  entries, `null` for glob and type entries).
- **FR-025**: A numbering MAY set `ambiguous = "finding"`: an ambiguous key with a candidate of
  such a numbering is the finding `citation.ambiguous` (error, at the occurrence). `undefined =
  "finding"` does not imply it.
- **FR-026**: `rename-id` MUST refuse (exit 1, nothing changed, rule `numbering.unknown-bind`) to
  rename an ID or section address named in `binds` (as 007/FR-008).
- **FR-027**: The guide MUST add a `- Binds:` line only for numberings declaring `binds`, and the
  strict-ambiguity line only for numberings with `ambiguous = "finding"`.

| # | Occurrence | Numberings read | Outcome |
|---|---|---|---|
| K1 | `E4` in a policy | `exc` (scope) | key mention of `exceptions-register` |
| K2 | `E4` in `procedure-intake` outside the bound section | `intake-steps` | own definition, nothing reported |
| K3 | `E9` there, not in its list | `intake-steps` | undefined citation of `intake-steps` |
| K4 | `E4` in `#external-references` (bound by `exc`) | `exc` (inner) | key mention of `exceptions-register` |
| K5 | `E6`'s defining token inside `#external-references` | — | definition (FR-023) |
| K6 | `B7` defined by `billing-b-log` and `ops-b-log`, both in scope | both | ambiguous key |
| K7 | K6 with `ambiguous = "finding"` on `ops-b` | both | `citation.ambiguous` |
| K8 | `B8` defined only in `ops-b-log` | both | key mention |
| K9 | two numberings bind overlapping regions, neither inner (core test) | both | tie: both read |
| K10 | two numberings bind the same region (core test) | both | tie |
| K11 | `K1` in a region bound by an `E` numbering (core test) | by scope | unaffected |
| K12 | `E2` in `policies/escalation.md`, outside `intake-steps`' scope, which binds `policies/escalation.md` | `intake-steps` | key mention of `procedure-intake`'s `E2` |
| K13 | `binds = ["doc:procedure-intak"]` | — | `numbering.unknown-bind`, hint `procedure-intake` |
| K14 | `binds = ["archive/**"]`, no such files | — | `numbering.unknown-bind` |
| K15 | no `binds` anywhere | — | 0.1.4's resolution, byte-identical |

### US4: section titles, section numbers, code spans

**Rule.** An anchored section carries its heading title as a name (opt-in), resolved with the
mentioning document's own sections first; section numbers are heading-defined keys; a code span
(opt-in) is a mention when its whole content is an ID, key, name or term.

- **FR-030**: Amending 003/FR-004's "titles" exclusion for a declared source only, an entry of
  `[mentions] names` MAY be `{ headings = true }` with 006's `scope` and
  `case` (at most one). Each anchored section that is a graph node carries one name: its heading's
  rendered text (003 text rules), whitespace runs collapsed, trimmed; when the heading is a counting
  `heading`-form definition of a key, the text after the key minus leading non-alphanumeric
  characters; empty → no name.
- **FR-031**: A heading-title occurrence MUST resolve among all in-scope carriers of its value
  (sections and documents of every name source), dropping a carrier that encloses another
  carrier (a document whose own section carries the same value counts once, as that section); if
  sections of the mentioning document carry
  it, only they count (one → self mention, not reported); otherwise one → a `name` mention;
  several → listed in `ambiguous_names` once per value and candidate set; a heading's own text is
  never a mention of its own title. A set is listed when, for some mentioning file in scope, it is
  that file's candidate set after these rules and has more than one carrier, with one entry per
  source as 0.1.4: the heading source's entry has `field` `#heading`, `documents` `[]` and a new
  optional member `sections` (its section carriers); field sources' entries are unchanged.
- **FR-032**: Section numbers MUST be keys of a numbering with `forms` including `heading`; no new
  rule (006/007 citations, US3 bindings).
- **FR-033**: `[mentions]` MAY set `code_spans = true`: a code span whose content does not resolve
  as a path (no mention, self mention or ambiguous path) MUST be matched for address, key, name,
  heading-title and term mentions as one text whose match covers it whole; position the content's
  start; tie order 006/FR-033 (address > key > name > term). A span matched this way (any
  address, key, name or term match covering the whole content, a key also when undefined or
  ambiguous) is never an unresolved path. Key citations there are citations in every 006 sense.

| # | Occurrence | Outcome |
|---|---|---|
| H1 | "Retention periods" in another document | name mention of `policy-retention#retention` |
| H2 | the same in `policy-retention` | self, not reported |
| H3 | the heading `## Retention periods` itself | not a mention |
| H4 | "Archive rules", the title of sections in two other documents | ambiguous name, field `#heading` |
| H5 | "Exceptions", the title of two sections of the mentioning document | ambiguous |
| H6 | text of an unanchored heading | nothing (no name) |
| H7 | `## 8.2 Storage limits` defining `8.2` | title "Storage limits" |
| H8 | `## ADR-12: Use one database` defining `ADR-12` | title "Use one database" |
| H9 | `## ADR-13` defining `ADR-13` | no name |
| H10 | "§8.2" in the document defining `8.2` | its own definition (006) |
| H11 | "section 8.2" elsewhere, three specs define `8.2` | ambiguous key (006) |
| H12 | a title equal to another document's name value | ambiguous (two items) |
| H13 | a title equal to a document ID | address mention (006/FR-033 tie order) |
| H14 | "Retention periods" elsewhere, also the `names` value of `policy-retention` | name mention of `policy-retention#retention` (the enclosing document drops) |
| S1 | `` `rule-payment-terms` `` | address mention |
| S2 | `` `see ADR-12` `` / `` `ADR-12a` `` | nothing |
| S3 | `` ` ADR-12 ` `` | key citation |
| S4 | `` `Billing API` `` | name mention |
| S5 | `` `docs/decisions.md` `` | path only (US1) |
| S6 | `` `8.2` ``, no file of that path, `include = ["**"]` (core test) | key citation (never an unresolved path) |
| S7 | `` `<!-- plumb:mention x -->` `` | nothing (content) |
| S8 | S1–S4 without `code_spans` | nothing (0.1.4) |
| S9 | `` `ADR-404` `` (undefined) with `undefined = "finding"` (core test) | `citation.undefined` |
| S10 | `` `9.9` ``, undefined section number, `include = ["**"]` (core test) | undefined citation only, no unresolved path |

### Cross-cutting

- **FR-040**: This requirement replaces 007/FR-030 for advisory mention output. For a schema without `unresolved_paths`, `binds`, `ambiguous`, `headings` and
  `code_spans`, every output of `validate`, `check`, `lock`, `stale`, `graph`, `view`, `ack`,
  `escalate`, `link`, `rename-id`, `coverage`, `guide`, `plugin`, the stop hook and their MCP tools
  MUST be byte-identical to 0.1.6's (apart from the release version), with identical exit codes.
  Advisory mention output (`mentions`, `status`, hook lists, `impact`/`requirements` mention lists,
  review lines) changes only in these classes: C1 percent-decoding (FR-001); C2 `./`/`../` paths
  read from the file's directory only (FR-001); C3 the self tie (FR-004); C4 unresolved paths
  (FR-011); C5 occurrence markers selecting a path candidate (FR-003); C6 outer path roots as
  readings (FR-006); and fields derived from them (counts, `status` next step, unused markers and
  unused not-a-link records). CHANGELOG upgrade step: run `plumb mentions`; resolve ambiguities
  with `/`, `./` or an occurrence marker; fix or record unresolved paths; review unused records
  before `plumb notlink --prune`.
- **FR-041**: New JSON members (`ambiguous_paths`, `unresolved_paths`, their counts and status
  counts, hook lists, `ambiguous_names[].sections`) MUST be additive and omitted when empty or
  zero; rule-code enumerations gain `path.unresolved`, `path.ambiguous`, `citation.ambiguous`,
  `numbering.unknown-bind`; format stays 1.
- **FR-042**: The guide MUST stay byte-identical for schemas without new keys (the 007 path-roots
  text included) and add text only for declared keys (US2 strict paths, US3, US4).
- **FR-043**: All behaviour MUST be deterministic (sorted output, independent of enumeration order
  and threads); no LLM, embeddings, fuzzy matching, result-affecting heuristics, git, network or
  service; hints are advisory.
- **FR-044**: Performance budgets and the 3% instruction-count gate are unchanged; new benchmark
  cases cover path readings with roots and the domain test, `binds`, heading titles and code spans.
- **FR-045**: Fixtures MUST be synthetic (Principle VII), with hand-written truth sets and a broken
  variant for every new finding; every new schema error has a test. Docs and a 0.1.7 CHANGELOG
  entry cover every key, rule and FR-040 class, that 0.1.6 rejects a schema using a new key
  (`unknown-key`) and reports a `path:` not-a-link record as malformed.
- **FR-046**: Text shipped in 0.1.6 that the delivered stories make incomplete MUST be updated,
  and the tests pinning it kept green: the user-level skills `relate`, `edit` and `onboard` say
  that `plumb mentions` also lists ambiguous paths (resolve with `/`, `./` or a mention marker in
  the same block) and unresolved paths (correct the path, or `plumb notlink <from> path: --text
  <text> --reason <why>`), name the new schema keys (`binds`, `ambiguous`, `{ headings = true }`,
  `code_spans`, `unresolved_paths`), and say a review line of kind `unresolved` can only be
  rejected; `docs/onboarding.md` stays equal to the `onboard` skill; `docs/mentions.md` states
  the 008 rules in place of the statements they make false. Every command that shipped text or
  the new `link_command`/`notlink_command` fields contain MUST pass `plumb check`. The passages
  the skills share with `plumb guide` (the review-line steps, FR-042) are not changed.

### Out of scope (feature boundaries)

- Any functionality beyond the four gaps and FR-046's text updates.
- Changes to the review-line steps the skills share with `plumb guide` (FR-042).
- The `plumb init` walk (009): corpus-domain checks (FR-010) use discovery's rule without
  changing how `plumb init` walks the tree.

### Key Entities

- **Ambiguous path**: location, mentioning item, text, candidates.
- **Unresolved path**: location, mentioning item, text, status, hint, notlink command.
- **Numbering** (extended): `binds`, `ambiguous`. **Name source** (extended): `{ headings = true }`.
- **Mentions config** (extended): `unresolved_paths`, `code_spans`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Measured on one synthetic fixture per story (`tests/fixtures/resolution-paths/` for US1 and US2,
`resolution-keys/`, `resolution-titles/`), each planting its table's rows not marked a core test,
with a hand-written truth set; "the `none` variant" is a fixture's schema without any new key.

- **SC-001** (US1): 100% of planted path rows have their truth-set outcome; 0 paths dropped as self
  mentions while another reading names a candidate (unless a marker selects the file).
- **SC-002** (US2): 100% of planted dangling paths are listed; 0 paths to excluded, non-corpus or
  out-of-root files are; with `unresolved_paths = "finding"` exactly those and the self ties are
  findings and `lock` refuses.
- **SC-003** (US3): 100% of planted key rows have their truth-set outcome with `binds`; the `none`
  variant gives 0.1.4's key outcomes.
- **SC-004** (US4): title, section-number and code-span outcomes equal the truth set; the `none`
  variant has no title or code-span mention.
- **SC-005** (no regression): every pre-008 fixture gives byte-identical `validate`, `graph`,
  `lock` and `guide` output, and `mentions --all` and `status` output apart from the listed FR-040
  occurrences (guard test, 0 unlisted differences); every other existing test passes apart from the
  listed ones.
- **SC-006** (edge cases): every row of the four tables is a test asserting its outcome.
- **SC-007** (determinism and budget): outputs byte-identical across varied file order and 1/8
  threads; the instruction-count gate passes.
- **SC-008** (shipped text): every 0.1.6 skill and doc statement about mentions that 008 makes
  false is corrected (0 remaining, reviewed against `docs/mentions.md`'s replaced statements);
  `docs/onboarding.md` equals the `onboard` skill; 100% of commands in shipped text and in the
  new command fields pass `plumb check`; the end-to-end agent-ready test's mention summaries
  are either unchanged or changed only by a listed FR-040 occurrence.

## Assumptions

- Scope is the four gaps; see Out of scope.
- Ranking is declared, not inferred: the file's directory first (markdown, 006), path roots
  (declared, 007), the corpus root last (006). A root-meant path inside a sub-project that has a
  same-named file resolves to the sub-project file unless the author writes `/x` or adds an
  occurrence marker.
- plumb sees only corpus files and corpus patterns; excluded and non-corpus files are never
  candidates and never reported.
- Only anchored sections carry titles (001 addresses); anchoring is the author's filter.
- Bindings live in the schema (Principle II), with 007's address forms, guarded by `rename-id`.
- Risk checked first, before any code change: the end-to-end agent-ready test (009) asserts exact
  mention summaries (`0 unlinked mentions (12 linked, 0 marked, 1 not a link)` and others); a
  C1–C6 occurrence in its corpus changes them. The survey lists every such occurrence, and a
  changed summary is updated by the story that causes it.
- Delivery contract (engineer, 2026-12-02): build-review loop with a review at every story
  checkpoint; after the final review passes and CI is green, merge to main, release v0.1.7
  (test-install from the release) and run the A/B test in parallel; then stop and report.

### Out of scope

- Reading prose; heading slugs; built-in section-number grammar.
- Declared references choosing among path, key or name candidates; a common algorithm across
  mention kinds.
- Review lines for ambiguities; bindings for name sources; file-system probing outside discovery.
- New commands or mention kinds.
