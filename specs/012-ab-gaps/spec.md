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
- **US4** (P2) A path whose readings name several files still names the one 006–008's ranking
  chooses, and lists the others so the agent can choose with a marker; markers in table rows
  work; a marker can name the meant file; a stray marker is reported.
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
  `entries`, `undefined`, `ambiguous_keys`, `unresolved_paths`, `ambiguous_paths`,
  `ambiguous_names`, `common_terms`, `unused_markers`, `unused_notlinks` (and, from 0.1.10,
  `local_keys`, `common_names`).
- **Defining shape**: a top-level non-header table row, a top-level list item's first text, or a
  heading of level 2–6 (006's three default defining forms, `numbering::block_form`), whose
  rendered text starts with a key by 006's definition rule.

## Clarifications

### Session 2026-12-08

- Q: When anchoring moves mentions from a document into a new section, should decisions survive because a document-level record covers its sections (containment), or should `plumb anchor` rewrite the affected records (migration)? → A: Containment: a record covers every occurrence whose mentioning item its `from` contains and whose mentioned item its `to` contains, as a declared reference links by containment; no writer of `plumb.notlinks` in `anchor`, and hand-written anchors, `rename-id` and merges keep decisions too (FR-001–FR-003) (recommended; chosen by the session under the owner's autonomous mandate)
- Q: When two readings of a written path name different corpus files, should plumb keep the nearest, let a declared path root win over the corpus root, or report the path as ambiguous? → A (revised at analyze round 1 by the session under the owner's autonomous mandate; the first answer, "report it as ambiguous", would have made released paths ambiguous): Keep the released resolution (006's directory-first rule, 007's `path_roots`, 008's ranking and self tie); a path mention resolved by that ranking lists every other file another reading names in a new advisory member `other_candidates`, and a mention marker naming one of them selects it, an explicit decision; a leading `/` already means the corpus root (008 FR-001) (FR-030, FR-031)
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

### User Story 4 - Other files a path can name are shown, and a marker chooses (Priority: P2)

As an agent, I see `` `CLAUDE.md` `` in `svc/guide.md` resolved to `svc/CLAUDE.md` although
the text means the root one, and nothing tells me another file was possible. The released
resolution stays (no path that names a file today becomes ambiguous), but the mention lists the
other files its readings name, so I see the alternative before I accept it, and I decide with a
mention marker or by writing `/CLAUDE.md`. A marker at the end of a table row counts, a marker
can name the meant file even when no reading reaches it, and a marker naming a file no path in
its block can name is reported.

**Why this priority**: wrong bulk accepts are silent errors in the graph; the fixes are
explicit and cheap.

**Independent Test**: on fixture `ab012-paths`, every PA row.

**Acceptance Scenarios**:

1. **Given** `CLAUDE.md` and `svc/CLAUDE.md`, **When** `svc/guide.md` writes `` `CLAUDE.md` ``,
   **Then** it is a mention of `svc/CLAUDE.md`, as in 0.1.9, with `other_candidates` listing
   `CLAUDE.md`; `` <!-- plumb:mention agent-root --> `` in the same block makes it a marked
   mention of the root file, and `` `/CLAUDE.md` `` is a mention of the root file.
2. **Given** a table row `` | `README.md` | deploy notes | <!-- plumb:mention dep-readme --> ``
   in `docs/ops.md`, **Then** the marker selects `deploy/README.md` and the path is a marked
   mention of `dep-readme`.

### User Story 5 - Generated files are read, never written (Priority: P2)

As a schema author, I declare `[corpus] generated = ["api/**"]`. plumb reads those files (their
IDs, definitions, references and mentions count) but never writes into them: `link`, `anchor`,
`mentions --apply`, `rename-id`, `new`, `adopt`, `plugin` and `guide` refuse or skip them with a clear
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
unless a requirement here replaces it by name. Each FR that changes an earlier requirement or an
earlier table row names it in a **Replaces** line; an FR without that line changes none (it adds
behaviour or members only).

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
  Replaces: 006 FR-022's "a mention whose key has a record is dismissed" and 006 FR-023's "with
  its key" (exact key match), and 008 FR-013's "every unresolved occurrence with that key" (now:
  every unresolved occurrence the record's `from` contains, with that text).
- **FR-002** A record is **used** when at least one current occurrence is dismissed by it: the
  record applies to the occurrence (FR-001) and the occurrence's status is `dismissed`;
  `unused_notlinks` and `plumb notlink --prune` follow this. Two records that apply to one
  dismissed occurrence are both used. The strict exceptions stay in force: an undefined citation
  of a numbering with `undefined = "finding"` (006 FR-035) and an unresolved or ambiguous path
  under `unresolved_paths = "finding"` (008 FR-014) are never dismissed, so a record that
  applies only to such occurrences is unused. Related records (010 D2) are unchanged: they
  already apply by containment, so anchoring never changes `plumb related`'s
  `excluded.notlinked`.
  Replaces: 006 FR-023's definition of an unused record (a record matching no mention with its
  exact key).
- **FR-003** `plumb notlink <from> <to> --text <x>` (CLI and MCP) considers the current
  occurrences with text x whose mentioning item `from` contains and whose mentioned item `to`
  contains (FR-001). It writes the record when one of them is unlinked; otherwise it refuses
  with `notlink.already-dismissed` when one of them is dismissed, `notlink.not-unlinked` when
  all of them are linked or marked, and `notlink.no-mention` when there are none (the 006 codes,
  their order unchanged). So `from` may be a document whose sections hold the occurrences.
  `--review` lines and `--apply` keep exact keys (a line is the key of the occurrences it lists).
  Replaces: 006 FR-024's "refused unless that mention or undefined citation currently exists"
  for the exact key (now: an occurrence the record would apply to).
- **FR-004** `plumb anchor` (CLI and MCP) returns `mention_changes` whenever it plans a marker or
  reports an existing anchor (never on refusal): the difference between the mention state before
  and after the write, over the whole corpus, exact for every list of the mention state except
  the two corpus-wide aggregates `common_terms` and `common_names`: `entries`, `undefined`,
  `ambiguous_keys`, `unresolved_paths`, `ambiguous_paths`, `ambiguous_names`, `unused_markers`,
  `unused_notlinks` and `local_keys`. `common_terms` and `common_names` are not in the report:
  each of their elements carries corpus-wide counts (D, N, mentions) whose before and after
  values need every document's mentions, two full scans (FR-009); `plumb mentions` remains
  their source, and the anchored title's own common status is FR-013's `title_name`. The
  report is three lists of the elements of those lists in
  `plumb mentions --all --format json` form: `added` (in the state after, not before),
  `removed` (before, not after) and `changed` (an element of the same list at the same place,
  in after-write coordinates, that differs in any member: mentioning item, mentioned item,
  text, status, `hint`, candidates, `other_candidates`, commands or any other), each element
  tagged with the list it belongs to; plus `counts` (added by status, removed, changed, and
  `moved`: the changed pairs whose only differing members are `source` (the mentioning item)
  and the commands built from it (`link_command`, `notlink_command`); a pair that also differs
  in any other member (`target`, `kind`, `text`, `status`, `hint`, candidates,
  `other_candidates`, …) is changed but not moved; a member absent from both elements counts
  as equal, so an undefined citation or unresolved path whose source alone changed is a
  move). The place of an element is (`path`, `line`, `column`) for an occurrence; (`path`,
  `line`, `target`) for an unused marker, plus, when two markers on one line name the same
  target, their order among those markers on the line (the scan's source order: `UnusedMarker`
  has no column); (`path`, `key`) for a local key; and the whole element for the lists of
  ambiguous keys and names and unused records. Positions are after the write: a line of the
  anchored file below the new marker line is one more than before. An existing anchor gives
  empty lists.
  Replaces: none (010 FR-007's result gains members).
- **FR-005** `--dry-run` (CLI) and `dry_run: true` (MCP): plan, validate and report exactly as
  the write would, write nothing; the result has `created: false`, `dry_run: true`, the address
  and marker line the write would give, and `already_anchored` (FR-006). Refusals are the same
  as without it.
- **FR-006** The text output of `plumb anchor` adds, after the anchored line: the count line
  (always, zeros included, built from `mention_changes.counts`); one `added:` line per (list,
  mentioned item, kind, status) group of added occurrences, with its count and its number of
  documents, and one per added element of any other list; one `removed:` line per removed
  element; one `changed:` line per changed pair that is not a move (FR-004: a move differs
  only in `source` and the commands built from it; `counts.moved`: moves are counted, not
  listed). An already anchored heading prints its 0.1.9 line, then the count line
  with zeros: `Mention changes: 0 added, 0 removed, 0 changed`. JSON carries every element
  (contracts/cli.md uses the same wording), and whatever the text tells: the result's
  `already_anchored` (always present) is `true` when the heading already had its anchor (dry
  run or not; the text's "already anchored" line), `false` for a new anchor (written, or with
  `--dry-run` the text's "would anchor" line) and on refusal (review 012-us1-1, Principle IV).
- **FR-007** `plumb anchor` reads `plumb.notlinks` as an advisory reader (006 FR-025 (b)): a
  malformed line makes the result incomplete (`complete: false`, a `notlinks_problems` entry),
  the exit code and the write unchanged (exit 0 when the marker is written or the heading is
  already anchored). This extends 006's recorded deviation from Principle III (006 plan.md,
  Complexity Tracking) to `anchor`, with the same rationale: the primary result, the marker
  write, does not depend on `plumb.notlinks`; only the advisory `mention_changes` does
  (plan.md, Complexity Tracking).
  Replaces: 006 FR-025's list of the file's readers (`anchor` joins the advisory readers (b)).
- **FR-008** The `discover` skill says: anchoring keeps every decision; read
  `mention_changes`, or run `--dry-run` first; a rejection of a whole document pair is recorded
  with document addresses. Every shipped skill stays under the 9,000-character body cap, measured
  on the expanded body (`skills::body()`, the text of `plumb skill <name>`; research R14).
- **FR-009** The budget class of `plumb anchor` follows the size of the report's affected set A
  (research R2: the anchored file, the documents with an occurrence that names, or could name, a
  node of it before or after the write, and the documents whose references or markers name the
  new address). A suffices because the report holds the per-occurrence lists only (FR-004: no
  corpus-wide aggregate). The boundary is numeric: when A holds at most 10% of the corpus's
  documents (10·|A| ≤ the number of documents; 200 at 2,000), `anchor` (and `--dry-run`) is a
  single-file command, under 200 ms at 2,000 files (`anchor_2000`, a small A;
  `anchor_2000_titles`, A = 200, the bound). Otherwise it is a corpus command, under 2 s; the two
  whole-corpus cases are named: (a) a numbering's `sections` or `binds` names the new address,
  so every document's definitions or bound regions can change (D22; `anchor_2000_whole`), and
  (b) the anchored document is mentioned by every document, a hub (`anchor_2000_hub`). (The four
  `anchor_2000*` benches were superseded by the slim merge gate (PR #14, 2026-12-09): the gate keeps one `anchor` case at
  200 files; the four cases are measured by wall clock in docs/benchmarks.md, 012 section.) The
  bound fits the budget: the report adds two mention-index builds (2 × 1.7 ms), two prefiltered
  inbound scans (about 2 × 15 ms) and two scans of A (2 × 200 × about 22 µs ≈ 9 ms at the
  bound, from the 45 ms full scan of 2,000 documents), about 43 ms on top of today's 112–137 ms
  `anchor`, so about 180 ms at the bound; the whole corpus (two full scans, about 2 × 45 ms
  more) does not fit 200 ms. |A| is measurable: each bench states and checks it (research R12).
  Byte-identical across runs and thread counts.
  Replaces: 010 FR-063's 200 ms target for `anchor`, when A holds more than 10% of the
  documents only.

Fixture `ab012-anchor`: `notes/ferry.md` (`note-ferry`: head text, unanchored `## Crossing`,
anchored `## Fares` with unanchored `### Night fares`), `notes/quay.md` (`note-quay`),
`notes/pier.md` (`note-pier`), `regs/decisions.md` (`reg-dec`, numbering `dec` pattern
`B[1-9][0-9]*`, a decision table B1, B2 under unanchored `## Log`, `## Rules` anchored `rules`
after it); `README.md` locating each row, excluded by `plumb.toml`. `## Crossing` holds exactly
four occurrences: the text `note-quay` (D1), the key `B2` (D3), the undefined key `B9` (D7) and
the path `` `old.md` `` (D8). `### Night fares` holds one occurrence of the text `note-quay`
(D4, D6; its source is `note-ferry#fares` until D4 anchors the subsection); these two are the
only `note-quay` texts of `note-ferry`. `note-quay` cites `B1` and `B2` (D2, D12, D17) and has no
reference. Every key citation of the fixture and its variants
outside `reg-dec` is written in prose, never in a defining shape (Terms), which US3 would make
a local label. The fixture holds no `plumb.notlinks`: each row's test writes the row's records,
with `plumb notlink` on 0.1.10 before the anchor unless the row says it is an existing (0.1.9)
record, written as a file line. Variants, each built in memory by the row's test: D9–D11 (the
base without the `## Crossing` occurrence of `note-quay`, so the only text `note-quay` of
`note-ferry` is the one under `### Night fares`, source `note-ferry#fares`); D12
(`dec` with `entries = true`); D15, D16, D19, D24 (`names = [{ headings = true }]`, D16 also
`code`; `note-quay` writes
"Crossing" twice; no other text of the corpus equals a heading title); D18 (`note-quay` declares `see-also reg-dec#rules`); D21
(`notes/ferry.md` has a second unanchored `## Crossing` after the first); D22 (only
`note-quay` cites `dec` keys outside `reg-dec`); D26 (a reference marker under `## Crossing`).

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
| D9 | D9–D11 variant: `plumb notlink note-ferry note-quay --text note-quay --reason r` | record written with `from` `note-ferry`; the occurrence (source `note-ferry#fares`) `dismissed` |
| D10 | D9 again | `notlink.already-dismissed`, exit 1 |
| D11 | D9–D11 variant with `## Crossing` anchored (D1's anchor): `plumb notlink note-ferry#crossing note-quay --text note-quay --reason r` | `notlink.no-mention` (no occurrence under `## Crossing`), exit 1 |
| D12 | `dec` with `entries = true`; existing record (`note-quay`, `reg-dec`, `B1`); `note-quay` cites `B1` (target `reg-dec@B1`) | `dismissed` (the document contains its entry) |
| D13 | related record (`note-ferry`, `note-quay`, `kind: related`); `note-quay` shares rare words with `## Crossing`; anchor `Crossing` | `plumb related note-ferry#crossing` lists no segment of `note-quay`; they are counted in `excluded.notlinked` (as for `note-ferry` before the anchor) |
| D14 | D1's anchor, `[mentions]` without `headings` | `added` and `removed` empty; `changed` exactly the 4 occurrences under `## Crossing`, each line one more than in the file before the write, each differing only in `source` (`note-ferry` → `note-ferry#crossing`) and the commands built from it; `counts.changed` 4, `counts.moved` 4 |
| D15 | `names = [{ headings = true }]`; title `Crossing` unique; `note-quay` writes "Crossing" twice; anchor `Crossing` | `added`: 2 `name` mentions `note-quay` → `note-ferry#crossing`, `unlinked`; `changed`: the 4 occurrences under `## Crossing`, each differing only in `source` (`note-ferry` → `note-ferry#crossing`) and its commands; `counts.added.unlinked` 2, `counts.removed` 0, `counts.changed` 4, `counts.moved` 4 |
| D16 | D15 plus `note-pier` with frontmatter `code: Crossing` (`names` includes `code`); `note-quay`'s "Crossing" before the anchor are name mentions of `note-pier` | after: `removed` holds the 3 `note-pier` mentions (`note-quay`'s two and the text of `note-ferry`'s own `## Crossing` heading, which `scan_document` scans before the anchor); `added` holds 2 `ambiguous_names` elements for the value `Crossing` (fields `#heading` and `code`, as `mentions --all` lists them after the write); counts `removed` 3 |
| D17 | the base (no records): `note-quay` cites `B1` and `B2`, `note-ferry` cites `B2` under `## Crossing`; `plumb anchor reg-dec Log` | `changed`: exactly those 3 key mentions, each target `reg-dec` → `reg-dec#log`, status `unlinked` both; none is a move (the target differs), so each has a `changed:` line; `added`, `removed` empty; `counts.changed` 3, `counts.moved` 0 |
| D18 | D18 variant: `note-quay` declares `see-also reg-dec#rules` and cites `B1`, `B2` (`linked`: the reference names a node inside the target `reg-dec`); anchor `Log` | `changed`: `note-quay`'s `B1` and `B2`, target `reg-dec` → `reg-dec#log`, status `linked` → `unlinked` (`reg-dec#rules` is not inside `reg-dec#log`); `note-ferry`'s `B2` as in D17; none is a move (the target differs); `counts.changed` 3, `counts.moved` 0 |
| D19 | D15 with `--dry-run` | file bytes unchanged; `created: false`, `already_anchored: false`, `dry_run: true`, address `note-ferry#crossing`, the line the marker would have; `mention_changes` equal to D15's (`counts.changed` 4, `counts.moved` 4) |
| D20 | `plumb anchor note-ferry Fares --dry-run` (already anchored) | `created: false`, `already_anchored: true` (D19's is `false`: the JSON differs where the text says "already anchored" versus "would anchor"), `dry_run: true`, `mention_changes` with empty lists, exit 0 |
| D21 | D21 variant (two `## Crossing` in `note-ferry`); `plumb anchor note-ferry Crossing` | `anchor.ambiguous-heading`, exit 1, no `mention_changes` member |
| D22 | D22 variant; `dec` with `sections = ["reg-dec#log"]` (before: `numbering.unknown-section`, no definitions, so the register's own rows are undefined citations too); `reg-dec` has `B1`, `B2` rows under `## Log` and a `B3` row under `## Pending` after it; `note-quay` cites `B1`, `B2`, `B3`; anchor `Log` | `removed`: the 4 undefined citations `B1`, `B2` of `note-quay` and of `reg-dec`'s rows; `added`: 2 key mentions `note-quay` → `reg-dec#log`; `changed`: the 2 undefined `B3` (in `note-quay` and `reg-dec`'s `## Pending` row), `hint` [] → [`B1`, `B2`], source unchanged, so changed but not moved; `counts.added.unlinked` 2, `counts.removed` 4, `counts.changed` 2, `counts.moved` 0 |
| D23 | D1 with a malformed line in `plumb.notlinks` | marker written, exit 0, `complete: false`, `notlinks_problems` lists the line, `mention_changes` present |
| D24 | MCP `anchor` with `dry_run: true` for D19 | `result` equal to the CLI's JSON `result` |
| D25 | D1 without D13's related record; `note-quay` shares rare words with `## Crossing`; after the anchor, `plumb related note-ferry#crossing` | the dismissed occurrence is no evidence (011 FR-002): `plumb_related::signals::Signals.mentioned` has no pair `note-ferry#crossing`–`note-quay`, and a segment of `note-quay` is listed (0.1.9: the reopened occurrence excluded it, counted in `excluded.mentioned`) |
| D26 | D26 variant: `<!-- plumb:see-also note-quay -->` as the line directly under the unanchored `## Crossing` (before: finding `anchor.required`, the reference ignored, the text `note-quay` there an `unlinked` mention from `note-ferry`; observed with 0.1.9); `plumb anchor note-ferry Crossing` | marker written above the reference marker, exit 0; the reference now counts (`validate` exit 0); `changed` holds the occurrence: source `note-ferry` → `note-ferry#crossing`, status `unlinked` → `linked`, not a move (the status differs); the other 3 occurrences under `## Crossing` differ only in `source` and its commands: `counts.changed` 4, `counts.moved` 3 |

### US2: heading titles that cannot flood

**Rule.** A heading title names its section only when no other heading of the corpus has that
title; a name whose open mentions reach more than √N documents is reported with the explicit
setting that quiets it.
All three parts hold together: uniqueness (FR-010) removes the titles shared by several
headings, the common-name report (FR-011, FR-012) the remaining ones the corpus writes
everywhere, and the anchor result shows both at the moment of anchoring: the title's name and
common status in `title_name` (FR-013), its added mentions in `mention_changes` (FR-004).

- **FR-010** With `{ headings = true }`, an anchored section carries its title (008 FR-030) as a
  name only when no other heading has the same title: every top-level heading of level 2–6
  (001's section rule, anchored or not) of every document with a usable, unambiguous ID counts,
  its title computed by 008's rule (`heading_names::title`, a counting `heading`-form key
  removed), compared under the `{ headings = true }` entry's `case` (`exact`: byte-equal;
  `ignore`: folded as names are). A title that two or more headings have is no name: no mention,
  and no heading entry in `ambiguous_names`. Field names, 008's resolution rules 1–3 among the
  remaining carriers, and level-1 or nested headings (never counted) are otherwise unchanged.
  Replaces: 008 FR-030's "each anchored section that is a graph node carries one name" (now only
  when no other heading has its title) and 008 FR-031's rows H4 ("Archive rules", the title of
  sections in two other documents: was an ambiguous name, now nothing) and H5 ("Exceptions", the
  title of two sections of the mentioning document: was ambiguous, now nothing), with their two
  `ambiguous_names` entries (`Archive rules` and `Exceptions`, field `#heading`).
- **FR-011** A name (a field value of `[mentions] names` or a section title) is **common** when
  the documents holding an open (`unlinked`) name mention of it, D, satisfy D² > N, N the scanned
  documents (011 FR-020's rule, counted per (mentioned item, carried value, source)).
  `plumb mentions` (every listing mode, narrowed as 011 FR-023) lists them in `common_names`
  (omitted when empty) with `name` (the value as carried), `field` (the field name, or `#heading`), `names` (the
  mentioned item's address), `documents` (D), `scanned` (N), `mentions` (open mentions), sorted
  by D descending, then `name`, then `names`; text: one line per name, then the line naming the
  `[mentions]` table and the line `quiet_names = [...]` (existing entries first, then the common
  names in list order), as 011 FR-021 for terms. Advisory only.
- **FR-012** `[mentions] quiet_names = ["<value>", ...]` (optional, default empty): a name whose
  carried value equals an entry, under the carrying source's `case` (`exact`: byte-equal;
  `ignore`: folded), produces no name mention in any status and is never common. It stays a name
  for every other rule (ambiguity listing, 008's resolution), and the scanner still matches it:
  where its value matches and at least one of its carriers is in scope for the mentioning
  document, it competes as a name match of that length (leftmost-longest, 006 FR-033's tie
  order) and, when it wins, consumes its text and is reported nowhere, whether its in-scope
  carriers would make it a mention (one) or ambiguous (several). At equal length it wins over
  every non-quiet value matching the same text, even a non-quiet value of the same item (a quiet
  `code` value and a non-quiet title that name one merged section): the text is consumed and
  reported nowhere. So no shorter name, term or key
  inside it is reported (H21, H22); a non-quiet ambiguous name keeps 008's rule (a shorter match
  inside it is tried). Schema errors (exit 3):
  not a list of strings or an entry empty after whitespace collapsing (`invalid-value`), the key
  without any `names` entry (`quiet-names-without-names`), two byte-equal entries
  (`duplicate-quiet-name`). An entry that no item carries under any source's case rule is the
  finding `quiet-name.unknown` (error, at `plumb.toml` on the line of the `quiet_names` key,
  value the entry, suggestion the closest carried value), as 011's `quiet-term.unknown`.
- **FR-013** `plumb anchor` with `{ headings = true }` adds `title_name` to a created or dry-run
  result: `title` (the title), `carries_name` (FR-010), `headings` (the number of headings with
  that title, this one included), and when it carries a name, `documents`, `scanned` and
  `common` (FR-011 after the write), and when `common`, `quiet_names` (the setting the text
  prints: the entries in force as written, in their order, then the title unless listed; review
  012-us2-1, Principle IV); the text adds one line, and the two `quiet_names` lines built from
  that member when `common`. `documents` is exact over the affected set A (FR-009): every open name mention of
  the new title after the write names the new section, a node of the anchored file, so the
  after inbound scan puts its document in A (research R4); N needs no scan.
- **FR-014** `plumb guide` states FR-010 in the mentions section when headings are on and lists
  `quiet_names` when set; docs/mentions.md and the example schema describe both.

Fixture `ab012-titles`: `names = ["code", { headings = true }]` (heading entry `case` default
`exact`), numbering `dec` (`B[1-9][0-9]*`, `forms` including `heading`, register `reg-dec`); the
N = 9 documents with usable IDs are `notes/a.md`…`notes/h.md` (`note-a`…`note-h`) and
`regs/decisions.md` (`reg-dec`); `README.md` locating each row is excluded by `plumb.toml`. The
base fixture holds rows H1, H2, H4, H8, H10, H12 and an
anchored `## Scope` in `note-a` only. Rows H3, H5, H6, H7, H9, H11, H13, H14, H17, H19, H21, H22
run on in-memory variants of it built by their tests (the row states the change: a heading added
to `note-b`, `misc/x.md` (included by `[corpus]`) added without frontmatter, one mentioning
document's text removed, a `quiet_names` line, a `case`; H21, H22 and H24 set the heading entry's
`case = "ignore"`); N stays 9 in each. H15, H16, H18 are `ab012-titles-errors/`
schemas. In the base, H10's four documents with an open "Layout" are `note-d`, `note-e`, `note-g`
and `note-h` (`note-c` holds none); H20's second case runs on a variant (in memory) adding one
"Layout" to `note-c`. Every key citation outside `reg-dec` is written in prose, never in a
defining shape (Terms), which US3 would make a local label.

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
| H9 | anchored `## Scope` in `note-a`; `misc/x.md` (included by `[corpus]`, read from disk) without frontmatter has `## Scope` | name (a file without a usable ID is not counted) |
| H10 | unique anchored `## Layout`; "Layout" open-mentioned in 4 documents (5 mentions) | `common_names` holds [`Layout`, `#heading`, `note-a#layout`, 4, 9, 5], after H12's `Harbour` (equal D, then name); text lines and `quiet_names = ["Harbour", "Layout"]` |
| H11 | as H10 in 3 documents | not common (9 = 9) |
| H12 | `note-f` `code: Harbour`, "Harbour" open-mentioned in 4 documents | `common_names` entry with `field` `code`, `names` `note-f` |
| H13 | H10 with `quiet_names = ["Layout"]` | no mention of `note-a#layout` in any status; no `common_names` entry for `Layout`; a mention marker covering only those occurrences is unused (`covers-nothing`) |
| H14 | `quiet_names = ["layout"]`, heading entry `case = "ignore"` / `exact` | `ignore`: quiets `Layout`; `exact`: no carrier, finding `quiet-name.unknown`, suggestion `Layout`, exit 1 |
| H15 | `quiet_names` with `names = []` or no `names` | schema error `quiet-names-without-names`, exit 3 |
| H16 | `quiet_names = ["Layout", "Layout"]` | schema error `duplicate-quiet-name`, exit 3 |
| H17 | `quiet_names = ["Layuot", "Nope"]` | two findings `quiet-name.unknown` at the line of `quiet_names`: `Layuot` with suggestion `Layout` (`hints::closest`: distance 2, 3·2 ≤ 6), `Nope` with none (no carried value within distance: `Scope` is 2 away, 3·2 > 4); exit 1 |
| H18 | `quiet_names = "Layout"`, `[1]`, `[""]`, `["  "]` | schema error `invalid-value`, exit 3 |
| H19 | `plumb anchor note-a Layout --dry-run` in H10's corpus before `Layout` is anchored | `title_name` {`Layout`, `carries_name: true`, `headings: 1`, `documents: 4`, `scanned: 9`, `common: true`, `quiet_names: ["Layout"]`}; text has the `quiet_names` line |
| H20 | `plumb mentions notes/c.md` on the base (`note-c` holds no open mention of `Layout`) / on the H20 variant (one) | not listed / listed with corpus-wide D and N (5, 9) |
| H21 | heading entry `case = "ignore"`; quiet name `Night fares` (title of `note-a#night-fares`) and title `Fares` of `note-b#fares`; text "Night fares" in `note-c` | no mention of either inside "Night fares" (the quiet match consumes it) |
| H22 | heading entry `case = "ignore"`; quiet name `Night fares` carried by `code` of both `note-d` and `note-e` (ambiguous), title `Fares` of `note-b#fares`; text "Night fares" in `note-c` | no mention of `note-b#fares` inside "Night fares" (the ambiguous quiet match consumes it); `ambiguous_names` still lists `Night fares` with `note-d`, `note-e` |
| H23 | H1; and H13 | `plumb related note-a#requirements`: `Signals.mentioned` pairs `note-a#requirements` with none of the 5 notes (0.1.9: their name mentions excluded them, `excluded.mentioned`); with H13's `quiet_names`, `plumb related note-a#layout`: no pair with H10's 4 documents |
| H24 | heading entry `{ headings = true, case = "ignore", scope = ["notes/a.md", "notes/d.md", "notes/e.md", "notes/g.md", "notes/h.md"] }`; `note-c` has `code: Layout` (exact); "The Layout is tall." in `note-b`; `quiet_names = ["layout"]` (review 012-us2-1) | quietness is per value: only the folded title of `note-a#layout` is quiet, and its carrier is out of scope in `note-b`, so `notes/b.md` "Layout" is still an `unlinked` name mention of `note-c`; no `quiet-name.unknown` |

### US3: a document's own key labels

**Rule.** In a document that is a register of no numbering, a key written in a defining shape is
the document's own label, and no occurrence of it in that document is a citation; an explicit
binding (008 `binds`) wins.

**Trade-off.** A structural rule cannot tell a list of the document's own labels from a trace
matrix that cites the register row by row (`| B1 | done |` in a non-register document): both
start blocks with the key. Under FR-020 the matrix's keys become local labels and stop being
citations (K22). The rule accepts that miss because it is loud and cheap to fix: the document is
listed in `local_keys` with the line saying how to cite the register there, and one `binds`
entry restores every citation; the opposite error cost the trial over 130 rejections one by one.

- **FR-020** In a document that is a register of no numbering, a key K of numbering n is a
  **local label** when one of the document's blocks of a defining shape (Terms) starts with K by
  006's definition rule (`numbering::defined_key`: the rendered text, trimmed, starts with a
  match of n's pattern followed by a token boundary; emphasis and a code span around the key are
  fine), K compared under n's case rule. The numbering's `forms` and `sections` do not apply (they
  restrict registers). A block that lies inside a region a numbering whose pattern matches K
  binds (008 `binds`) defines no label: there K is a citation (FR-022), so it cannot make a
  label for the rest of the document (build review 012-us3-1 L1, row K25).
  Replaces: 006 FR-033's resolution for an occurrence of a local label in its document (it was
  a defined, ambiguous or undefined citation by the registers whose numbering has the document in
  scope; FR-021 makes it none), with 006 FR-034/FR-036's listing of such undefined citations and
  the `citation.undefined`/`citation.ambiguous` findings of numberings with `undefined` or
  `ambiguous = "finding"` for them.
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
  sorted by (`path`, `line`, `key`). A label changes a result only where FR-021 applies: an
  occurrence inside a region a matching numbering binds is a citation (FR-022) and is not
  counted, so `occurrences` counts the occurrences that are no citation, and a numbering that
  only binds a region of the document (not in its scope, no register) reads its keys there only
  by the binding rule, so it is never listed (build review 012-us3: K11 and K22's `binds`
  variants list nothing; the rows are unchanged). Text: one line per element, then one line
  saying how to cite the register there instead (bind the document in the numbering's `binds`);
  one occurrence reads "1 occurrence not read as a citation of <numberings>", several "<n>
  occurrences not read as citations of <numberings>", the names joined by ", ".
- **FR-024** One rule everywhere: the scanner applies FR-021, so validation's strict findings
  (`citation.undefined`, `citation.ambiguous`), `status` counts, the hooks, `impact` and
  `requirements` mentions, `related` vocabulary, `view` and matched ranges agree.
- **FR-025** `plumb guide` states the rule in each numbering's section; docs/mentions.md
  "Numberings" describes it.

Fixture `ab012-keys`: numbering `dec` (`B[1-9][0-9]*`, register `reg-dec` defining B1–B3 in table
rows), numbering `opt` (`O[1-9]`) with register `notes/opts.md` (`note-opts`, K10),
`notes/plan.md` (`note-plan`, no register, K1, K2), `notes/log.md` (K3), `notes/options.md`
(K4), `notes/other.md` (K15, K19), `notes/trace.md` (K22) unless a row says otherwise;
`README.md` locating each row, excluded by `plumb.toml`. Rows K5,
K6, K8 and K17 test a block in a document without K1's label, so they run on variants (in
memory) whose `notes/plan.md` lacks K1's "- B1." item and holds the row's block; K14's variant
replaces that item by "- b1. …"; K11, K12, K13, K16, K20, K22 (`binds`) and K23 also run on
in-memory variants stating their change.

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
| K21 | K1; `plumb status`, post-edit hook for `notes/plan.md` | no `B1` occurrence counted or listed; `mentions::matched_ranges` holds no range for `note-plan`'s `B1` |
| K22 | `notes/trace.md` (`note-trace`, no register): a trace matrix with header `\| Decision \| Status \|` and rows `\| B1 \| done \|`, `\| B2 \| open \|`; then `binds = ["doc:note-trace"]` on `dec` | without `binds`: no key mention of `B1`, `B2` in `note-trace`; `local_keys` lists both (one occurrence each) and the text line says to bind the document in `binds`; with `binds`: both key mentions of `reg-dec`, no `local_keys` entry for `note-trace` |
| K23 | K1 without K2's "see B2"; `plumb related note-plan` | `Signals.mentioned` has no pair `note-plan`–`reg-dec` (0.1.9: the `B1` key mentions paired them, `excluded.mentioned`); K18's vocabulary rule unchanged |
| K24 | K2's `note-plan` ("- B1. Gather data", "after B1 we merge", "see B2"); `plumb impact reg-dec` and `plumb requirements note-plan` | `requirements`' `mentions`: exactly one, the key mention `note-plan` → `reg-dec` with text `B2`; `impact`'s `mentions`: of `note-plan` only that one (other documents' mentions, such as K15's `note-other`, unchanged); no `B1` occurrence of `note-plan` in either (0.1.9: also its two `B1` occurrences, at the item's and the paragraph's lines; observed) |
| K25 | `binds = ["doc:note-plan#later"]` on `dec`; "Also B3." in `note-plan` outside `#later`, "- B3. Bound step" inside it | `B3` is no local label of `note-plan` (its only defining block is bound): both `B3` key mentions of `reg-dec` (inside by the binding, outside as 0.1.9); `local_keys` of `note-plan` only `B1` (2 occurrences) |

### US4: other files a path can name; markers in rows; naming the meant file

**Rule.** A path names the file the released ranking chooses (006's directory-first rule, 007's
`path_roots`, 008's ranking and self tie, all unchanged); when other readings of the same written
path name other corpus files, the mention lists them, and only an explicit mention marker
changes the choice. No path that resolves in 0.1.9 becomes ambiguous or changes its target
without a marker.

- **FR-030** A path occurrence that 008 FR-003/FR-004 resolve to a mention of candidate C
  **without** a selecting marker (the nearest-ranked candidate), and whose other readings name
  other candidates (008 FR-002: files with a usable, unambiguous ID, the mentioning file
  included), is a mention of C as in 0.1.9 with the advisory member `other_candidates`: one
  `{ path, address }` per other candidate (`address` by 006 FR-013's fragment rule, as
  `ambiguous_paths` candidates), sorted by `path`; omitted when empty, so a mention a marker
  selected, a self mention and an ambiguous path (self tie, unchanged) carry none. It is listed
  in `plumb mentions` JSON (every listing mode, `--all` included, and MCP), in the `--review` line
  of the mention's key (the union over its locations, sorted), and in text as one line per other
  candidate under the mention, naming the file and the marker that selects it; the post-edit
  hook's mention entries carry the same line. Status, counts, findings (strict mode included:
  only the self tie is `path.ambiguous`), `--apply`, `lock` and exit codes are unchanged; the
  member never selects, excludes or adds anything. A leading `/` already means the corpus root
  only (008 FR-001, as 0.1.9) and `./` the file's directory only; 012 adds no path syntax.
- **FR-031** An occurrence marker (008 FR-003: a mention marker inline in the path's block) that
  names the target of a candidate or of a **suffix match**, or a node enclosing that target,
  selects that file, an explicit decision: a candidate (008 FR-003, unchanged; the files of
  `other_candidates` are candidates), or a suffix match: a corpus file with a usable,
  unambiguous ID whose path ends with the written path's components (whole components),
  normalised as 011 FR-010 does (decoded; the leading `/` and `.` components dropped, `..`
  resolved or dropped). A selected suffix match
  makes the occurrence a marked (or linked, 003) mention of it, also when no reading names any
  file (the path is then not unresolved). A marker naming a candidate selects it as in 0.1.9;
  a marker naming a suffix match that is no candidate selects only when no marker of the block
  names a candidate (so such a marker, for example one meant for a name mention in the block,
  never undoes a candidate's selection). Markers selecting different files select none and 008
  FR-004 applies (008 row P25, unchanged).
  Replaces: 008 FR-003's "a marker naming no candidate selects nothing and keeps 003's
  behaviour" (a suffix match is selected) and 008 FR-011's "A marker never makes it resolve"
  (a selected suffix match resolves a path no reading names).
- **FR-032** A plumb marker after the last cell of a table row, on the row's own line, belongs to
  that row as if written at the end of its last cell: a mention marker is an inline marker of the
  row; a reference or anchor marker there is read as inside the row (an entry's marker in an
  entry row, else `marker.misplaced`). Only plumb comments after a row's last cell are read
  this way; any other content there (an excess cell beyond the header's count, for example) is
  handled as in 0.1.9.
  (0.1.9 dropped such comments without a stated rule; no earlier requirement changes.)
- **FR-033** A mention marker inline in a block that holds a path occurrence, whose named node is
  in no candidate and no suffix match of any path occurrence of that block, and which covers no
  mention, is unused with the new reason `not-a-candidate` (advisory, never a finding);
  `plumb mentions` lists such markers in every listing mode (not only `--all`), each with `paths`
  (each path occurrence of the block: its text and its candidates' paths), and the post-edit hook
  lists those of the edited file. Other unused markers keep 003's reasons and listing.
  Replaces: 003 FR-009's "`--all` also lists … unused mention markers" for `not-a-candidate`
  markers (listed in every mode), and 008 rows P17 and U10 ("marker per 003"; in
  `tests/fixtures/resolution-paths`, each a marker naming `doc-policies`, `docs/policies.md`): P17's
  marker (`services/billing/docs/guide/invoicing.md:21`, path `docs/decisions.md`) and U10's
  (`docs/missing.md:19`, path `docs/retired.md`, no candidate and no suffix match) become
  `not-a-candidate` with `paths`, listed without `--all`; U10's path stays unresolved.
- **FR-034** docs/mentions.md "Path resolution", the `mentions --help` text and the guide's path
  sections state FR-030–FR-033 and how to write a path: from the corpus root with `/`, from the
  file's directory with `./`, or with a mention marker naming the meant file (one of
  `other_candidates`, or any file whose path ends with the written path).

Fixture `ab012-paths`: `CLAUDE.md` (`agent-root`), `svc/CLAUDE.md` (`agent-svc`), `svc/guide.md`
(`svc-guide`), `README.md` (`doc-root`), `deploy/README.md` (`dep-readme`, section `steps`),
`deploy/runbook.md` (`dep-runbook`), `docs/ops.md` (`doc-ops`), `notes/ferry.md`
(`note-ferry`); every file is in the corpus and has an ID. The row map is `ROWS.md`, excluded by
`plumb.toml` (the fixture's `README.md` is `doc-root`'s file). Rows PA5, PA6 (`path_roots`), PA8
(`svc/svc/guide.md` added), PA14 (`reg` register), PA17 (strict), PA22 and PA23 (`deploy/CLAUDE.md` added) run on variants (in
memory or `ab012-paths-<row>/`). Every "0.1.9" outcome below was observed with plumb 0.1.9.

| Row | Situation | Expected |
|-----|-----------|----------|
| PA1 | `` `CLAUDE.md` `` in `svc/guide.md` | `unlinked` mention of `agent-svc` (as 0.1.9) with `other_candidates` [{`CLAUDE.md`, `agent-root`}]; its text line names `CLAUDE.md` and `<!-- plumb:mention agent-root -->`; its `--review` line has the same `other_candidates` |
| PA2 | `` `/CLAUDE.md` `` there | mention of `agent-root` (one reading, the corpus root; as 0.1.9); no `other_candidates` |
| PA3 | `` `./CLAUDE.md` `` there | mention of `agent-svc` (as 0.1.9); no `other_candidates` |
| PA4 | `[rules](CLAUDE.md)` there | mention of `agent-svc` (as 0.1.9: destinations read like code spans, 008 P18), `other_candidates` [`CLAUDE.md`] |
| PA5 | `path_roots = [{ dir = "svc", … }]`; `[x](docs/x.md)` in `svc/a/guide.md`; `svc/docs/x.md` and `docs/x.md` exist, `svc/a/docs/x.md` does not | mention of `svc/docs/x.md` (007's root reading, as 0.1.9), `other_candidates` [`docs/x.md`] |
| PA6 | PA5's corpus without `docs/x.md`; `` `docs/x.md` `` in `svc/a/guide.md` | mention of `svc/docs/x.md` (one candidate); no `other_candidates` |
| PA7 | `` `CLAUDE.md` `` in `svc/CLAUDE.md` | ambiguous path (008's self tie, as 0.1.9); no mention |
| PA8 | `svc/svc/guide.md` (`svc-svc-guide`) added; `` `svc/guide.md` `` in `svc/guide.md`; then a marker naming `svc-guide` in its paragraph | mention of `svc-svc-guide` (the directory reading, as 0.1.9), `other_candidates` [{`svc/guide.md`, `svc-guide`}] (the mentioning file is listed); with the marker: a self mention, nothing reported, the marker used (008 FR-003) |
| PA9 | PA1 with `<!-- plumb:mention agent-root -->` in the same paragraph | `marked` mention of `agent-root` (as 0.1.9); no `other_candidates` (a marker chose) |
| PA10 | `docs/ops.md`: `` \| `README.md` \| deploy notes \| <!-- plumb:mention dep-readme --> `` | `marked` mention of `dep-readme` (marker after the row read; suffix match selected); 0.1.9: `unlinked` mention of `doc-root`, marker not read |
| PA11 | PA10 with the marker inside the last cell | the same (0.1.9: `unlinked` mention of `doc-root`, marker `covers-nothing`) |
| PA12 | PA10 with `<!-- plumb:mention note-ferry -->` | path: `unlinked` mention of `doc-root`, no `other_candidates`; marker in `unused_markers` without `--all`, reason `not-a-candidate`, `paths` [{`README.md`, [`README.md`]}] |
| PA13 | `\| x \| y \| <!-- plumb:see-also note-ferry -->` in `docs/ops.md` (no entries) | finding `marker.misplaced` at that line (0.1.9: silently ignored, no finding) |
| PA14 | register document `reg-log` (doc type with `id_prefix = "reg"`; a numbering whose `registers` names it, with the `table-row` form and `entries = true`), with `entries = true`: `\| B1 \| text \| <!-- plumb:see-also note-ferry -->` | a reference of entry `reg-log@B1` (graph edge) |
| PA15 | `` `runbook.md` `` in `docs/ops.md` with `<!-- plumb:mention dep-runbook -->` in its paragraph | `marked` mention of `dep-runbook`; not in `unresolved_paths` (0.1.9: unresolved, hint `deploy/runbook.md`, marker `covers-nothing`) |
| PA16 | PA1 with markers naming `agent-root` and `agent-svc` in one paragraph | none selects (008 FR-003); `marked` mention of `agent-svc` by 003 marking, `other_candidates` [`CLAUDE.md`]; the `agent-root` marker `covers-nothing`, listed only with `--all` (as 0.1.9, 008 P25) |
| PA17 | PA1 and PA7 with `unresolved_paths = "finding"` | PA1: no finding (`other_candidates` is advisory); PA7: finding `path.ambiguous`, exit 1, `plumb lock` refuses (as 0.1.9) |
| PA18 | PA10 with `<!-- plumb:mention dep-readme#steps -->` | not selected (a node inside the file, 008 FR-003); the path an `unlinked` mention of `doc-root`; the marker `covers-nothing` (its node is in a suffix match), listed only with `--all` |
| PA19 | a marker naming `note-ferry` in a paragraph with no path and no mention | `covers-nothing`, only with `--all` (unchanged) |
| PA20 | post-edit hook after editing `docs/ops.md` of PA12 | lists the `not-a-candidate` marker |
| PA21 | post-edit hook after editing `svc/guide.md` of PA1 | the mention entry of `` `CLAUDE.md` `` carries the `other_candidates` line naming `CLAUDE.md` and its marker |
| PA22 | PA10's row as the only path of `docs/ops.md`; `plumb related doc-ops` | `Signals.mentioned` pairs `doc-ops` with `dep-readme` (the marked mention, 011 FR-001), not with `doc-root` (0.1.9: the unlinked mention of `doc-root`); `other_candidates` never adds or removes a pair |
| PA23 | PA1 with `deploy/CLAUDE.md` (`dep-agent`, a suffix match no reading names) added and markers naming `agent-root` and `dep-agent` in one paragraph | `marked` mention of `agent-root` (the marker naming a candidate selects, as 0.1.9); no `other_candidates`; the `dep-agent` marker `covers-nothing` |

### US5: generated files

**Rule.** A file listed in `[corpus] generated` is read like every corpus file; plumb never
writes into it and reports plumb markers in it.

- **FR-040** `[corpus] generated = ["<glob>", ...]` (optional, default empty): corpus-relative
  globs in `[corpus]` syntax; a corpus file matching one is a **generated file**. Schema errors
  (exit 3): `invalid-value` (not a list of strings, an empty entry, a malformed glob) and
  `duplicate-generated` (two byte-equal entries; the same pattern as 011's `duplicate-quiet-term`
  and FR-012's `duplicate-quiet-name`).
- **FR-041** A generated file is read as every corpus file: its frontmatter, ID, definitions,
  terms, references, markers and mentions (in it and of it) count.
- **FR-042** plumb never writes into a generated file. Refusal `generated.file` (exit 1, nothing
  written; message: the file is generated, a regeneration drops the change; fix: declare it in the
  source the file is generated from, or record the mention as not a link) for: `link` and
  `mentions --apply` when the planned edit touches a generated file (`--apply`: the line is
  `review.link-refused` with rule `generated.file`), `anchor` (also `--dry-run`) when the heading
  is in one, `rename-id` when any file of its plan is one (the refusal lists them; change the
  generator's source and regenerate first, then rename), `new` when the
  new file's path is one, `plugin` when an instruction file it would write is one, and `guide`
  when the file it would write (`--out` or the default path) is one (`--check` writes nothing and
  is unchanged). `adopt` skips a matched generated file with reason `generated`. A generated
  *target* of `link` is fine. plumb's other output writers are unchanged: `view --out` already
  refuses every corpus file, generated ones included (004 FR-003); `init` writes `plumb.toml`.
  Rationale for `guide`: it reads `plumb.toml` only and today overwrites any file `--out` names,
  a corpus file included (observed with 0.1.9); a generated file belongs to another generator,
  and the check needs only the schema's globs (`[corpus]` patterns and `generated`), no corpus
  read.
- **FR-043** Every plumb marker (reference, anchor or mention marker, as parsing reads it) in a
  generated file is the finding `generated.marker` (error, at its line, value the marker as
  written): a regeneration drops it. The reference it declares still counts.
- **FR-044** An entry of `generated` that matches no corpus file is the finding
  `generated.unknown` (error, at `plumb.toml` on the line of the `generated` key, value the
  entry), as 007's `path-root.unknown`.
- **FR-045** Outputs say it: a mention whose mentioning item is in a generated file has
  `generated: true` (omitted when false) in `plumb mentions` and in its `--review` line, and its
  text line says so. Such a mention offers only the notlink resolution (amended after the
  whole-PR review, F2: `link` refuses a write there and a marker there is `generated.marker`): its
  entry has no `link_command` and no `marker` member (`None`; `notlink_command` stays), the
  text output (`mentions`, `impact`, `requirements`) prints no `link:` and no `or mark as a
  plain mention:` line for it, the post-edit hook's entry no `link:` and no `or mark:` line, and
  no `another reading names …; if that file is meant: <marker>` line (FR-030) for its
  `other_candidates` (the JSON member stays); its `--review` line has `suggested_type: null`
  (G4: an accept is refused). Replaces, for such a mention: 003's two resolutions `link_command`
  and `marker` on every mention entry, and FR-030's other-candidate line. A segment of `plumb related`/`plumb sections` in a generated file has
  `generated: true` (`Candidate.generated`, the shared segment fields), no `anchor_command`
  member (`None`), `anchor_name_required: false` (omitted) and no `anchor_hint`, and the text
  output of `plumb related` prints no `anchor:` line for it (`plumb sections` text prints none
  for any segment) (`plumb anchor` refuses every
  heading there, FR-042); the post-edit hook, for an edited generated file,
  starts its block with one line saying the file is generated and a regeneration overwrites the
  edit; `plumb guide` lists the globs and says never to edit such files.
  Replaces: 010 FR-035's "`anchor_command` (the US1 command, with `--line` when the heading text
  is not unique in `within`; never a command `plumb anchor` refuses: when the heading has no
  derived name (a non-ASCII letter or digit, D1, or an empty name), `anchor_command` is `null`
  and `anchor_name_required` is `true`, and the text output prints `anchor: plumb anchor
  --anchor <name> -- <scope> <heading>  (choose a name: the heading has no ASCII name)` …)" for
  a segment in a generated file (now: no command, no hint and no `anchor:` line, whatever its
  derived name).
- **FR-046** `plumb init`'s draft `[corpus]` question names the `generated` setting; plumb never
  detects generated files or sets the key itself.
  **Replaces** 009 contracts/draft-toml.md's `[corpus]` draft text ("exclude generated,
  vendored and throw-away files"), amended there.

Fixture `ab012-generated`, base files (every one): `plumb.toml` (`[corpus] generated =
["api/**"]`; doc types `api` with `dir = "api"` and `note` with `dir = "notes"`;
`[mentions] addresses = "see-also"` and `terms = "see-also"`; `[terms] field = "defines"`;
ref type `see-also`, soft); `api/orders.md` (`api-orders`, frontmatter by the generator with
`defines: [order line]` and no `refs`, unanchored `## Fields`, text naming `note-ferry` with no
reference, so G4 and G13 have an unlinked mention); `notes/ferry.md` (`note-ferry`, text "order
line"); `README.md` locating each row, excluded by `plumb.toml`. The base validates with exit 0.
Variants: G5 (in memory) adds to `api-orders`' frontmatter a `refs` map whose `see-also` list names
`note-ferry`;
G19 (in memory) adds `notes/quay.md` (`note-quay`) whose prose shares the rare words of `## Fields` and which has no mention to or from `api-orders` (so 011's mention exclusion keeps the `## Fields` segment in its `related` listing);
G8 (in memory) adds `api/new.md` without frontmatter (it would be `frontmatter.missing` in the
base); G16 (in memory) adds `AGENTS.md` (with an ID) to the corpus with `generated = ["api/**",
"AGENTS.md"]` and `**/.*/**` in `[corpus] exclude`, so the Codex bundle's other files
(`.agents/`, `.codex/`) are no corpus files;
G9–G12 run on `ab012-generated-errors/`, one subdirectory per case: `markers/` (G9's anchored
heading with its reference marker and G10's anchor marker are added there; the base keeps
`## Fields` unanchored for G3 and G19), `unknown-glob/` (G11), and for G12 `not-a-list/`,
`empty-entry/`, `bad-glob/`, `duplicate/`.

| Row | Situation | Expected |
|-----|-----------|----------|
| G1 | `plumb link api-orders see-also note-ferry` | `generated.file`, exit 1, nothing written |
| G2 | `plumb link note-ferry see-also api-orders` | written (a generated target is fine) |
| G3 | `plumb anchor api-orders Fields` with and without `--dry-run` | `generated.file`, exit 1, nothing written |
| G4 | `mentions --review` line `api-orders` → `note-ferry` accepted with a type; `--apply` | refused: `review.link-refused` with rule `generated.file`; nothing written |
| G5 | G5 variant (`api-orders` frontmatter `refs` names `note-ferry`); `plumb rename-id note-ferry note-boat` | `generated.file` listing `api/orders.md`; nothing written |
| G6 | `plumb rename-id api-orders api-items` | `generated.file`; nothing written |
| G7 | `plumb new api --title Shipments` | `generated.file`; no file created |
| G8 | G8 variant (`api/new.md` without an ID); `plumb adopt api "api/**"` | skipped, reason `generated` |
| G9 | `<!-- plumb:see-also note-ferry -->` under an anchored heading of `api/orders.md` | finding `generated.marker` at that line, exit 1; the reference is a graph edge |
| G10 | an anchor marker in `api/orders.md` | finding `generated.marker` |
| G11 | `generated = ["apix/**"]` | finding `generated.unknown` at the `generated` line, exit 1 |
| G12 | `generated = "api/**"`, `[""]`, `["api/["]`; `["api/**", "api/**"]` | schema error `invalid-value` for the first three, `duplicate-generated` for the last; exit 3 |
| G13 | `plumb mentions` | the mention `api-orders` → `note-ferry` has `generated: true`; its review line too; `plumb notlink api-orders note-ferry --text note-ferry --reason r` writes a record |
| G14 | post-edit hook after editing `api/orders.md` | the block starts with the generated-file line |
| G15 | a term declared in `api-orders`, written in `note-ferry` | term mention of `api-orders` (read as usual) |
| G16 | G16 variant (`AGENTS.md` in the corpus and in `generated`); `plumb plugin --host codex` (its bundle writes plumb's block into `AGENTS.md`) | `generated.file` for that file; nothing written |
| G17 | `plumb init` in a fresh repository | the draft's `[corpus]` question names `generated`; no `generated` key written |
| G18 | `plumb guide` | a `## Generated files` section directly after `## What plumb's results cover` lists `api/**` as generated, never to edit (no such section without `generated`) |
| G19 | `plumb sections api-orders --format json`; `plumb related note-quay` (text) in the G19 variant | sections JSON: the `## Fields` segment (an ASCII title: 0.1.9 gives it an `anchor_command`) has `generated: true`, no `anchor_command` member (`None`), no `anchor_name_required` member (false) and no `anchor_hint`; related text: the `## Fields` entry has no `anchor:` line (0.1.9 prints one) |
| G20 | `plumb guide --out api/orders.md`; `plumb view --out api/orders.md` | guide: `generated.file`, exit 1, the file's bytes unchanged (0.1.9: overwritten); view: refused as a corpus file, exit 5 (004 FR-003, unchanged) |
| G21 | `plumb mentions` (text, `--all`, JSON), `--review`, post-edit hook for `api/orders.md` | the mention `api-orders` → `note-ferry`: no `link_command` or `marker` member, no `link:` or `or mark …:` line, only the notlink line; review line `suggested_type: null`; the mention in `notes/ferry.md` keeps all three |
| G22 | `ab012-paths` with `generated = ["svc/guide.md"]`: `plumb mentions`, post-edit hook for `svc/guide.md` | PA1's mention keeps `other_candidates` in JSON but prints no `another reading names …; if that file is meant:` line, and no `link`/marker |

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
  suggestion the first replacement a reference from A may name that is not itself superseded
  and does not lie in A's own document, none when no replacement qualifies), unless the reference's own type has `replaces = true`, A is
  superseded, or A is, or is inside, one of T's replacements (containment as FR-051; a node
  that merely contains a replacement is not exempt). Soft references are never findings. No
  suggestion of any finding (`ref.unknown-target` hints included) names a target the reference
  would be `ref.superseded` for (001 R14's local rule; amended at the US6 review 012-us6-1); a
  `plumb rename-id` suggestion is checked for every reference the command would rewrite, not
  only the reported one (amended at review 012-us6-2).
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
`note-quay`, `note-old` (with an anchored `## Scope`, address `note-old#scope`, for S5),
`note-new`; `reg-dec@B3 supersedes reg-dec@B1` (marker in B3's row) unless a row says otherwise;
`README.md` locating each row and naming each variant, excluded by `plumb.toml`. Rows S5 and S8 run
on the S5 variant (in memory): `note-new`'s frontmatter declares `supersedes` `note-old`, so
`note-old` is superseded; S5 adds
`note-ferry requires note-old#scope`, S8 adds `note-old requires reg-dec@B1`. S7's hard case,
S10, S11 and S16 run on in-memory variants adding the row's references (S7: `supersedes` with
`class = "hard"`); S12 and S15 on `ab012-superseded-errors/`. S18 (S5 variant), S19, S20 and S21
were added at US6, S22 (S5 variant) at review 012-us6-2 (see their rows).

| Row | Situation | Expected |
|-----|-----------|----------|
| S1 | `note-ferry requires reg-dec@B1` | `ref.superseded` at the reference line, value `reg-dec@B1`, message names `reg-dec@B3`, suggestion `reg-dec@B3`; exit 1 |
| S2 | `note-quay see-also reg-dec@B1` | no finding; `requirements note-quay --soft` entry `reg-dec@B1` with `superseded_by` [`reg-dec@B3`] |
| S3 | `plumb impact reg-dec@B1` | `superseded_by` [`reg-dec@B3`] on the result; dependents listed as before |
| S4 | `plumb requirements note-ferry` | direct entry `reg-dec@B1` with `superseded_by` [`reg-dec@B3`]; text line ends "(superseded by reg-dec@B3)" |
| S5 | S5 variant; `note-ferry requires note-old#scope` | `ref.superseded` (the document contains the section) |
| S6 | `note-ferry requires reg-dec` (the register containing B1) | no finding |
| S7 | the `supersedes` reference itself, also when its type is `hard` | no finding |
| S8 | S5 variant; `note-old requires reg-dec@B1` (both superseded) | no finding (source superseded) |
| S9 | `reg-dec@B3 requires reg-dec@B1` | no finding (source is a replacement) |
| S10 | also `reg-dec@B4 supersedes reg-dec@B3`; `note-ferry requires reg-dec@B1` | finding names `reg-dec@B3` only (direct replacements); no suggestion: `reg-dec@B3` is itself superseded (FR-052; amended at review 012-us6-1, the first draft suggested it, which led to a new `ref.superseded`). On disk as `ab012-superseded-errors/chain/` |
| S11 | `reg-dec@B4` and `reg-dec@B5` both supersede `reg-dec@B2`; `note-ferry requires reg-dec@B2` | `superseded_by` [`reg-dec@B4`, `reg-dec@B5`]; message names both; suggestion `reg-dec@B4` |
| S12 | `replaces = "yes"` | schema error `invalid-value`, exit 3 |
| S13 | a schema without `replaces` | every output unchanged (no `superseded_by` member) |
| S14 | `plumb graph --format json` | node `reg-dec@B1` has `superseded_by` [`reg-dec@B3`]; nodes not superseded have none |
| S15 | `reg-dec@B3 supersedes reg-dec@B9` (`ref.unknown-target`) | no node superseded by it |
| S16 | `reg-dec@B1 supersedes reg-dec@B3` too (`supersedes` is soft) | no `cycle` finding (soft references do not propagate, so they form no cycle); both superseded: `reg-dec@B1` `superseded_by` [`reg-dec@B3`], `reg-dec@B3` `superseded_by` [`reg-dec@B1`]; no `ref.superseded` for the two `supersedes` references (FR-052: their type has `replaces = true`); S1's finding now names `reg-dec@B3`, itself superseded; no suggestion (`reg-dec@B3` is superseded by `reg-dec@B1`; amended at review 012-us6-1). On disk as `ab012-superseded-errors/mutual/` |
| S17 | post-edit hook after editing `notes/ferry.md` of S1 | its requirements line for `reg-dec@B1` ends "(superseded by reg-dec@B3)" |
| S18 | S5 variant; `note-new#plan` (a section of the replacing document) `requires note-old` | no finding: the source is inside the replacement `note-new` (FR-052 exempts by containment, as FR-051 defines superseded; added at US6 and decided at review 012-us6-1) |
| S19 | `reg-dec@B1 supersedes reg-dec@B1` instead of B3's marker | `ref.self`; a self-reference is no graph edge (FR-050), so nothing is superseded: no `ref.superseded`, no `superseded_by` (added at US6: self-replacement) |
| S20 | S5 variant; `note-ferry requires note-olx` | `ref.unknown-target` with no suggestion: `note-old` (the closest ID) would be `ref.superseded` (FR-052; added at review 012-us6-1). On disk as `ab012-superseded-errors/hints/` |
| S21 | `note-new#plan supersedes note-old#scope` only (no document-level `supersedes`); `note-new requires note-old#scope` | `ref.superseded` naming `note-new#plan`: `note-new` contains the replacement but is not inside it (FR-052; added at review 012-us6-1); no suggestion: the only replacement lies inside the source's own document, so naming it adds nothing (FR-052; amended at review 012-us6-2, the first draft suggested `note-new#plan`) |
| S22 | S5 variant; `note-mid` (anchored `## Scope`) required as `note-mid#scope` by `note-ferry` and from `note-new#plan`, locked, then deleted (`#scope` now held only by `note-old`) | `ref.deleted-target` at both references, neither with a suggestion: `plumb rename-id note-mid#scope note-old#scope` rewrites every reference to `note-mid#scope`, and `note-ferry`'s would become `ref.superseded`; without the `supersedes`, both suggest that command (FR-052; added at review 012-us6-2) |

### Cross-cutting

- **FR-060** Every new JSON member is additive (format 1): `mention_changes`, `already_anchored`, `dry_run`,
  `title_name`, `notlinks_problems` (anchor); `common_names`, `local_keys`, `config.quiet_names`,
  `UnusedMarker.paths`, `Mention.generated`, `Mention.other_candidates` (mentions); `generated`
  and `other_candidates` (review lines), `generated` (segments); `superseded_by` (impact,
  requirements, graph); `refused` (guide, FR-042). New rule codes: `quiet-name.unknown`, `generated.marker`,
  `generated.unknown`, `ref.superseded`, and the refusal code `generated.file`; new unused reason
  `not-a-candidate`; new schema error codes `quiet-names-without-names`, `duplicate-quiet-name`,
  `duplicate-generated`. JSON schemas regenerated.
- **FR-061** Behaviour changes are listed in the CHANGELOG with their upgrade effect: records
  covering more occurrences (FR-001), titles shared by several headings no longer names
  (FR-010), local labels (FR-020), `other_candidates` on path mentions (FR-030, advisory, no
  outcome changes), suffix and table-row markers (FR-031, FR-032), `not-a-candidate` markers
  listed by default (FR-033); and their effect on `plumb related` (011 FR-001/FR-002: unlinked
  and marked mentions exclude a pair, dismissed ones are no evidence): a mention that a record
  now dismisses by containment (US1, D25), that a shared title or `quiet_names` removes (US2,
  H23) or that a local label removes (US3, K23) no longer excludes its pair, and a marker
  selecting a suffix match moves the excluded pair to the selected file (US4, PA22).
  `other_candidates` (US4), generated files (US5) and superseded items (US6) change no pair.
- **FR-062** Byte-identical output across runs, thread counts and file enumeration order;
  `bench-gate` 3% `ir`, with any intended increase measured and recorded in docs/benchmarks.md.
  Budget class of every command 012 changes, each measured at 2,000 files (T048; the benches
  named below were superseded by the slim merge gate (PR #14, 2026-12-09), which keeps one `anchor` case at 200 files;
  the commands are measured by wall clock in docs/benchmarks.md):
  - single-file, under 200 ms: `anchor` and `anchor --dry-run` when the affected set A holds at
    most 10% of the documents (FR-009; benches `anchor_2000` and `anchor_2000_titles`, A = 200),
    `notlink <from> <to>` (it scans the document of `from` only), `link` and `new`
    (one file written), `impact <target>`, `requirements <target>`, `related <id>` and the
    post-edit hook;
  - corpus, under 2 s: `anchor` when A holds more than 10% of the documents, among them the two
    whole-corpus cases (FR-009 (a) a numbering's `sections` or `binds` names the new address,
    bench `anchor_2000_whole`; (b) a hub, bench `anchor_2000_hub`), `rename-id` (it
    rewrites every file that references the ID), `adopt`, `plugin`, `guide`, `init`,
    `notlink --prune`, `mentions` in every mode (listing, `--all`, `--review`, `--apply`; for
    `--apply` the per-file durable flush stays outside the budget, as 006 FR-063 decided),
    `validate`, `check`, `status`, `lock`, `graph`, `sections`, `related --all`, the stop
    hook, and `view` (US3's local labels reach its matched ranges, FR-024; its class and
    target unchanged from 004 FR-035).
- **FR-063** Version 0.1.10; docs/mentions.md, docs/onboarding.md, docs/hooks.md,
  examples/schema/plumb.toml, the shipped skills (`discover`, `relate`, `edit`, `maintain`,
  `onboard` where they name the changed behaviour) and `plumb guide` updated.

### Key Entities

- **Mention record coverage** (US1): a record and the occurrences it applies to by containment.
- **MentionChanges** (US1): `added`, `removed`, `changed`, `counts`.
- **CommonName**, **quiet_names** (US2).
- **LocalKey** (US3).
- **Other candidates**, **suffix match**, **not-a-candidate marker** (US4).
- **Generated file** (US5).
- **Superseded node**, **replacements** (US6).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** On `ab012-anchor`, anchoring every unanchored heading one by one leaves the number
  of dismissed occurrences and of records unchanged, and `plumb notlink --prune` prunes nothing.
- **SC-002** Every change in mention state that an anchor causes on the 012 fixtures is in its
  `mention_changes`, a changed member of any kind included, for every list FR-004 reports (all
  but the corpus-wide aggregates `common_terms` and `common_names`); checked against a full
  before/after `mentions --all` diff of those lists that compares every member of every element.
- **SC-003** On `ab012-titles`, anchoring a heading whose title another heading shares adds no
  mention.
- **SC-004** On `ab012-keys`, no occurrence of a local label is reported anywhere.
- **SC-005** Every path mention resolved by the ranking whose other readings name other files
  lists them in `other_candidates`, and no path that resolves in 0.1.9 changes its outcome
  without a marker (checked on every existing fixture by `guard_012_paths`: the path elements
  with `other_candidates` removed equal the c1d5710 output).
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
- The anchor's mention report covers what `plumb mentions --all` lists except the corpus-wide
  aggregates `common_terms` and `common_names` (FR-004); those, staleness, findings and the graph
  are reported by the commands that own them.

### Out of scope

- `related` hub ranking, hard-cycle policy, `coverage --to` shorthand, section-number (§)
  citations, review-line workflow nits (brief).
- Any inference of edges or statuses from natural-language words.
