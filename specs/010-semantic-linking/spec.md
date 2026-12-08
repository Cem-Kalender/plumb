# Feature Specification: semantic linking (anchor, related, sections, skill loop, evaluation)

**Feature Branch**: `010-semantic-linking`

**Created**: 2026-12-07

**Status**: Clarified 2026-12-07 (owner decisions D1–D4 and three clarify answers; other choices in
Assumptions)

**Input**: User description: "Feature 010: help an agent find semantic relationships between a
new (or changed) document and the rest of a plumb knowledge base, and make every relationship it
finds explicit and enforced." Owner-agreed scope (2026-12-07): (1) an anchor command; (2) a skill
loop for semantic links; (3) `plumb related`, a deterministic advisory candidate ranking; (4) a
section export for external retrievers; (5) an evaluation on a synthetic gold corpus. plumb's
core never infers an edge (Principles I and V): the agent judges, plumb narrows the search, makes
sections addressable, records decisions and enforces links.

## Overview

Today plumb narrows only by stated connections: `mentions` (IDs, names, keys, paths, 008 titles
and section numbers), `requirements`, `coverage`, `ref-profile`, `graph`, `impact`. A relation
with no textual trace (a procedure that implements a rule without naming it) is invisible, and a
section without an anchor cannot be linked until the agent hand-writes an anchor marker whose
syntax it must know. 010 closes both gaps without moving judgment into plumb:

- **US1** `plumb anchor` gives a section an address (deterministic name, never changes an
  existing anchor).
- **US2** the shipped skill text tells the agent how to find, judge, verify, anchor, link or
  reject a semantic relation.
- **US3** `plumb related` ranks candidate sections for a subject: a reading list with scores and
  reasons, never an edge.
- **US4** `plumb sections` exports every section with its address, prose and structural signals
  for any external retriever.
- **US5** a synthetic gold corpus and harness measure precision and recall per layer.

**Base**: 0.1.7 (spec 008, PR #8, branch `008-build` at e4bae1b). **Users**: AI agents (primary),
schema authors, human reviewers, CI.

**Terms** (in addition to 001–008's):

- **Segment**: the unit of US3 and US4: the text from a section heading (a top-level heading of
  level 2–6, 001's section rule, anchored or not) to the next such heading of any level; the text
  before a document's first such heading is its **head segment**. Every text block (003
  `TextBlock`) belongs to exactly one segment.
- **Segment address**: the anchored section's address (`<id>#<anchor>`) for an anchored
  heading's segment, the document ID for a head segment; an unanchored heading's segment has
  none and is located by **within** (the address of the innermost anchored section or document
  containing it), its heading text and its line.
- **Prose**: the text of a segment's text blocks (the mention scanner's input: link text yes;
  code, code spans, link destinations, HTML, markers and frontmatter no), minus every range the
  mention scanner matches as an address, key or path occurrence.
- **Word**: a maximal run of Unicode letters and digits in prose, folded as the mention
  matcher folds names (each character lowercased, final sigma as `σ`); hyphens, underscores and
  every other character separate words.
- **Signal family**: one kind of evidence US3 ranks by: `lexical`, `mention`, `vocabulary`
  (shared keys and terms), `neighbourhood` (shared link targets and sources), `schema`.

## Clarifications

### Session 2026-12-07 (owner)

- D1–D4 decided by the owner: the recommended option of each, as stated below. D5: 0.1.8;
  the timing of every release is the owner's call (0.1.7 is on hold).
- Q: Should `plumb related` also work on the whole knowledge base at once? → A: Yes:
  `plumb related --all [--limit n]` lists the top-n strongest unlinked pairs across the corpus,
  same signals and exclusions, each pair once (FR-037).
- Q: Should the post-edit hook show `related` candidates for an edited file? → A: One advisory
  pointer line only, nothing computed (FR-027).
- Q: Should the evaluation assert a minimum precision for `related`? → A: Yes: L1 precision@5 ≥
  60% over E1 and E2 subjects, E4 decoys counting as misses (SC-005). **Changed by the owner on
  2026-12-08** (see below).

### Session 2026-12-08 (owner)

- The first gold measurement gave L1 precision@5 = 20%: every E1/E2 subject has one planted
  target and a full list, so precision@5 cannot exceed 1/5; and the half rule left function
  words indexed in a corpus of short segments, so two shared function words made a candidate.
  Owner decision, "fix the noise and replace the metric": (1) lexical evidence needs a shared
  **distinctive** word (FR-032, row R34); (2) SC-005's precision@5 floor is replaced by two
  assertions over the E1 and E2 subjects: every planted target ranks above every E4 decoy listed
  for its subject, and the mean reciprocal rank of the planted targets is ≥ 0.8; the recall
  floors stay; precision@5 and @10 are recorded, not asserted (FR-051, SC-005, US5 scenario 3).

### Decisions

- **D1 Anchor names for non-ASCII headings.** Default: the derived name keeps ASCII letters and
  digits only; a heading with a non-ASCII letter or digit is refused (`anchor.name-required`)
  unless `--anchor <name>` is given. Alternatives: (b) drop non-ASCII characters silently
  (`Überprüfung` → `berpr-fung`); (c) a fixed transliteration table (a per-language list the
  owner's rules discourage).
- **D2 Rejecting a related candidate.** Default: `plumb notlink <subject> <candidate> --related
  --reason <why>` writes a `plumb.notlinks` record with member `"kind": "related"` and no `text`
  (0.1.7 reads such a line as malformed; CHANGELOG says so). Alternative: a separate
  `plumb.unrelated` file (no compatibility note, one more file to merge).
- **D3 New skill or a referenced section.** Default: a fifth shipped skill `discover`
  (`plumb-discover`), with a one-sentence pointer in `relate` and `onboard` (relate and onboard
  are ~20 characters under the 9,000-character cap, so the pointer is paid for by tightening
  their existing wording). Alternative: a `docs/semantic-linking.md` page that `relate` points
  to (agents may not read docs outside the skill folder).
- **D4 Anchor and link in one step.** Default: no `plumb link --anchor`; `related` and
  `sections` print a ready `anchor_command` for every unanchored segment, so the agent runs two
  exact commands. Alternative: `plumb link` accepts `--anchor-source/--anchor-target "<heading>"`.
- **D5 Release.** Default: 010 releases as 0.1.8 after 0.1.7 (both held by the owner).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An agent gives a section an address with one command (Priority: P1)

As an agent that wants to link to or from a section without an anchor, I run `plumb anchor
<file|id|id#anchor> "<heading>"` and get the section's address; I never write anchor syntax.

**Why this priority**: section-to-section links need addresses; every later story reports
unanchored candidates by the command that anchors them.

**Independent Test**: on `tests/fixtures/semantic-anchor/`, every A-row of the table gives its
outcome; `plumb validate` after each successful run reports no new finding.

**Acceptance Scenarios**:

1. **Given** `policies/retention.md` (ID `policy-retention`) with an unanchored `## Retention
   periods`, **When** `plumb anchor policy-retention "Retention periods"` runs, **Then** the line
   `<!-- plumb:anchor retention-periods -->` follows the heading, the output names
   `policy-retention#retention-periods` and `created: true`, and no fingerprint in the lock
   changes.
2. **Given** the heading is already anchored `retention`, **Then** nothing is written and the
   output names `policy-retention#retention` with `created: false` (exit 0).
3. **Given** two `## Exceptions` headings, **Then** the command is refused with
   `anchor.ambiguous-heading`, listing both lines and the commands with `--line`.
4. **Given** `plumb anchor policy-retention "Exceptions" --line 40` (the second heading's line),
   **Then** that heading is anchored (`exceptions`, or `exceptions-2` when `exceptions` is taken).
5. **Given** `--anchor retention` where `retention` already exists in the file, or a heading
   inside a blockquote, or a level-1 heading, **When** the command runs, **Then** it is refused
   (exit 1, nothing written; `anchor.duplicate`, `anchor.not-a-section`, `marker.level1`) and an
   existing anchor is never renamed or suffixed (must fail)

---

### User Story 2 - The shipped skill tells the agent how to make semantic links (Priority: P1)

As an agent connecting a new or changed document, the shipped skill gives me a loop: get
candidates, read both ends, judge with a rubric, have an independent verifier check, anchor,
link, or record a rejection, spending my reading budget by priority.

**Why this priority**: the quality of semantic links is the agent's judgment; without the loop
the commands of US1, US3 and US4 are used inconsistently.

**Independent Test**: `plumb skill discover` prints the loop (each step FR-020–FR-026 names);
every command in it passes `plumb check`; every shipped skill stays under the character cap; an
agent run on the US5 gold corpus follows it (US5).

**Acceptance Scenarios**:

1. **Given** `plumb skill`, **Then** it lists `discover` after `relate`; `plumb skill --install`
   writes `plumb-discover`.
2. **Given** the `discover` body, **Then** it contains the rubric (reference / plain mention /
   topic only), the instruction to choose the reference type from the repository skill's
   descriptions, the verifier step with the self-check fallback, and the priority order.
3. **Given** `relate` and `onboard`, **Then** each points to `discover` in one sentence.
4. **Given** an agent edits `policies/retention.md` (ID `policy-retention`), **Then** the post-edit
   hook's output ends with ``Semantic candidates: `plumb related policy-retention` (skill
   `discover`).`` and its exit code is unchanged; for a file without a usable ID no such line.
5. **Given** any shipped skill body of 9,000 characters or more, **Then**
   `shipped_bodies_stay_under_the_text_cap` fails; **given** a command in `discover` that
   `plumb check` rejects, **Then** the shipped-text test fails (must fail)

---

### User Story 3 - `plumb related` ranks where to read (Priority: P2)

As an agent with a subject document or section, `plumb related <subject>` gives me a ranked
reading list of other sections, each with a score and the reasons, excluding pairs already linked
or rejected; it never creates an edge.

**Why this priority**: it is the narrowing step of the loop; without it the agent reads the whole
knowledge base.

**Independent Test**: on `tests/fixtures/semantic-related/`, every R-row gives its outcome; the
output is byte-identical across runs, file orders and 1/8 threads; `validate`, `graph`, `lock`,
`stale`, `impact` outputs are unchanged by its presence.

**Acceptance Scenarios**:

1. **Given** `proc-archive` shares the rare words "cold storage" and "tape" with
   `policy-retention#retention-periods` and no link exists, **When** `plumb related proc-archive`
   runs, **Then** that section is in the list with a `lexical` reason naming the shared words.
2. **Given** a section with no prose that references the same rare target as the subject,
   **Then** it is listed with a `neighbourhood` reason only.
3. **Given** a candidate already linked to the subject in either direction, or a `related`
   not-a-link record for the pair, **Then** it is not listed (counted in `excluded`).
4. **Given** an unanchored candidate segment, **Then** it is listed with `address: null`, its
   `within`, heading, line and `anchor_command`.
5. **Given** two files whose only common token is an anchor name, or a pair whose only shared
   section is boilerplate present in most documents, **When** `plumb related` runs, **Then**
   neither is listed, and running `plumb validate`, `plumb graph` and `plumb lock --check` before
   and after gives byte-identical output (must fail)

---

### User Story 4 - Every section is exportable for an external retriever (Priority: P3)

As an agent with a host search tool or a local embedding model, `plumb sections` gives me every
segment with its address (or anchor command), type, prose and structural signals as JSON, so my
retriever returns addresses I can anchor and link.

**Why this priority**: meaning-only relations (no shared words) need retrieval plumb will not
ship; the export makes plumb's addresses the common key.

**Independent Test**: on `tests/fixtures/semantic-related/`, every X-row gives its outcome; MCP
`sections` equals the CLI.

**Acceptance Scenarios**:

1. **Given** the fixture, **Then** `plumb sections --format json` lists every segment of every
   document with a usable ID, sorted by path then line, with `prose` equal to US3's indexed text.
2. **Given** `plumb sections policy-retention`, **Then** only that document's segments.
3. **Given** the documented embedding recipe, **Then** it uses only `plumb sections` output and
   returns segment addresses or anchor commands (docs only; no network or model in plumb).
4. **Given** a file without a usable ID, **Then** its segments are not listed and it is counted
   in `skipped`; a segment's `prose` never contains frontmatter, a marker or a link destination
   (must fail)

---

### User Story 5 - The team knows how good the semantic layers are (Priority: P3)

As the owner, I get precision and recall per layer on a synthetic gold corpus with planted
semantic links and decoys, recorded in the docs, so later changes (and the A/B rerun on the
client copy, the owner's decision) are measured, not guessed.

**Why this priority**: measures US2–US4; not needed to use them.

**Independent Test**: `cargo test -p plumb --test semantic_eval` prints the per-layer table and
asserts the SC-005 floors; `docs/semantic-linking.md` records the numbers.

**Acceptance Scenarios**:

1. **Given** the gold corpus, **Then** the harness reports precision@k and recall@k for layers
   L0 (mentions), L1 (L0 + related) and, when a local embedding run's output file is supplied,
   L2 (L1 + export recipe), per planted class.
2. **Given** the gold truth file, **Then** every planted link class (E-rows) has at least three
   instances and every decoy class at least three.
3. **Given** a change that drops L1 recall@10 on the rare-word or structure-only class below its
   floor, lowers the mean reciprocal rank of the E1 and E2 planted targets below 0.8, or ranks an
   E4 decoy above a planted target of its subject, **Then** the harness test fails (must fail)

### Edge Cases

Each story's requirements end with its edge-case table; every row is a required test (SC-006).

## Requirements *(mandatory)*

"001/FR-0xx" … "008/FR-0xx" refer to earlier specs; every earlier requirement stays in force.

### US1: anchor command

**Rule.** The heading named in the scope gets an anchor marker as the first line of its marker
block, its name derived from the heading text, or the explicit `--anchor`; an existing anchor is
reported, never changed; anything not exactly one anchorable heading is refused.

- **FR-001**: `plumb anchor <scope> <heading> [--line <n>] [--anchor <name>]` MUST accept a scope
  that is a corpus file path, a document ID or a section address of a document with a usable,
  unambiguous ID; the candidates are the top-level headings of level 2–6 inside the scope's range
  whose heading text (008/FR-030's rendered, collapsed, trimmed text) equals `<heading>`
  byte-exact, narrowed by `--line` to the heading starting on that line.
- **FR-002**: Exactly one candidate MUST be anchored; several is `anchor.ambiguous-heading`
  listing each line and its command with `--line`. With no candidate: if a heading with that text
  exists in the scope inside a container, `anchor.not-a-section`; else if one exists at level 1,
  `marker.level1`; else `anchor.no-heading` (hint: the closest heading text in the scope,
  `hints::closest`). Refusals exit 1 and write nothing (as `plumb link`).
- **FR-003**: An already anchored candidate MUST be reported with its address and `created:
  false`, exit 0, nothing written; `--anchor` naming another value is then
  `anchor.exists`, exit 1. When another marker of the file declares the same anchor, the
  address is ambiguous: `anchor.duplicate` at the heading's marker line, value the anchor, with
  a hint to rename one of the two markers, exit 1.
- **FR-004**: The derived name MUST be: the heading text lowercased (ASCII), each maximal run of
  characters other than `a-z0-9` replaced by one `-`, leading and trailing `-` removed, cut to at
  most L bytes at the last `-` boundary (or at L when none), where L is 48 or the schema's
  `[anchor] max_len` when smaller, so a derived name is always a valid anchor (SC-001); if it is
  already an anchor in the file, the first free of `<name>-2`, `<name>-3`, …, the base cut
  further so the suffixed name stays within L. A heading with a non-ASCII letter or digit
  (D1) or an empty derived name is `anchor.name-required` (hint: rerun with `--anchor`).
- **FR-005**: `--anchor <name>` MUST be used as given: not a valid anchor is `anchor.format`,
  already an anchor in the file is `anchor.duplicate`; never suffixed.
- **FR-006**: The marker line MUST be inserted directly after the heading (after a setext
  underline), before any existing marker line, with the file's line ending; no other byte
  changes. Fingerprints and staleness are unchanged (markers are not canonical content, 001
  rule 1); the new node is unlocked until `plumb lock`.
- **FR-007**: Output (text and JSON, `schemas/anchor.schema.json`): `address`, `path`, `line`
  (the marker line), `created`, and on refusal the finding with rule, location, value, hint. MCP
  tool `anchor` takes `scope`, `heading`, `line`, `anchor` and returns the same result.
- **FR-008**: `rename-id` semantics are unchanged; an anchor created here is renamed like any
  other.

| # | Situation | Outcome |
|---|---|---|
| A1 | unique unanchored `## Retention periods` | `retention-periods` inserted, `created: true` |
| A2 | heading already anchored `retention` | address reported, `created: false`, nothing written |
| A3 | A2 with `--anchor keep` | `anchor.exists`, nothing written |
| A4 | derived `exceptions` already used in the file | `exceptions-2` |
| A5 | `exceptions` and `exceptions-2` used | `exceptions-3` |
| A6 | two `## Exceptions` in scope | `anchor.ambiguous-heading`, both lines listed |
| A7 | A6 with `--line` of the second | second anchored |
| A8 | A6 with scope `policy-retention#archive` containing one of them | that one anchored |
| A9 | `> ## Quoted` (heading in a blockquote) | `anchor.not-a-section` |
| A10 | `# Title` (level 1) | `marker.level1` |
| A11 | `## !!!` (empty derived name) | `anchor.name-required` |
| A12 | `## Überprüfung` (D1) | `anchor.name-required`; with `--anchor ueberpruefung` anchored |
| A13 | `--anchor Bad_Name` | `anchor.format` |
| A14 | `--anchor retention` already in the file | `anchor.duplicate` |
| A15 | heading text 80 characters | name cut to ≤ L bytes (48, or `max_len` when smaller) at a `-` |
| A16 | ``## The `ttl` field`` | name `the-ttl-field` (heading text includes the code span's content) |
| A17 | setext heading (`Title` / `---`) | marker after the underline |
| A18 | heading with reference markers but no anchor (`anchor.required`) | anchor inserted first; the finding disappears |
| A19 | CRLF file | inserted line ends with CRLF |
| A20 | `## Notes` inside a fenced code block only | `anchor.no-heading` |
| A21 | file without a usable ID | `anchor.no-document` |
| A22 | after A1: `plumb stale`, lock fingerprints | unchanged; `status` names the unlocked node |
| A23 | heading anchored `same`, another heading of the file also anchored `same` | `anchor.duplicate` at the marker line |

### US2: skill loop

**Rule.** One shipped skill states the loop; every command it names is a real command; every
shipped skill stays under the cap.

- **FR-020**: A shipped skill `discover` (D3) MUST state the loop for a subject (a new or changed
  document, or one chosen by priority): (a) run `plumb mentions <subject>` and decide stated
  connections first (the `relate` skill); (b) `plumb related <subject>` and, where the host has a
  retriever, the `plumb sections` recipe; (c) read both ends of each candidate (the subject's
  section and the candidate's), never only the reasons.
- **FR-021**: The rubric MUST classify each candidate: **reference** (one side's correctness
  depends on, implements, constrains or derives from the other) → `plumb link` from the
  dependent side (source) to the side it depends on (target), whichever of the two is the subject; **plain
  mention** (the text names the other without depending on it) → mention marker; **topic only**
  (similar subject, no dependency) → reject. The reference type is chosen from the repository
  skill's reference-type descriptions; hard when a change in the target could make the source
  wrong (as `relate`).
- **FR-022**: Before linking, a second, independent check MUST be made: where the host supports
  subagents, a verifier given only the two addresses, both texts, the proposed type and the
  rubric (not the proposer's reasoning) confirms or rejects; otherwise the agent re-reads both
  ends against the rubric as a separate step. A disagreement is a rejection or a question for
  the user, never a link.
- **FR-023**: To link a section that has no address the agent MUST run the candidate's
  `anchor_command` (US1), then `plumb link` with section addresses where only that part matters.
- **FR-024**: A rejected candidate MUST be recorded with `plumb notlink <subject> <candidate>
  --related --reason <why>` (D2), so no agent proposes it again; both addresses must resolve
  (else `notlink.unknown`), the pair need not be currently listed. A pair already recorded, in
  either order and whatever the reason, is refused (`notlink.already-dismissed`, as the mention
  form); so is a pair `related` can never list: an item with itself, or a document or section
  with a node inside it (`notlink.never-listed`). Nothing is written on a refusal.
- **FR-025**: Reading budget priority MUST be stated: the subject's own candidates first; then
  documents `plumb coverage` reports as gaps; then hubs (most incoming references in `plumb
  graph`); stop when the user's budget or the candidate list is exhausted, and report what was
  not read.
- **FR-026**: `relate` and `onboard` MUST point to `discover` in one sentence; `docs/onboarding.md`
  stays equal to `onboard` (009); every shipped body stays under 9,000 characters (the existing
  test), shortened wording keeping every rule; every command in shipped text passes `plumb
  check` (008/FR-046's test). The passages shared with `plumb guide` are unchanged (008/FR-042).

- **FR-027**: The post-edit hook (every host) MUST end its output for an edited file that is a
  document with a usable ID with one advisory line naming the exact command and the skill:
  ``Semantic candidates: `plumb related <id>` (skill `discover`).``; nothing is computed for
  it (no index, no ranking), it never changes the hook's exit code or decision, and a file
  without a usable ID gets no line. The lines come after the capped text and the cap keeps room
  for them, so the whole output stays within the hook cap; near the cap the capped part keeps
  fewer entries and its truncation notice counts them. When the lines would take more than a
  quarter of the cap, one line replaces them: ``Semantic candidates: `plumb related <id>` for
  each of the N edited documents (skill `discover`).``

### US3: related

**Rule.** Candidates are the segments of other nodes not linked to or rejected for the subject;
each signal family ranks them by its own score; the reading list is their reciprocal-rank fusion
with fixed tie-breaks.

- **FR-030**: `plumb related <subject> [--limit <n>]` MUST accept a document ID, a section address
  or a corpus file path with a usable ID (else `related.no-subject`, exit 1). The **subject
  range** is the document or section range; **candidates** are the segments of documents with a
  usable ID outside the subject range, excluding segments of the subject's own document when
  the subject is a document, and segments enclosing the subject.
- **FR-031**: A candidate MUST be **excluded** (counted in `excluded`, never listed) by one
  rule. Every node first counts as the node of the smallest segment holding it (a segment's node
  is its address, else its `within`; so an entry or a nested section counts as the anchored
  section or document enclosing it). Two nodes are in a **containment relation** when they are
  equal or one encloses the other. Each declared reference X–Y of the graph, and each `related`
  not-a-link record X–Y, excludes the pair (subject s, candidate segment c, c's node n) when, in
  either orientation, X and s are in a containment relation and Y and n are in a containment
  relation (a reference excludes first: `excluded.linked`, else `excluded.notlinked`). For a
  link B#x–A (B#y a sibling of B#x): subject A excludes B's head (B encloses B#x) and B#x, and
  still lists B#y, which may need its own link; subject B excludes every segment of A; subject
  B#x excludes A; subject B#y lists A's segments.
- **FR-032**: **lexical**: an inverted index over the words of every segment's prose. A word whose
  document frequency (segments containing it) exceeds half the segments is a stop word and is
  not indexed. A segment whose folded word sequence equals that of a segment in another document
  is boilerplate: its words count nowhere. The query is the set of distinct non-stop words of the
  subject range; a candidate's score is BM25 (k1 = 1.2, b = 0.75, IDF `ln(1 + (N − df + 0.5) /
  (df + 0.5))`) summed over shared words; a candidate with fewer than two distinct shared words,
  or with no shared **distinctive** word, has no lexical evidence. A word is distinctive when
  its document frequency df satisfies df² ≤ N; a shared word that is not distinctive still adds
  its BM25 term to a candidate that has a distinctive one. (Rationale: one word joins
  df(df − 1)/2 pairs of segments; for a distinctive word that is under N/2, so the candidates
  such words make grow linearly with the corpus, while a word in a fixed share of the segments
  joins a share of all N² pairs, which is noise at any size; research R7.) N counts every segment; a segment's length dl counts all its words,
  heading words included and stop words included, also when the segment is boilerplate; avgdl
  is the sum of all segments' dl over N. Reasons list the shared words by contribution (at most 5).
- **FR-033**: Evidence lands on the smallest segment holding the occurrence, definition or
  reference end (an entry in an unanchored subsection gives evidence to that unanchored
  segment); exclusion stays by node (FR-031). **mention**: the subject range mentions the
  candidate's node (or the candidate the subject) by any 003–008 mention that FR-031 does not
  exclude (a linked mention's pair is excluded);
  score = number of such occurrences. **vocabulary**: keys (006) and terms (001) that both sides cite or define, scored
  by Σ ln(N / segments citing or defining it). **neighbourhood**: targets both reference
  (coupling) and sources referencing both (co-citation), at node level, scored by Σ ln(N /
  in-degree resp. out-degree). **schema**: a `min` constraint (001) from the subject's type to
  the candidate's type or back that is unmet: the constrained side has fewer references matching
  the constraint's selector (reference type or class) to documents of the other type than
  `min` (a coverage gap); score 2 per such constraint, counted once whatever the direction
  (also when both types are the same: the subject as the constrained side first). A met constraint gives no schema evidence: it says nothing
  about which document is missing, and it would list every document of the other type for
  every subject. Anchor names, IDs and link destinations are never words; they enter only through
  these families.
- **FR-034**: Each family MUST rank the candidates with evidence by its score (descending, then
  path, then line); a candidate's **score** is Σ over families of 1 / (60 + rank). The list is
  sorted by score descending, then path, then line, cut to `--limit` (default 20; `omitted`
  counts the rest). Scores are computed in a fixed order and printed rounded to 6 decimals;
  ranks use exact values.
- **FR-035**: Each entry MUST carry: path, document ID, type, segment address or `null` with
  `within`, `heading`, `line` and `anchor_command` (the US1 command, with `--line` when the
  heading text is not unique in `within`; never a command `plumb anchor` refuses: when the
  heading has no derived name (a non-ASCII letter or digit, D1, or an empty name),
  `anchor_command` is `null` and `anchor_name_required` is `true`, and the text output prints
  `anchor: plumb anchor --anchor <name> -- <scope> <heading>  (choose a name: the heading has no
  ASCII name)`, the name derived by US1's own rule), `heading_path`, `score`, and per family with evidence its score, rank
  and reasons (`lexical`: shared words; `mention`: kind, text, line; `vocabulary`: key or term;
  `neighbourhood`: shared addresses; `schema`: constraint and counts). Output also has
  `subject`, `excluded`, `omitted`, and `link_hint`: the `plumb link` and `plumb notlink
  --related` command forms. MCP tool `related` equals the CLI.
- **FR-037**: `plumb related --all [--limit <n>]` MUST rank candidate **pairs** across the corpus:
  every document with a usable ID is a subject (FR-030–FR-034 unchanged); a pair of documents
  {A, B} with any reference or `related` record between any node of A and any node of B is never
  listed (FR-031 with s = A and n = B: every node of a document is in a containment relation
  with it); `excluded` sums the single-subject counts as before. Each other unordered pair of
  documents {A, B} is listed at most once, as its highest-scoring entry among A's candidates in B
  and B's candidates in A (ties: the entry whose subject path sorts first). Pairs are sorted by score
  descending, then the lower end's (path, line), then the higher end's (path, line), the subject
  end's line counting as 1, cut to `--limit` (default 50; `omitted` counts the rest); each entry carries both ends (FR-035 fields for each) and the
  reasons of the side that scored higher. A subject argument together with `--all`, or
  neither, is `related.usage`, exit 2. MCP tool `related` takes `all: true` and equals the CLI.
- **FR-036**: `related` MUST live outside the deterministic core: a separate crate
  (`plumb-related`) that reads the parsed corpus, the graph, the mention scan and
  `plumb.notlinks`; `plumb-core` never depends on it, and no result of `validate`, `check`,
  `lock`, `stale`, `impact`, `requirements`, `graph`, `coverage` or `status` reads it.

| # | Situation | Outcome |
|---|---|---|
| R1 | candidate shares two rare words with the subject | listed, `lexical` reason names them |
| R2 | candidate shares one rare word only | no lexical evidence |
| R3 | file full of links, almost no prose, shares a rare target | listed by `neighbourhood` only |
| R4 | two files share only an anchor name (`retention`) | not listed |
| R5 | candidate linked from the subject | excluded |
| R6 | candidate's section links to the subject's document | excluded (either direction) |
| R7 | `related` not-a-link record for the pair, written in reverse order | excluded |
| R8 | identical `## Document history` segment in most documents | stop words / boilerplate: not listed by it |
| R9 | identical boilerplate in two documents only | boilerplate: no lexical evidence |
| R10 | candidate segment of three words, two shared rare words | listed (BM25 length normalisation) |
| R11 | German prose with compounds; non-ASCII letters | folded words matched (`Prüfung` = `prüfung`) |
| R12 | CJK prose without spaces | one word per letter run (documented limit; export recipe instead) |
| R13 | unanchored candidate | `address: null`, `within`, heading, line, `anchor_command` |
| R14 | R13 with a heading text twice in `within` | `anchor_command` carries `--line` |
| R15 | subject is a section | candidates include the same document's other segments, not its own or enclosing ones |
| R16 | subject prose names `rule-payment-terms` | not a word; `mention` reason |
| R17 | both cite key `E4` | `vocabulary` reason `E4` |
| R18 | `late-fee` in one, `late fee` in the other | same words `late`, `fee` |
| R19 | words in a code span, fenced code, frontmatter or marker | not indexed |
| R20 | link text "cold storage" with destination `archive.md` | words `cold`, `storage`; destination not a word |
| R21 | `min = 1` constraint subject type → candidate type, unmet | `schema` reason, score 2 |
| R22 | subject with no prose and no structure | empty list, exit 0 |
| R23 | equal scores | order by path, then line |
| R24 | file without a usable ID as subject | `related.no-subject`, exit 1 |
| R25 | 1 vs 8 threads, shuffled file order | byte-identical output |
| R26 | `--all`: A lists a segment of B and B lists a segment of A | one entry for {A, B}, the higher score |
| R27 | `--all`: an already-linked or rejected pair | not listed (counted in `excluded`) |
| R28 | `--all` with a subject argument | `related.usage`, exit 2 |
| R29 | `min = 1` constraint subject type → candidate type, met | no `schema` evidence (not listed by it) |
| R30 | unanchored candidate whose heading has a non-ASCII letter (`## Übersicht`) | `anchor_command: null`, `anchor_name_required: true`; `plumb anchor --anchor x -- <within> Übersicht` succeeds |
| R31 | candidate's document references an entry (`note-decisions@D1`) of the subject's anchored section | excluded from both sides, counted in `excluded.linked`, absent from `--all` |
| R32 | link B#x → A; B's head, B#x and sibling B#y all share words with A | subject A: B's head and B#x excluded, B#y listed; subject B and B#x: A excluded; subject B#y: A listed |
| R33 | `--all`: a section-level link between A and B, other sections of the two sharing words | the pair {A, B} absent |
| R34 | candidate shares two or more words with the subject, none distinctive (each df² > N, not a stop word) | no lexical evidence (not listed by it); with one distinctive shared word more, listed and the others add to its score |

### US4: section export

**Rule.** Every segment of every document with a usable ID, with the US3 definitions, as one
JSON list.

- **FR-040**: `plumb sections [<file|id>...]` MUST list segments sorted by path then line, each
  with: path, document ID, type, level (0 for a head segment), heading, line range, segment
  address or `null` with `within` and `anchor_command` (FR-035), `heading_path` (the heading
  texts from the document down), `prose` (US3's prose, text blocks joined by `\n`, excluded
  inline elements as one space), and `signals`: outgoing and incoming references of the
  segment's node, mentions (kind, target, text), keys and terms cited or defined.
- **FR-041**: Files without a usable ID MUST be counted in `skipped` with their paths; arguments
  naming nothing are refused (`sections.unknown`, exit 1). MCP tool `sections` equals the CLI,
  subject to the MCP list limit (`truncation`).
- **FR-042**: `docs/semantic-linking.md` MUST document an embedding recipe: export, embed each
  `prose` with a local model, query by the subject's prose, map hits back to addresses or anchor
  commands, then the US2 loop. plumb ships no model, no network call, no new non-deterministic
  dependency.

| # | Situation | Outcome |
|---|---|---|
| X1 | anchored section | `address` = `<id>#<anchor>` |
| X2 | unanchored heading | `address: null`, `within`, `anchor_command` |
| X3 | unanchored heading text twice in `within` | `anchor_command` with `--line` |
| X4 | text before the first heading | head segment, address = document ID, level 0 |
| X5 | unanchored `###` below anchored `## Archive` | `within` = `…#archive`, `heading_path` both |
| X6 | file without a usable ID | not listed, in `skipped` |
| X7 | segment with only a table of links | listed, `prose` the link texts, references in `signals` |
| X8 | heading inside a list item | content of the enclosing segment |
| X9 | argument naming nothing | `sections.unknown` |
| X10 | MCP `sections` vs CLI | equal |

### US5: evaluation

**Rule.** A hand-written truth set scores each layer per class; floors are asserted, numbers are
recorded.

- **FR-050**: `tests/fixtures/semantic-gold/` MUST be a synthetic corpus (≥ 40 documents, invented
  domain) with `expected/gold.json`: planted links (subject, target address, class) and decoys
  (subject, candidate, class), each class E1–E5 with ≥ 3 instances; no planted link is declared.
- **FR-051**: `crates/plumb/tests/semantic_eval.rs` MUST compute for each subject precision@k and
  recall@k (k = 5, 10) per class for L0 (unlinked mentions), L1 (L0 ∪ `related` top-k) and, when
  `PLUMB_EVAL_EMBEDDINGS=<file>` names a JSON list of (subject, address) hits from the recipe,
  L2, and for L1 the reciprocal rank of each planted target (1 / its position in the subject's
  `related` list, 0 when not listed) and whether it is listed above every E4 decoy of its
  subject; it prints the table and asserts the SC-005 floors (precision@k recorded only).
- **FR-052**: `docs/semantic-linking.md` MUST record the table, the plumb version and, for an
  agent run of the US2 loop on the gold corpus (owner-run, Claude only, outside CI), its links
  and rejections scored against the truth set.

| # | Class | Planted as | Expected |
|---|---|---|---|
| E1 | rare shared words | link, ≥ 2 shared rare words | L1 finds it |
| E2 | structure only | link, shared key, term or rare target, no shared rare words | L1 finds it |
| E3 | meaning only | link, no shared word or structure | L0/L1 miss it (recorded); L2 measured |
| E4 | decoy: same words, different meaning | no link | may be listed; the agent rejects |
| E5 | decoy: boilerplate | no link | never listed by `lexical` |

### Cross-cutting

- **FR-060**: For every existing command and MCP tool, output and exit codes MUST be
  byte-identical to 0.1.7's, except: `skill` list and `skill --install` (US2), the post-edit
  hook's added pointer line (FR-027; a post-edit text cut at the cap keeps fewer entries, and its
  truncation notice counts them), MCP `tools/list` (three new tools; the `skill` tool's
  description and name list gain `discover`), the MCP `initialize` instructions' skill list
  (gains `discover`), the `relate` and `onboard` bodies (FR-026), `notlink` (accepts `--related`)
  and `plumb.notlinks` readers (a `related` record is never counted as an unused mention
  record, so `mentions` counts stay as in 0.1.7).
- **FR-061**: New JSON results (`anchor`, `related`, `sections`) MUST carry format 1 and committed
  schemas in `schemas/`; the new refusal codes (`anchor.no-heading`, `anchor.ambiguous-heading`,
  `anchor.not-a-section`, `anchor.name-required`, `anchor.exists`, `anchor.no-document`,
  `related.no-subject`, `related.usage`, `sections.unknown`, `notlink.unknown` for a `--related` address that
  does not resolve, `notlink.never-listed` for a `--related` pair `related` never lists: the same
  address twice or one address enclosing the other) are not validation rules; `anchor.format`,
  `anchor.duplicate` and `marker.level1` keep their 001 meaning.
- **FR-062**: All output MUST be deterministic: byte-identical across runs, file orders and 1/8
  threads; no LLM, embeddings, network, clock or randomness.
- **FR-063**: Performance targets: `anchor` and `related <one subject>` under 200 ms, `sections`
  and `related --all` under 2 s, at 2,000 files on reference hardware; instruction-count benchmarks for each; the 3%
  gate unchanged.
- **FR-064**: Fixtures MUST be synthetic; docs (`README.md` command table, `docs/semantic-linking.md`,
  `docs/exit-codes.md`) and a CHANGELOG entry cover every command, option, record kind and the
  FR-060 differences, including that 0.1.7 reads a `related` record as malformed.

### Key Entities

- **Segment**: path, document, level, heading, heading path, line range, address or (within,
  anchor command), prose, signals.
- **Related entry**: segment fields, score, per-family score, rank and reasons.
- **Anchor result**: address, path, line, created; or refusal finding.
- **Not-a-link record** (extended): `kind: "related"`, from, to, reason.
- **Gold truth**: planted links and decoys with class.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** (US1): 100% of A-rows give their outcome; 0 existing anchors changed in any run;
  `validate` after every successful run reports no new finding.
- **SC-002** (US2): `discover` contains every FR-020–FR-025 step; the hook pointer (FR-027) appears
  for 100% of edited documents with a usable ID and never changes an exit code; 100% of commands in shipped
  text pass `plumb check`; every shipped body < 9,000 characters.
- **SC-003** (US3): 100% of R-rows give their outcome; 0 already-linked or rejected pairs listed;
  `validate`, `graph`, `lock`, `stale`, `impact` byte-identical before and after `related` and
  `sections` runs, and equal to 0.1.7's on every pre-010 fixture.
- **SC-004** (US4): 100% of X-rows give their outcome; every listed `anchor_command` succeeds when
  run on a copy of the fixture; an entry with `anchor_name_required` succeeds once a valid
  `--anchor <name>` is added.
- **SC-005** (US5): on the gold corpus, L1 recall@10 ≥ 90% for E1 and ≥ 80% for E2; over the E1
  and E2 planted links, every planted target listed above every E4 decoy listed for its subject,
  and mean reciprocal rank ≥ 0.8; E5 decoys never in a `lexical` top-10; L0, L1 (and L2 when
  run) recall@k and precision@k recorded per class (precision is recorded, not asserted: owner,
  2026-12-08).
- **SC-006**: every row of the A, R, X and E tables is a test.
- **SC-007**: outputs byte-identical across varied file order and 1/8 threads; FR-063 targets met;
  the instruction-count gate passes; every pre-010 golden passes apart from the FR-060 list.

## Assumptions

- D1–D4 are the owner's decisions of 2026-12-07; D5 (0.1.8) stands, release timing is the owner's.
- Segments include unanchored headings so the agent sees every section; only anchored ones have
  addresses (001), and US1 is the one way to give one.
- The stop-word rule (document frequency over half the segments), the boilerplate rule (identical
  folded word sequence in another document), the two-shared-words minimum, the distinctive-word
  rule (df² ≤ N; owner, 2026-12-08), BM25 constants and
  the fusion constant 60 are fixed, general rules, not per-language lists or tuned per corpus.
- Fixed-point or otherwise platform-stable arithmetic is a plan decision; byte identity is
  required on every platform plumb ships.
- `related` and `sections` run on demand only: the post-edit hook (which only prints the FR-027
  pointer), `status` and `check` do not call them (cost and Principle V).
- No on-disk index: the index is built per call (a cache would be optimisation only).
- The A/B rerun on the client copy is the owner's decision and outside this feature; no client
  content appears in fixtures or docs.

### Out of scope

- Any inferred edge in the core; `related` results never enter validation, graph, impact, lock,
  staleness, `status` or hooks.
- Embeddings, models or network inside plumb; LSH or other approximate indexes.
- Changes to 008 resolution rules or mention kinds.
- The 0.1.7 release and the 008 A/B test.
