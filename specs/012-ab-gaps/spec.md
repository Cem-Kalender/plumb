# Feature Specification: 0.1.10 gaps from the 0.1.9 trial (anchoring, local keys, paths, generated files, superseded entries)

**Feature Branch**: `012-ab-gaps`

**Created**: 2026-12-08

**Status**: Clarified 2026-12-08 (session answers under the owner's autonomous mandate)

**Input**: Owner-approved brief (2026-12-08): "Spec 012: shortcomings from the 0.1.9 trial". An
agent ran plumb 0.1.9 on a confidential 624-file client knowledge base; no client content enters
the repository, every example below is synthetic. Base: main at c1d5710 (0.1.9). Target version
0.1.10.

## Overview

The 0.1.9 trial found five shortcomings. Each gets one general, deterministic rule stated on
structure (no word lists, any language), an edge-case table with one hand-written test per row,
and output an agent can act on without guessing. Constitution I–VIII apply unchanged
(determinism, schema as single source, fail loudly, JSON carries everything the text shows,
explicit over inferred, budgets: a single-file command under 200 ms and others under 2 s at
2,000 files, bench gate `ir` 3%).

Evidence (numbers only, from the trial):

- Anchoring a heading moved the mentions inside its section from `doc` to `doc#anchor`; the
  not-a-link records keyed on `doc` stopped matching, became unused and were pruned: 12, then 3
  more decisions lost in one run. With `{ headings = true }`, anchoring common chapter headings
  created 108 false name mentions at once; heading-name precision was about 4 in 40.
- Short keys (`B1`, `E2`, `K3`) are also used as a document's own labels (plan steps, list
  items, work-item headings, option labels, example numbers); over 130 key mentions had to be
  rejected one by one.
- The nearest-file rule read "the `CLAUDE.md` in the repository root" as the nearest
  `CLAUDE.md` (4 wrong bulk accepts); a marker after a table row's closing `|` was ignored, and a
  marker naming a file that is no candidate did nothing, silently.
- plumb wrote reference markers into generated files; the next regeneration dropped them with
  no warning.
- A hard reference to a superseded register entry went unnoticed; the agent needed `grep`.

Stories:

- **US1** (P1) Anchoring keeps every decision and reports every change it causes in mention
  state.
- **US2** (P1) Heading titles cannot flood the corpus with name mentions.
- **US3** (P1) A document's own key labels are not citations of a register.
- **US4** (P2) A path with several candidate files is reported, not guessed; markers in table
  rows work; a marker can name the meant file; a stray marker is reported.
- **US5** (P2) Generated files are read but never written.
- **US6** (P2) Superseded items are declared explicitly and every hard reference to one is
  reported with its replacement.

**Users**: AI agents (primary), schema authors, human reviewers, CI.

**Terms** (in addition to 001–011's):

- **Occurrence**: one place `plumb mentions --all` lists: a mention (any status), an undefined
  citation, an unresolved path or an ambiguous path.
- **Contains**: node A contains node B when A is B or encloses it: a document contains its
  sections and entries, a section its subsections and the entries in it (001's containment,
  `Document::containers`).
- **Mention state**: every list of `plumb mentions --all --format json` over the whole corpus:
  `entries`, `undefined`, `unresolved_paths`, `ambiguous_paths`, `ambiguous_names`,
  `unused_markers`, `unused_notlinks` (and, from 0.1.10, `local_keys`, `common_names`).
- **Defining shape**: a top-level non-header table row, a top-level list item's first text, or a
  heading of level 2–6 (006's three default defining forms, `numbering::block_form`), whose
  rendered text starts with a key by 006's definition rule.

## Clarifications

### Session 2026-12-08

- Q: When anchoring moves mentions from a document into a new section, should decisions survive because a document-level record covers its sections (containment), or should `plumb anchor` rewrite the affected records (migration)? → A: Containment: a record covers every occurrence whose mentioning item its `from` contains and whose mentioned item its `to` contains, as a declared reference links by containment; no writer of `plumb.notlinks` in `anchor`, and hand-written anchors, `rename-id` and merges keep decisions too (FR-001–FR-003) (recommended; chosen by the session under the owner's autonomous mandate)
- Q: When two readings of a written path name different corpus files, should plumb keep the nearest, let a declared path root win over the corpus root, or report the path as ambiguous? → A: Report it as ambiguous with every candidate; a link or image destination is still read from the file's directory first, as Markdown resolves it; path roots keep adding readings but decide nothing alone (FR-030) (recommended; chosen by the session under the owner's autonomous mandate)
- Q: How is an item declared superseded, and which references to it are reported? → A: A reference type role `replaces = true` only (no numbering status field: plumb reads no named table columns and infers nothing from words); a hard reference to a superseded node is the error finding `ref.superseded` naming the replacements, a soft one is never a finding but shows the status in `impact`, `requirements` and `graph` (FR-050–FR-054) (recommended; chosen by the session under the owner's autonomous mandate)
- Q: Which rules stop anchoring from flooding the corpus with heading-name mentions: the common-name report (D² > N) with a `quiet_names` setting, the anchor's report, a structural title-uniqueness rule, or all three? → A: All three: a title names its section only when no other heading (anchored or not) has that title (FR-010), common names are reported with `quiet_names` as the explicit fix (FR-011, FR-012), and the anchor result reports the title's name status and every mention change (FR-004, FR-013) (recommended; chosen by the session under the owner's autonomous mandate)
- Q: Where does a key written as a document's own label stop being a citation: in the enclosing section only, or in the whole document, and which shapes define such a label? → A: The whole document (plan steps and log entries are cited across sections); the shapes are 006's three default defining forms (table row, list item, heading), whatever the numbering's `forms`; only documents that are a register of no numbering; an explicit `binds` wins (FR-020–FR-022) (recommended; chosen by the session under the owner's autonomous mandate)
- Q: Should plumb markers already present in a generated file be a validation error or only an advisory note? → A: An error finding, `generated.marker` (fail loudly: a regeneration silently drops the reference, and `plumb lock` must not record it as durable); a generator that writes plumb markers itself is out of scope, its output is not listed in `generated` (FR-043) (recommended; chosen by the session under the owner's autonomous mandate)
- Q: Should `plumb anchor` always report its mention changes, or only when asked for a preview? → A: Always, in `mention_changes` of every anchored or already-anchored result, plus `--dry-run` (MCP `dry_run`) to see the same report before anything is written (FR-004, FR-005) (recommended; chosen by the session under the owner's autonomous mandate)
- Q: Should a mention marker that names a file no path in its block can name be a validation finding or an advisory listing? → A: Advisory, as every mention marker is (never a finding, never blocks `lock`), but loud: listed with reason `not-a-candidate` in every listing mode of `plumb mentions`, not only `--all`, and in the post-edit hook (FR-033) (recommended; chosen by the session under the owner's autonomous mandate)
- Q: When `rename-id` would rewrite a reference inside a generated file, should it refuse, or rewrite every other file and list the generated ones? → A: Refuse with `generated.file` and nothing written, listing the generated files; the fix is to change the generator's source, regenerate, then rename (a partial rename would leave the corpus failing validation) (FR-042) (recommended; chosen by the session under the owner's autonomous mandate)
- Q: Does the common rule (D² > N) apply to every name, or only to section titles? → A: To every name, field values included: the rule measures review load, which does not depend on where the name comes from; one rule and one `quiet_names` setting for both (FR-011, FR-012) (recommended; chosen by the session under the owner's autonomous mandate)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Anchoring keeps every decision and says what it changed (Priority: P1)

As an agent running the discover loop, I anchor sections often, sometimes only to record a
rejection. Anchoring must never reopen a mention I decided, and `plumb anchor` must tell me
every change it causes in mention state, before I commit to it if I want.

**Why this priority**: lost decisions cost a full re-review and make plumb's state untrustworthy;
the discover skill makes anchoring the most frequent write.

**Independent Test**: on fixture `ab012-anchor`, every D row of the US1 table.

**Acceptance Scenarios**:

1. **Given** a not-a-link record keyed on document `note-ferry` for the text `note-quay` written
   under the unanchored heading `## Crossing`, **When** `plumb anchor note-ferry Crossing` runs,
   **Then** the occurrence's mentioning item is `note-ferry#crossing`, its status stays
   `dismissed`, the record is not unused, and the result lists the occurrence under
   `mention_changes.changed`.
2. **Given** the same corpus, **When** `plumb anchor note-ferry Crossing --dry-run` runs,
   **Then** nothing is written and the result holds the same `mention_changes` as the write
   would.

### User Story 2 - Heading titles cannot flood the corpus (Priority: P1)

As an agent with `{ headings = true }`, I anchor a chapter heading such as `## Requirements`
that many documents share. That must not turn every "Requirements" in the corpus into a mention;
a title that names one section only is still matched, and a name that is too common to review
one by one is reported with the setting that quiets it.

**Why this priority**: 108 false mentions from one anchoring session; 4 in 40 precision.

**Independent Test**: on fixture `ab012-titles`, every H row.

**Acceptance Scenarios**:

1. **Given** two documents each with `## Requirements`, one anchored, **When** `plumb mentions`
   runs, **Then** no text "Requirements" is a mention and `ambiguous_names` does not list it.
2. **Given** a unique anchored `## Layout` whose title is open-mentioned in 4 of 9 documents,
   **Then** `plumb mentions` lists it in `common_names` with the `quiet_names` line to paste.

### User Story 3 - A document's own key labels are not citations (Priority: P1)

As an agent, I see `B1` in a plan's step list "- B1. Gather data" reported as a citation of
decision `B1` of the register, and every later "after B1" in that plan too. A document that
writes a key in a defining shape uses it as its own label: none of its occurrences in that
document are citations, and plumb says so.

**Why this priority**: over 130 false key mentions in the trial.

**Independent Test**: on fixture `ab012-keys`, every K row.

**Acceptance Scenarios**:

1. **Given** `notes/plan.md` (not a register) with "- B1. Gather data" and "after B1 we merge",
   **When** `plumb mentions` runs, **Then** neither `B1` is a key mention, and `local_keys`
   lists `B1` in `notes/plan.md` with 2 occurrences and the numbering `dec`.

### User Story 4 - Several candidate files are reported, not guessed (Priority: P2)

As an agent, I see `` `CLAUDE.md` `` in `svc/guide.md` resolved to `svc/CLAUDE.md` although
the text means the root one. A path that two files can be read as must be reported as
ambiguous with both candidates; I write `/CLAUDE.md`, `./CLAUDE.md` or a marker. A marker at
the end of a table row counts, a marker can name the meant file even when no reading reaches
it, and a marker naming a file no path in its block can name is reported.

**Why this priority**: wrong bulk accepts are silent errors in the graph; the fixes are
explicit and cheap.

**Independent Test**: on fixture `ab012-paths`, every PA row.

**Acceptance Scenarios**:

1. **Given** `CLAUDE.md` and `svc/CLAUDE.md`, **When** `svc/guide.md` writes `` `CLAUDE.md` ``,
   **Then** it is an ambiguous path with both candidates; `` `/CLAUDE.md` `` is a mention of
   the root file.
2. **Given** a table row `` | `README.md` | deploy notes | <!-- plumb:mention dep-readme --> ``
   in `docs/ops.md`, **Then** the marker selects `deploy/README.md` and the path is a marked
   mention of `dep-readme`.

### User Story 5 - Generated files are read, never written (Priority: P2)

As a schema author, I declare `[corpus] generated = ["api/**"]`. plumb reads those files (their
IDs, definitions, references and mentions count) but never writes into them: `link`, `anchor`,
`mentions --apply`, `rename-id`, `new`, `adopt` and `plugin` refuse or skip them with a clear
message, `validate` reports plumb markers already in them, and the post-edit hook tells an agent
that edits one that a regeneration will overwrite the edit.

**Why this priority**: silent loss of declared references on regeneration.

**Independent Test**: on fixture `ab012-generated`, every G row.

**Acceptance Scenarios**:

1. **Given** `generated = ["api/**"]`, **When** `plumb link api-orders see-also note-ferry` runs,
   **Then** it is refused with `generated.file`, exit 1, nothing written.

### User Story 6 - Superseded items are declared and every hard reference to one is reported (Priority: P2)

As a schema author, I declare a reference type that states replacement (`replaces = true`), and
write `reg-dec@B3 supersedes reg-dec@B1`. Every hard reference to `reg-dec@B1` is then a
finding naming `reg-dec@B3`; `impact`, `requirements` and `graph` show the status.

**Why this priority**: a hard dependency on a rule no longer in force is a real inconsistency
plumb could not see.

**Independent Test**: on fixture `ab012-superseded`, every S row.

**Acceptance Scenarios**:

1. **Given** `note-ferry requires reg-dec@B1` and `reg-dec@B3 supersedes reg-dec@B1`, **When**
   `plumb validate` runs, **Then** it reports `ref.superseded` at the reference, suggestion
   `reg-dec@B3`, exit 1.

### Edge Cases

Every story's table below is its edge-case list; each row has one hand-written test named after
it (`d01_…`, `h01_…`, `k01_…`, `pa01_…`, `g01_…`, `s01_…`), written before the implementation.

## Requirements *(mandatory)*

"001/FR-0xx" … "011/FR-0xx" refer to earlier specs; every earlier requirement stays in force
unless a requirement here replaces it by name.

### US1: decisions survive anchoring; anchor reports its mention changes

**Rule.** A not-a-link record covers by containment, as a declared reference links by
containment (003 FR-005); `plumb anchor` reports the difference its marker makes to the mention
state.

- **FR-001** A mention record of `plumb.notlinks` (`from` F, `to` T, `text` X) applies to every
  current occurrence with text X whose mentioning item F contains and whose mentioned item T
  contains; when T is `<numbering>:<key>` or `path:` the occurrence's `to` must equal it. It
  makes such an occurrence `dismissed` when the occurrence is neither linked nor marked (status
  order unchanged: linked, marked, dismissed, unlinked).
  Containment, not migration: `plumb anchor` writes no record, and decisions also survive anchors
  written by hand, `rename-id` and merges.
- **FR-002** A record is **used** when it applies to at least one current occurrence that is not
  linked or marked; `unused_notlinks` and `plumb notlink --prune` follow this. Two records that
  apply to one occurrence are both used. Related records (010 D2) are unchanged: they already
  apply by containment, so anchoring never changes `plumb related`'s exclusions.
- **FR-003** `plumb notlink <from> <to> --text <x>` (CLI and MCP) considers the current
  occurrences with text x whose mentioning item `from` contains and whose mentioned item `to`
  contains (FR-001). It writes the record when one of them is unlinked; otherwise it refuses
  with `notlink.already-dismissed` when one of them is dismissed, `notlink.not-unlinked` when
  all of them are linked or marked, and `notlink.no-mention` when there are none (the 006 codes,
  their order unchanged). So `from` may be a document whose sections hold the occurrences.
  `--review` lines and `--apply` keep exact keys (a line is the key of the occurrences it lists).
- **FR-004** `plumb anchor` (CLI and MCP) returns `mention_changes` whenever it plans a marker or
  reports an existing anchor (never on refusal): the difference between the mention state before
  and after the write, over the whole corpus, as three lists of the lists' elements in
  `plumb mentions --all --format json` form: `added` (in the state after, not before),
  `removed` (before, not after) and `changed` (an element at the same place, path, line and
  column, in after-write coordinates, whose mentioning item, mentioned item, text or status
  differs), each element tagged with the list it belongs to; plus `counts` (added by status,
  removed, changed, and of the changed how many only moved their mentioning item). Positions are
  after the write: a line of the anchored file below the new marker line is one more than before.
  An existing anchor gives empty lists.
- **FR-005** `--dry-run` (CLI) and `dry_run: true` (MCP): plan, validate and report exactly as
  the write would, write nothing; the result has `created: false`, `dry_run: true`, the address
  and marker line the write would give. Refusals are the same as without it.
- **FR-006** The text output of `plumb anchor` adds, after the anchored line: one count line
  (built from `mention_changes.counts`), one line per removed occurrence and per changed
  occurrence whose status, mentioned item or text changed, and, for added occurrences, one line
  per (mentioned item, kind, status) with its count and the number of documents. JSON carries
  every element.
- **FR-007** `plumb anchor` reads `plumb.notlinks` as an advisory reader (006 FR-025 (b)): a
  malformed line makes the result incomplete (`complete: false`, `notlinks_problems`), the exit
  code and the write unchanged.
- **FR-008** The `discover` skill says: anchoring keeps every decision; read
  `mention_changes`, or run `--dry-run` first; a rejection of a whole document pair is recorded
  with document addresses. Every shipped skill stays under the 9,000-character body cap.
- **FR-009** `plumb anchor` stays under 200 ms at 2,000 files (`anchor_2000`), byte-identical
  across runs and thread counts.

Fixture `ab012-anchor`: `notes/ferry.md` (`note-ferry`: head text, unanchored `## Crossing`,
anchored `## Fares` with unanchored `### Night fares`), `notes/quay.md` (`note-quay`),
`notes/pier.md` (`note-pier`), `regs/decisions.md` (`reg-dec`, numbering `dec` pattern
`B[1-9][0-9]*`, a decision table B1, B2 under unanchored `## Log`, `## Rules` anchored `rules`
after it). Every record is written by `plumb notlink` on 0.1.10 before the anchor unless a row
says it is an existing (0.1.9) record.

| Row | Situation | Expected |
|-----|-----------|----------|
| D1 | record (`note-ferry`, `note-quay`, `note-quay`); the text `note-quay` written under `## Crossing`; `plumb anchor note-ferry Crossing` | occurrence `note-ferry#crossing` → `note-quay`, `dismissed`; record not in `unused_notlinks`; `plumb notlink --prune` prunes nothing; `changed` holds it (source `note-ferry` → `note-ferry#crossing`, status `dismissed` both) |
| D2 | record (`note-quay`, `reg-dec`, `B2`); `note-quay` cites `B2`; `plumb anchor reg-dec Log` | target `reg-dec#log`, `dismissed`; `changed` holds it (target `reg-dec` → `reg-dec#log`) |
| D3 | record (`note-ferry`, `reg-dec`, `B2`); `B2` written under `## Crossing`; both anchors of D1 and D2 | `note-ferry#crossing` → `reg-dec#log`, `dismissed` |
| D4 | record (`note-ferry#fares`, `note-quay`, `note-quay`); text under `### Night fares`; `plumb anchor note-ferry "Night fares"` | source `note-ferry#night-fares`, `dismissed` (the section contains its subsection) |
| D5 | record (`note-ferry#fares`, `note-quay`, `note-quay`); the text under `## Crossing` | `unlinked` before and after anchoring `Crossing` (a sibling is not contained) |
| D6 | existing record (`note-ferry`, `note-quay`, `note-quay`); the text also under anchored `## Fares` (0.1.9: unlinked) | `dismissed` in 0.1.10 (the document contains the section) |
| D7 | record (`note-ferry`, `dec:B9`, `B9`), undefined `B9` under `## Crossing`; anchor `Crossing` | the undefined citation stays `dismissed`; `changed` holds it in list `undefined` |
| D8 | record (`note-ferry`, `path:`, `old.md`), unresolved `` `old.md` `` under `## Crossing`; anchor `Crossing` | the unresolved path stays `dismissed` |
| D9 | `plumb notlink note-ferry note-quay --text note-quay --reason r`, the only occurrence under anchored `## Fares` | record written with `from` `note-ferry`; the occurrence `dismissed` |
| D10 | D9 again | `notlink.already-dismissed`, exit 1 |
| D11 | `plumb notlink note-ferry#crossing note-quay --text note-quay --reason r` (after D1's anchor), the only occurrence under `## Fares` | `notlink.no-mention`, exit 1 |
| D12 | `dec` with `entries = true`; existing record (`note-quay`, `reg-dec`, `B1`); `note-quay` cites `B1` (target `reg-dec@B1`) | `dismissed` (the document contains its entry) |
| D13 | related record (`note-ferry`, `note-quay`, `kind: related`); `note-quay` shares rare words with `## Crossing`; anchor `Crossing` | `plumb related note-ferry#crossing` lists no segment of `note-quay`; they are counted in `excluded.notlinked` (as for `note-ferry` before the anchor) |
| D14 | D1's anchor, `[mentions]` without `headings` | `added` and `removed` empty; `changed` exactly the occurrences under `## Crossing`, each line one more than before; `counts.moved` equals their number |
| D15 | `names = [{ headings = true }]`; title `Crossing` unique; `note-quay` writes "Crossing" twice; anchor `Crossing` | `added`: 2 `name` mentions `note-quay` → `note-ferry#crossing`, `unlinked`; `counts.added.unlinked` 2 |
| D16 | D15 plus `note-pier` with frontmatter `code: Crossing` (`names` includes `code`); `note-quay`'s "Crossing" before the anchor are name mentions of `note-pier` | after: `removed` holds both `note-pier` mentions; `ambiguous_names` gains the value `Crossing` (as `mentions --all` lists it after the write), in `added` |
| D17 | `note-quay` cites `B1` (no records); `plumb anchor reg-dec Log` | `changed`: target `reg-dec` → `reg-dec#log`, status unchanged |
| D18 | `note-quay` declares `see-also reg-dec#rules` and cites `B1` (`linked`: the reference names a node inside the target `reg-dec`); anchor `Log` | `changed`: target `reg-dec#log`, status `linked` → `unlinked` |
| D19 | D15 with `--dry-run` | file bytes unchanged; `created: false`, `dry_run: true`, address `note-ferry#crossing`, the line the marker would have; `mention_changes` equal to D15's |
| D20 | `plumb anchor note-ferry Fares --dry-run` (already anchored) | `created: false`, `dry_run: true`, `mention_changes` with empty lists, exit 0 |
| D21 | a scope with two `## Crossing` headings | `anchor.ambiguous-heading`, exit 1, no `mention_changes` member |
| D22 | `dec` with `sections = ["reg-dec#log"]` (before: `numbering.unknown-section`, no definitions); `note-quay` cites `B1`, `B2`, and `B3`, which `## Pending` (outside `Log`) defines; anchor `Log` | `B1`, `B2`: `removed` from `undefined`, `added` as key mentions of `reg-dec#log`; `B3` stays undefined (no change listed) |
| D23 | D1 with a malformed line in `plumb.notlinks` | marker written, exit 0, `complete: false`, `notlinks_problems` lists the line, `mention_changes` present |
| D24 | MCP `anchor` with `dry_run: true` for D19 | `result` equal to the CLI's JSON `result` |

### US2: heading titles that cannot flood

**Rule.** A heading title names its section only when no other heading of the corpus has that
title; a name whose open mentions reach more than √N documents is reported with the explicit
setting that quiets it.
All three parts hold together: uniqueness (FR-010) removes the titles shared by several
headings, the common-name report (FR-011, FR-012) the remaining ones the corpus writes
everywhere, and the anchor result (FR-004, FR-013) shows both at the moment of anchoring.

- **FR-010** With `{ headings = true }`, an anchored section carries its title (008 FR-030) as a
  name only when no other heading has the same title: every top-level heading of level 2–6
  (001's section rule, anchored or not) of every document with a usable, unambiguous ID counts,
  its title computed by 008's rule (`heading_names::title`, a counting `heading`-form key
  removed), compared under the `{ headings = true }` entry's `case` (`exact`: byte-equal;
  `ignore`: folded as names are). A title that two or more headings have is no name: no mention,
  and no heading entry in `ambiguous_names`. Field names, 008's resolution rules 1–3 among the
  remaining carriers, and level-1 or nested headings (never counted) are otherwise unchanged.
- **FR-011** A name (a field value of `[mentions] names` or a section title) is **common** when
  the documents holding an open (`unlinked`) name mention of it, D, satisfy D² > N, N the scanned
  documents (011 FR-020's rule, counted per mentioned item and carried value). `plumb mentions`
  (every listing mode, narrowed as 011 FR-023) lists them in `common_names` (omitted when empty)
  with `name` (the value as carried), `field` (the field name, or `#heading`), `names` (the
  mentioned item's address), `documents` (D), `scanned` (N), `mentions` (open mentions), sorted
  by D descending, then `name`, then `names`; text: one line per name, then the line naming the
  `[mentions]` table and the line `quiet_names = [...]` (existing entries first, then the common
  names in list order), as 011 FR-021 for terms. Advisory only.
- **FR-012** `[mentions] quiet_names = ["<value>", ...]` (optional, default empty): a name whose
  carried value equals an entry, under the carrying source's `case` (`exact`: byte-equal;
  `ignore`: folded), produces no name mention in any status and is never common; the scanner
  still matches it (it consumes its text, so a shorter name or term inside it is not reported)
  and it stays a name for every other rule (ambiguity, 008's resolution). Schema errors (exit 3):
  not a list of strings or an entry empty after whitespace collapsing (`invalid-value`), the key
  without any `names` entry (`quiet-names-without-names`), two byte-equal entries
  (`duplicate-quiet-name`). An entry that no item carries under any source's case rule is the
  finding `quiet-name.unknown` (error, at `plumb.toml` on the line of the `quiet_names` key,
  value the entry, suggestion the closest carried value), as 011's `quiet-term.unknown`.
- **FR-013** `plumb anchor` with `{ headings = true }` adds `title_name` to a created or dry-run
  result: `title` (the title), `carries_name` (FR-010), `headings` (the number of headings with
  that title, this one included), and when it carries a name, `documents`, `scanned` and
  `common` (FR-011 after the write); the text adds one line, and the `quiet_names` line when
  `common`.
- **FR-014** `plumb guide` states FR-010 in the mentions section when headings are on and lists
  `quiet_names` when set; docs/mentions.md and the example schema describe both.

Fixture `ab012-titles` (N = 9 documents with usable IDs unless a row says otherwise),
`names = ["code", { headings = true }]`.

| Row | Situation | Expected |
|-----|-----------|----------|
| H1 | `## Requirements` in `note-a` (anchored by the row) and `note-b` (unanchored); "Requirements" in 5 other notes | no name mention of it; anchor result `title_name.carries_name: false`, `headings: 2`; `mention_changes` lists no added mention |
| H2 | unique `## Retention periods` anchored in `note-a`; "Retention periods" in `note-c` | one `unlinked` name mention `note-c` → `note-a#retention-periods` (as 0.1.9) |
| H3 | `## Scope` anchored in both `note-a` and `note-b` (0.1.9: in `ambiguous_names` with both sections) | no name; `ambiguous_names` has no `#heading` entry for `Scope` |
| H4 | `reg-dec` heading `## B1: Use one database` (a `heading`-form definition of `dec`) and `note-b` heading `## Use one database`, anchored | both titles `Use one database`: no name |
| H5 | `## Scope` (anchored, `note-a`) and `## SCOPE` (`note-b`); heading entry `case = "ignore"` / default `exact` | `ignore`: no name; `exact`: `Scope` is a name of `note-a#scope` |
| H6 | anchored `## Scope` in `note-a`; `> ## Scope` (in a blockquote) in `note-b` | name (a nested heading is not counted) |
| H7 | anchored `## Scope` in `note-a`; `# Scope` (level 1) in `note-b` | name (level 1 is not counted) |
| H8 | anchored unique `## Ferry` in `note-a`; `note-b` has `code: Ferry` | 008 rule 3 unchanged: ambiguous between `note-b` and `note-a#ferry`, listed as in 0.1.9 |
| H9 | anchored `## Scope` in `note-a`; `drafts/x.md` without frontmatter has `## Scope` | name (a file without a usable ID is not counted) |
| H10 | unique anchored `## Layout`; "Layout" open-mentioned in 4 documents (5 mentions) | `common_names` [`Layout`, `#heading`, `note-a#layout`, 4, 9, 5]; text lines and `quiet_names = ["Layout"]` |
| H11 | as H10 in 3 documents | not common (9 = 9) |
| H12 | `note-f` `code: Ferry`, "Ferry" open-mentioned in 4 documents | `common_names` entry with `field` `code`, `names` `note-f` |
| H13 | H10 with `quiet_names = ["Layout"]` | no mention of `note-a#layout` in any status; no `common_names`; a mention marker covering only those occurrences is unused (`covers-nothing`) |
| H14 | `quiet_names = ["layout"]`, heading entry `case = "ignore"` / `exact` | `ignore`: quiets `Layout`; `exact`: no carrier, finding `quiet-name.unknown`, suggestion `Layout`, exit 1 |
| H15 | `quiet_names` with `names = []` or no `names` | schema error `quiet-names-without-names`, exit 3 |
| H16 | `quiet_names = ["Layout", "Layout"]` | schema error `duplicate-quiet-name`, exit 3 |
| H17 | `quiet_names = ["Nope"]` | finding `quiet-name.unknown` at the line of `quiet_names`, suggestion the closest carried value, exit 1 |
| H18 | `quiet_names = "Layout"`, `[1]`, `[""]`, `["  "]` | schema error `invalid-value`, exit 3 |
| H19 | `plumb anchor note-a Layout --dry-run` in H10's corpus before `Layout` is anchored | `title_name` {`Layout`, `carries_name: true`, `headings: 1`, `documents: 4`, `scanned: 9`, `common: true`}; text has the `quiet_names` line |
| H20 | `plumb mentions notes/c.md` where `note-c` holds no open mention of `Layout` / one | not listed / listed with corpus-wide D and N |
| H21 | quiet name `Night fares` (title of `note-a#night-fares`) and title `Fares` of `note-b#fares`; text "Night fares" in `note-c` | no mention of either inside "Night fares" (the quiet match consumes it) |

### US3: a document's own key labels

**Rule.** In a document that is a register of no numbering, a key written in a defining shape is
the document's own label, and no occurrence of it in that document is a citation; an explicit
binding (008 `binds`) wins.

- **FR-020** In a document that is a register of no numbering, a key K of numbering n is a
  **local label** when one of the document's blocks of a defining shape (Terms) starts with K by
  006's definition rule (`numbering::defined_key`: the rendered text, trimmed, starts with a
  match of n's pattern followed by a token boundary; emphasis and a code span around the key are
  fine), K compared under n's case rule. The numbering's `forms` and `sections` do not apply (they
  restrict registers).
- **FR-021** Every occurrence of a local label K of n in that document, the defining ones
  included, is no citation of n: not a key mention, undefined citation or ambiguous key; it
  consumes its text (leftmost-longest, as a key citation would). Keys that are no local label and
  other documents are unchanged.
- **FR-022** Where a numbering whose pattern matches a token binds a region containing it (008
  FR-020–FR-023), the token is resolved by the binding rule and never shadowed.
- **FR-023** `plumb mentions` lists local labels that change a result in `local_keys` (every
  listing mode, narrowed by mentioning document; omitted when empty): one element per
  (document, key under its case rule) for which at least one numbering applies at the document
  (scope, binding or register, 006/008) and matches K: `path`, `document` (ID), `key` (as written
  at its first defining block), `line` (that block's line), `numberings` (those numberings'
  names, sorted), `occurrences` (the occurrences of K in the document, defining ones included);
  sorted by (`path`, `line`, `key`). Text: one line per element, then one line saying how to cite
  the register there instead (bind the document in the numbering's `binds`).
- **FR-024** One rule everywhere: the scanner applies FR-021, so validation's strict findings
  (`citation.undefined`, `citation.ambiguous`), `status` counts, the hooks, `impact` and
  `requirements` mentions, `related` vocabulary, `view` and matched ranges agree.
- **FR-025** `plumb guide` states the rule in each numbering's section; docs/mentions.md
  "Numberings" describes it.

Fixture `ab012-keys`: numbering `dec` (`B[1-9][0-9]*`, register `reg-dec` defining B1–B3 in table
rows), `notes/plan.md` (`note-plan`, no register) unless a row says otherwise.

| Row | Situation | Expected |
|-----|-----------|----------|
| K1 | `note-plan`: "- B1. Gather data" and "after B1 we merge" | no key mention of `B1` in `note-plan`; `local_keys` [`notes/plan.md`, `note-plan`, `B1`, line of the item, [`dec`], 2] |
| K2 | K1 plus "see B2" in `note-plan` | `B2` a key mention of `reg-dec` (unchanged) |
| K3 | `notes/log.md`: `## B2 — Session two` and "B2 closed" | both not citations; `local_keys` entry with 2 occurrences |
| K4 | `notes/options.md`: table row `\| B3 \| option C \|` (not the header) | `B3` local |
| K5 | header row `\| B1 \| B2 \|` only | not a defining shape: `B1`, `B2` cite `reg-dec` |
| K6 | nested list item `  - B1. sub-step` under a top-level item that does not start with a key | not a defining shape: `B1` cites `reg-dec` |
| K7 | "- **B1.** Gather" | local (emphasis is fine) |
| K8 | paragraph "B1 is done." only | not a defining shape: citation |
| K9 | `reg-dec` itself | unchanged (006: its own definitions) |
| K10 | `notes/opts.md` is a register of numbering `opt` (`O[1-9]`) and has "- B1. …" | not a local label (the document is a register): `B1` cites `reg-dec` |
| K11 | K1 with `binds = ["doc:note-plan"]` on `dec` | both occurrences key mentions of `reg-dec` (008 binding); no `local_keys` |
| K12 | "- B9. Extra" in `note-plan` (`B9` undefined); `dec` `undefined = "finding"` | no undefined citation, no `citation.undefined` finding, `validate` exit 0 |
| K13 | `B1` defined by two registers (ambiguous for `note-plan`), `ambiguous = "finding"`; "- B1." in `note-plan` | no `ambiguous_keys` entry for `note-plan`, no `citation.ambiguous` finding |
| K14 | `dec` `case = "ignore"`; "- b1. …" and "B1" in `note-plan` | both local (folded); `key` `b1` |
| K15 | K1; `notes/other.md` cites `B1` | key mention of `reg-dec` (the label is local to `note-plan`) |
| K16 | `dec` `scope = ["regs/**"]` | nothing read in `note-plan` before or after; no `local_keys` |
| K17 | "- B12. …" in `note-plan`; prose "B1" | `B12` local; `B1` cites `reg-dec` (whole tokens) |
| K18 | K1; `plumb related` | `note-plan`'s `B1` occurrences are no vocabulary citations of `B1` |
| K19 | K1; `plumb mentions notes/other.md` | no `local_keys` (narrowed to `note-other`) |
| K20 | K1 with `code_spans = true` and "`B1`" in `note-plan` | not a citation |
| K21 | K1; `plumb status`, post-edit hook for `notes/plan.md` | no `B1` occurrence counted or listed |

### US4: paths with several candidates; markers in rows; naming the meant file

**Rule.** A path names a file only when exactly one candidate remains or a marker says which; a
link or image destination is read from the file's directory first, as Markdown resolves it.
Neither nearness nor a declared path root decides between two files: that would be an inferred
choice.

- **FR-030** For a path occurrence with candidates (008 FR-001–FR-003: readings, files with a
  usable, unambiguous ID, one per file) and no selecting marker: a link or image destination
  whose file-directory reading names a candidate names that candidate; otherwise one candidate is
  a mention (or a self mention) and two or more are an **ambiguous path** (listed with every
  candidate and its `link_command`, `null` for the mentioning file; strict mode: `path.ambiguous`).
  This replaces 008's nearest-candidate step and self tie; readings, path roots, decoding,
  unresolved paths and hints are unchanged.
- **FR-031** An occurrence marker (008 FR-003: a mention marker inline in the path's block) may
  select a candidate or a **suffix match**: a corpus file with a usable, unambiguous ID whose
  path ends with the written path's components (whole components), normalised as
  011 FR-010 does (decoded; the leading `/` and `.` components dropped, `..` resolved or
  dropped). A selected suffix match makes the occurrence a marked (or linked) mention of it,
  also when no reading names any file (the path is then not unresolved). Markers selecting
  different files select none (008).
- **FR-032** A plumb marker after the last cell of a table row, on the row's own line, belongs to
  that row as if written at the end of its last cell: a mention marker is an inline marker of the
  row; a reference or anchor marker there is read as inside the row (an entry's marker in an
  entry row, else `marker.misplaced`). Nothing after a row's last cell is dropped silently.
- **FR-033** A mention marker inline in a block that holds a path occurrence, whose named node is
  in no candidate and no suffix match of any path occurrence of that block, and which covers no
  mention, is unused with the new reason `not-a-candidate` (advisory, never a finding); `plumb mentions` lists such markers
  in every listing mode (not only `--all`), each with `paths` (each path occurrence of the block:
  its text and its candidates' paths), and the post-edit hook lists those of the edited file.
  Other unused markers keep 003's reasons and listing.
- **FR-034** docs/mentions.md "Path resolution" states FR-030–FR-033 and how to write a path:
  from the corpus root with `/`, from the file's directory with `./`, or with a marker; path roots
  still add readings and decide nothing alone.

Fixture `ab012-paths`: `CLAUDE.md` (`agent-root`), `svc/CLAUDE.md` (`agent-svc`), `svc/guide.md`
(`svc-guide`), `README.md` (`doc-root`), `deploy/README.md` (`dep-readme`, section `steps`),
`deploy/runbook.md` (`dep-runbook`), `docs/ops.md` (`doc-ops`), `notes/ferry.md`
(`note-ferry`); every file is in the corpus and has an ID.

| Row | Situation | Expected |
|-----|-----------|----------|
| PA1 | `` `CLAUDE.md` `` in `svc/guide.md` | 0.1.9: mention of `agent-svc`; 0.1.10: ambiguous path, candidates `CLAUDE.md`, `svc/CLAUDE.md` with link commands |
| PA2 | `` `/CLAUDE.md` `` there | mention of `agent-root` |
| PA3 | `` `./CLAUDE.md` `` there | mention of `agent-svc` |
| PA4 | `[rules](CLAUDE.md)` there | mention of `agent-svc` (the link's directory reading) |
| PA5 | `path_roots = [{ dir = "svc", … }]`; `[x](docs/x.md)` in `svc/a/guide.md`; `svc/docs/x.md` and `docs/x.md` exist, `svc/a/docs/x.md` does not | ambiguous path (0.1.9: `svc/docs/x.md`) |
| PA6 | PA5's corpus without `docs/x.md`; `` `docs/x.md` `` in `svc/a/guide.md` | mention of `svc/docs/x.md` (one candidate) |
| PA7 | `` `CLAUDE.md` `` in `svc/CLAUDE.md` | ambiguous path (as 0.1.9's self tie) |
| PA8 | `[x](CLAUDE.md)` in `svc/CLAUDE.md` | self mention, nothing reported (0.1.9: ambiguous) |
| PA9 | PA1 with `<!-- plumb:mention agent-root -->` in the same paragraph | `marked` mention of `agent-root` |
| PA10 | `docs/ops.md`: `` \| `README.md` \| deploy notes \| <!-- plumb:mention dep-readme --> `` | `marked` mention of `dep-readme` (marker after the row read; suffix match selected) |
| PA11 | PA10 with the marker inside the last cell | the same |
| PA12 | PA10 with `<!-- plumb:mention note-ferry -->` | path: `unlinked` mention of `doc-root`; marker in `unused_markers` without `--all`, reason `not-a-candidate`, `paths` [`README.md`: [`README.md`]] |
| PA13 | `\| x \| y \| <!-- plumb:see-also note-ferry -->` in `docs/ops.md` (no entries) | finding `marker.misplaced` at that line (0.1.9: silently ignored) |
| PA14 | `reg` register with `entries = true`: `\| B1 \| text \| <!-- plumb:see-also note-ferry -->` | a reference of entry `reg@B1` (graph edge) |
| PA15 | `` `runbook.md` `` in `docs/ops.md` (no reading names a file: unresolved in 0.1.9) with `<!-- plumb:mention dep-runbook -->` in its paragraph | `marked` mention of `dep-runbook`; not in `unresolved_paths` |
| PA16 | PA1 with markers naming `agent-root` and `agent-svc` in one paragraph | none selects: ambiguous path |
| PA17 | PA1 with `unresolved_paths = "finding"` | finding `path.ambiguous`, exit 1; `plumb lock` refuses |
| PA18 | PA10 with `<!-- plumb:mention dep-readme#steps -->` | not selected (a node inside the file, 008); the path a mention of `doc-root`; the marker covers nothing, reason `covers-nothing`, listed only with `--all` |
| PA19 | a marker naming `note-ferry` in a paragraph with no path and no mention | `covers-nothing`, only with `--all` (unchanged) |
| PA20 | post-edit hook after editing `docs/ops.md` of PA12 | lists the `not-a-candidate` marker |

### US5: generated files

**Rule.** A file listed in `[corpus] generated` is read like every corpus file; plumb never
writes into it and reports plumb markers in it.

- **FR-040** `[corpus] generated = ["<glob>", ...]` (optional, default empty): corpus-relative
  globs in `[corpus]` syntax; a corpus file matching one is a **generated file**. Schema errors
  (exit 3, `invalid-value`): not a list of strings, an empty entry, a malformed glob, a repeated
  entry.
- **FR-041** A generated file is read as every corpus file: its frontmatter, ID, definitions,
  terms, references, markers and mentions (in it and of it) count.
- **FR-042** plumb never writes into a generated file. Refusal `generated.file` (exit 1, nothing
  written; message: the file is generated, a regeneration drops the change; fix: declare it in the
  source the file is generated from, or record the mention as not a link) for: `link` and
  `mentions --apply` when the planned edit touches a generated file (`--apply`: the line is
  `review.link-refused` with rule `generated.file`), `anchor` (also `--dry-run`) when the heading
  is in one, `rename-id` when any file of its plan is one (the refusal lists them; change the
  generator's source and regenerate first, then rename), `new` when the
  new file's path is one, `plugin` when an instruction file it would write is one. `adopt` skips a
  matched generated file with reason `generated`. A generated *target* of `link` is fine.
- **FR-043** Every plumb marker (reference, anchor or mention marker, as parsing reads it) in a
  generated file is the finding `generated.marker` (error, at its line, value the marker as
  written): a regeneration drops it. The reference it declares still counts.
- **FR-044** An entry of `generated` that matches no corpus file is the finding
  `generated.unknown` (error, at `plumb.toml` on the line of the `generated` key, value the
  entry), as 007's `path-root.unknown`.
- **FR-045** Outputs say it: a mention whose mentioning item is in a generated file has
  `generated: true` (omitted when false) in `plumb mentions` and in its `--review` line, and its
  text line says so; a segment of `plumb related`/`plumb sections` in a generated file has
  `generated: true` and `anchor_command: null`; the post-edit hook, for an edited generated file,
  starts its block with one line saying the file is generated and a regeneration overwrites the
  edit; `plumb guide` lists the globs and says never to edit such files.
- **FR-046** `plumb init`'s draft `[corpus]` question names the `generated` setting; plumb never
  detects generated files or sets the key itself.

Fixture `ab012-generated`: `generated = ["api/**"]`; `api/orders.md` (`api-orders`, frontmatter
by the generator, unanchored `## Fields`, text naming `note-ferry`); `notes/ferry.md`
(`note-ferry`); doc type `api` with `dir = "api"`.

| Row | Situation | Expected |
|-----|-----------|----------|
| G1 | `plumb link api-orders see-also note-ferry` | `generated.file`, exit 1, nothing written |
| G2 | `plumb link note-ferry see-also api-orders` | written (a generated target is fine) |
| G3 | `plumb anchor api-orders Fields` with and without `--dry-run` | `generated.file`, exit 1, nothing written |
| G4 | `mentions --review` line `api-orders` → `note-ferry` accepted with a type; `--apply` | refused: `review.link-refused` with rule `generated.file`; nothing written |
| G5 | `api-orders` frontmatter `refs` names `note-ferry`; `plumb rename-id note-ferry note-boat` | `generated.file` listing `api/orders.md`; nothing written |
| G6 | `plumb rename-id api-orders api-items` | `generated.file`; nothing written |
| G7 | `plumb new api "Shipments"` | `generated.file`; no file created |
| G8 | `plumb adopt api "api/**"` with `api/new.md` lacking an ID | skipped, reason `generated` |
| G9 | `<!-- plumb:see-also note-ferry -->` under an anchored heading of `api/orders.md` | finding `generated.marker` at that line, exit 1; the reference is a graph edge |
| G10 | an anchor marker in `api/orders.md` | finding `generated.marker` |
| G11 | `generated = ["apix/**"]` | finding `generated.unknown` at the `generated` line, exit 1 |
| G12 | `generated = "api/**"`, `[""]`, `["api/["]`, `["api/**", "api/**"]` | schema error `invalid-value`, exit 3 |
| G13 | `plumb mentions` | the mention `api-orders` → `note-ferry` has `generated: true`; its review line too; `plumb notlink api-orders note-ferry --text note-ferry --reason r` writes a record |
| G14 | post-edit hook after editing `api/orders.md` | the block starts with the generated-file line |
| G15 | a term declared in `api-orders`, written in `note-ferry` | term mention of `api-orders` (read as usual) |
| G16 | `generated = ["AGENTS.md"]` (in the corpus); `plumb plugin` writing the `AGENTS.md` block | `generated.file` for that file; nothing written |
| G17 | `plumb init` in a fresh repository | the draft's `[corpus]` question names `generated`; no `generated` key written |
| G18 | `plumb guide` | lists `api/**` as generated, never to edit |
| G19 | `plumb sections api-orders` | the `## Fields` segment has `generated: true`, `anchor_command: null` |

### US6: superseded items

**Rule.** A reference of a type with `replaces = true` states that its source replaces its
target; a target so replaced, and everything inside it, is **superseded**; a hard reference to a
superseded item is a finding naming the replacement. Only a declared role
states replacement; soft references show the status but are never findings.

- **FR-050** `[ref_types.<name>] replaces = true` (optional boolean, default `false`; any other
  value `invalid-value`, exit 3): a resolved reference (a graph edge) of such a type from S to T
  states that S replaces T.
- **FR-051** A node is **superseded** when it or a node containing it is the target of such a
  reference; its **replacements** are the sources of those references, sorted, each once.
- **FR-052** A hard reference from A to a superseded node T is the finding `ref.superseded`
  (error, at the reference's declaration line, value T's address; message naming the
  replacements; fix: point the reference to a replacement and remove this one, or remove it;
  suggestion the first replacement), unless the reference's own type has `replaces = true`, A is
  superseded, or A is one of T's replacements. Soft references are never findings.
- **FR-053** `impact`, `requirements` and `graph` show the status: `superseded_by` (the
  replacements, omitted when empty) on every `ImpactEntry` and `RequirementEntry`, on the result
  for the queried target, and on every node of `graph`'s JSON; text lines append
  "(superseded by …)"; the post-edit hook's dependents and requirements lines too.
- **FR-054** No inference: no status from words ("replaced by", "withdrawn") or table columns;
  an entry withdrawn without a replacement is declared by a `replaces` reference from the item
  that withdrew it.
- **FR-055** docs and the example schema describe the role; `plumb guide` names the replacing
  types.

Fixture `ab012-superseded`: ref types `requires` (hard), `see-also` (soft), `supersedes` (soft,
`replaces = true`); `reg-dec` with `entries = true` (B1–B5 in table rows); `note-ferry`,
`note-quay`, `note-old`, `note-new`; `reg-dec@B3 supersedes reg-dec@B1` (marker in B3's row)
unless a row says otherwise.

| Row | Situation | Expected |
|-----|-----------|----------|
| S1 | `note-ferry requires reg-dec@B1` | `ref.superseded` at the reference line, value `reg-dec@B1`, message names `reg-dec@B3`, suggestion `reg-dec@B3`; exit 1 |
| S2 | `note-quay see-also reg-dec@B1` | no finding; `requirements note-quay --soft` entry `reg-dec@B1` with `superseded_by` [`reg-dec@B3`] |
| S3 | `plumb impact reg-dec@B1` | `superseded_by` [`reg-dec@B3`] on the result; dependents listed as before |
| S4 | `plumb requirements note-ferry` | direct entry `reg-dec@B1` with `superseded_by` [`reg-dec@B3`]; text line ends "(superseded by reg-dec@B3)" |
| S5 | `note-new` frontmatter `supersedes note-old`; `note-ferry requires note-old#scope` | `ref.superseded` (the document contains the section) |
| S6 | `note-ferry requires reg-dec` (the register containing B1) | no finding |
| S7 | the `supersedes` reference itself, also when its type is `hard` | no finding |
| S8 | `note-old requires reg-dec@B1` (both superseded) | no finding (source superseded) |
| S9 | `reg-dec@B3 requires reg-dec@B1` | no finding (source is a replacement) |
| S10 | also `reg-dec@B4 supersedes reg-dec@B3`; `note-ferry requires reg-dec@B1` | finding names `reg-dec@B3` only (direct replacements) |
| S11 | `reg-dec@B4` and `reg-dec@B5` both supersede `reg-dec@B2`; `note-ferry requires reg-dec@B2` | `superseded_by` [`reg-dec@B4`, `reg-dec@B5`]; message names both; suggestion `reg-dec@B4` |
| S12 | `replaces = "yes"` | schema error `invalid-value`, exit 3 |
| S13 | a schema without `replaces` | every output unchanged (no `superseded_by` member) |
| S14 | `plumb graph --format json` | node `reg-dec@B1` has `superseded_by` [`reg-dec@B3`]; nodes not superseded have none |
| S15 | `reg-dec@B3 supersedes reg-dec@B9` (`ref.unknown-target`) | no node superseded by it |
| S16 | `reg-dec@B1 supersedes reg-dec@B3` too (`allow_cycles` false) | the existing `cycle` finding; no `ref.superseded` for the `supersedes` references |
| S17 | post-edit hook after editing `notes/ferry.md` of S1 | its requirements line for `reg-dec@B1` ends "(superseded by reg-dec@B3)" |

### Cross-cutting

- **FR-060** Every new JSON member is additive (format 1): `mention_changes`, `dry_run`,
  `title_name` (anchor); `common_names`, `local_keys`, `config.quiet_names`,
  `UnusedMarker.paths`, `Mention.generated` (mentions); `generated` (review lines, segments);
  `superseded_by` (impact, requirements, graph). New rule codes: `quiet-name.unknown`,
  `generated.marker`, `generated.unknown`, `ref.superseded`, and the refusal code
  `generated.file`; new unused reason `not-a-candidate`; new schema error codes
  `quiet-names-without-names`, `duplicate-quiet-name`. JSON schemas regenerated.
- **FR-061** Behaviour changes are listed in the CHANGELOG with their upgrade effect: records
  covering more occurrences (FR-001), titles shared by several headings no longer names
  (FR-010), local labels (FR-020), paths with several candidates ambiguous (FR-030).
- **FR-062** Byte-identical output across runs, thread counts and file enumeration order;
  single-file commands (`anchor`, `related <id>`, the post-edit hook) under 200 ms and
  whole-corpus commands under 2 s at 2,000 files; `bench-gate` 3% `ir`, with any intended
  increase measured and recorded in docs/benchmarks.md.
- **FR-063** Version 0.1.10; docs/mentions.md, docs/onboarding.md, docs/hooks.md,
  examples/schema/plumb.toml, the shipped skills (`discover`, `relate`, `edit`, `maintain`,
  `onboard` where they name the changed behaviour) and `plumb guide` updated.

### Key Entities

- **Mention record coverage** (US1): a record and the occurrences it applies to by containment.
- **MentionChanges** (US1): `added`, `removed`, `changed`, `counts`.
- **CommonName**, **quiet_names** (US2).
- **LocalKey** (US3).
- **Suffix match**, **not-a-candidate marker** (US4).
- **Generated file** (US5).
- **Superseded node**, **replacements** (US6).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** On `ab012-anchor`, anchoring every unanchored heading one by one leaves the number
  of dismissed occurrences and of records unchanged, and `plumb notlink --prune` prunes nothing.
- **SC-002** Every change in mention state that an anchor causes on the 012 fixtures is in its
  `mention_changes` (checked against a full before/after `mentions --all` diff).
- **SC-003** On `ab012-titles`, anchoring a heading whose title another heading shares adds no
  mention.
- **SC-004** On `ab012-keys`, no occurrence of a local label is reported anywhere.
- **SC-005** No path with two candidate files is reported as a mention of either without a
  marker or a link's directory reading.
- **SC-006** No command writes a byte into a generated file (checked on every writer).
- **SC-007** Every hard reference to a superseded node is a finding naming its replacements.
- **SC-008** Every row of every table has a passing hand-written test; the phase exit gate is
  green; budgets hold.

## Assumptions

- Fixtures are synthetic (`ab012-*`), invented names only.
- Section titles count across the whole corpus (not per name scope): the uniqueness of a title is
  a property of the corpus, as ambiguity of a field value is.
- `generated` takes globs only (no `type:` entries): generation is a property of files.
- A generator that writes plumb markers itself is not listed in `generated` (its markers would be
  `generated.marker` findings); 012 does not support that case.
- The anchor's mention report covers what `plumb mentions --all` lists; staleness, findings and
  the graph are reported by the commands that own them.

### Out of scope

- `related` hub ranking, hard-cycle policy, `coverage --to` shorthand, section-number (§)
  citations, review-line workflow nits (brief).
- Any inference of edges or statuses from natural-language words.
