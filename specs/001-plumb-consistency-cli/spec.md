# Feature Specification: plumb — Knowledge Base Consistency CLI

**Feature Branch**: `001-plumb-consistency-cli`

**Created**: 2026-11-26

**Status**: Draft

**Input**: User description: "Build "plumb", a CLI tool that keeps a markdown knowledge base of 1,000+ cross-referenced files consistent when AI agents and humans edit it."

## Overview

When an agent changes knowledge in one file, other files that depend on it may need to change too.
Leaving the discovery of those dependents to the agent is unreliable: it misses files, and nobody
notices. plumb makes dependencies explicit, validates them, and tells the agent deterministically
which files must be reviewed after an edit. It makes edits complete; it does not judge whether
content is correct.

**Users**: AI coding agents (primary, via commands and agent hooks), humans who author and review
knowledge files, and CI pipelines.

**Authoring model**: agents write the knowledge files; humans read and review them, mainly through
raw git diffs in pull requests. Syntax is therefore strict and agent-oriented, but every marker,
lock entry and acknowledgement must read clearly in a raw diff.

**Example domain**: the example schema and fixture corpus model a policy-style knowledge base with
four document types: regulations, rules, procedures and definitions. Typical hard dependencies are
procedure → rule → regulation; definitions are referenced from everywhere, mostly as soft
references.

## Clarifications

### Session 2026-11-26

- Q: Do references appear only in frontmatter, or also inline in body text? → A: Frontmatter for
  file-level references; inline HTML-comment markers directly under the section heading for
  section-level anchors and references: `<!-- plumb:anchor <anchor-id> -->` and
  `<!-- plumb:<reference-type> <target-id>[#<anchor-id>] -->`. A marker not directly under a
  heading, or with an unknown reference type, is a validation error.
- Q: Who authors files? → A: Agents write the files; humans read and review them, mainly through
  raw git diffs in pull requests.
- Q: Which document types does the first schema need? → A: Rules, regulations, procedures and
  definitions. Procedure requires rule, rule requires regulation; definitions are referenced from
  everywhere, mostly as soft references.
- Q: What counts as a formatting-only change for staleness? → A: Fingerprints are computed over a
  canonical rendering of the parsed markdown, not raw bytes. Whitespace, blank lines, reflow, list
  marker style, emphasis marker style and whitespace inside plumb markers are formatting; changes to
  text, numbers, link targets, table cells, heading text, adding or removing emphasis and adding or
  removing list items are content. See "Canonicalization rules".
- Q: When does `plumb lock` run, and which lock does CI compare a pull request against? → A: The
  agent's finish hook runs lock once the stale check passes, and the lock is committed with the
  change. CI computes staleness against the target branch's lock and checks that the PR's lock
  equals what `plumb lock` would produce. Lock merge conflicts are never resolved by hand: take
  either side and re-run `plumb lock`.
- Q: Where are acknowledgements stored? → A: One acknowledgements file at the corpus root, next to
  the lock, one sorted entry per acknowledgement. `plumb ack --prune` removes acknowledgements tied
  to dependency versions older than the current lock; it is meant for the main branch only and never
  changes staleness results.
- Q: Can a document's ID ever change, and how is a reference to a deleted ID reported? → A: IDs
  never change except through `plumb rename-id`, which rewrites the ID, every reference to it, the
  affected acknowledgements and the lock in one step. A reference to an ID that existed at the last
  lock is reported as "target deleted since last lock (was at `<path>`)", separately from "unknown
  ID".
- Q: When impact includes soft references, whose soft referrers are listed? → A: Only the direct
  soft referrers of the changed item (its section, enclosing sections and file), marked as soft and
  not followed further.
- Q: Can markers sit under a heading of any level? → A: Levels `##` to `######` only. A marker
  under a `#` heading is a validation error that points to frontmatter for file-level references.
- Q: How exactly are impact results ordered? → A: One entry per reference source (file or
  section); sorted by distance (hard references on the shortest path, direct = 1), then by address
  in plain byte order; each entry lists the references that reached it.
- Q: Should validate report a cycle of hard dependencies, and how severe is it? → A: Error by
  default; the schema can allow cycles per reference type. Reported per strongly connected
  component: sorted member addresses plus one shortest example cycle starting at the smallest
  address, with file and line per reference. Impact uses the same form. Output and runtime stay
  linear.
- Addition: plumb markers are excluded from fingerprints entirely; they are dependency metadata,
  not content, so adding, removing or rewriting a marker never causes staleness by itself.
- Addition: `plumb rename-id` also renames or moves section anchors, rewriting every reference,
  acknowledgement and lock entry in one step; a section moved by hand is reported under FR-009a.
- Q: Are headings nested in containers (blockquotes, list items, footnotes) sections? → A: No
  (user decision during implementation). Only top-level headings form sections and marker
  blocks; a nested heading is content of the enclosing section, and markers under it are
  misplaced (FR-007c).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Validate the knowledge base (Priority: P1)

As an agent or CI job, I run `plumb validate` and get every schema violation in the knowledge base:
missing or duplicate IDs, references to unknown IDs or anchors, untyped or malformed references,
invalid frontmatter and duplicate anchors. Each finding states the file, line, rule, offending
value and a concrete fix. Where possible, the fix includes a deterministic suggestion (for example
"did you mean `rule-payment-terms`?"). The exit code tells a hook whether validation passed,
without parsing text.

**Why this priority**: Every other capability depends on a correct reference graph. If references
are silently broken, impact and staleness results are wrong without anyone knowing.

**Independent Test**: Run validation on a clean fixture corpus (expect zero findings and a passing
exit code) and on the same corpus with deliberately injected errors (expect exactly the injected
errors and a failing exit code).

**Acceptance Scenarios**:

1. **Given** a corpus where every file has valid frontmatter, a unique ID and only resolvable
   typed references, **When** the user runs validation, **Then** zero findings are reported and
   the exit code signals success.
2. **Given** a file that references the unknown ID `rule-paymnet-terms` while `rule-payment-terms`
   exists, **When** the user runs validation, **Then** one finding is reported with the file, line,
   rule "unknown reference target", the value `rule-paymnet-terms`, a fix, and the suggestion
   `rule-payment-terms`; the exit code signals failure.
3. **Given** two files that declare the same ID, **When** the user runs validation, **Then** a
   finding is reported for each occurrence, each naming the other location.
4. **Given** a reference without a type, or with a type the schema does not define, **When** the
   user runs validation, **Then** it is reported as an error and is not added to the graph.
5. **Given** a file with two identical anchors, **When** the user runs validation, **Then** both
   anchor locations are reported.
6. **Given** any corpus, **When** the user requests machine-readable output, **Then** the result is
   versioned structured output containing every finding with the same fields as the human output.
7. **Given** a `<!-- plumb:requires rule-payment-terms#grace-period -->` marker that sits in the
   middle of a paragraph instead of directly under a heading, **When** validation runs, **Then** it
   is reported as a misplaced marker and is not added to the graph.
8. **Given** a marker `<!-- plumb:needz rule-payment-terms -->` with a reference type the schema
   does not define, **When** validation runs, **Then** it is reported as an unknown reference type,
   with a suggestion if a near-identical type exists.
9. **Given** an ordinary markdown link to another knowledge file, **When** validation and graph
   construction run, **Then** no reference is created from it.
10. **Given** a schema constraint "every procedure MUST have at least one `requires` reference to a
    rule", and a procedure with no such reference, **When** validation runs, **Then** a constraint
    finding is reported with the file, the line of its frontmatter, the violated constraint, the
    actual count (0) and a fix naming the missing reference type and target document type.
11. **Given** a schema constraint "a regulation MUST NOT have a hard dependency on a procedure", and
    a regulation section with a `requires` marker pointing to a procedure, **When** validation runs,
    **Then** a constraint finding is reported at the marker's line with the offending target.
12. **Given** hard references forming a cycle A → B → C → A, of a reference type for which the
    schema does not allow cycles, **When** validation runs, **Then** one error is reported for the
    component, listing A, B and C in byte order and the example cycle A → B → C → A with each
    reference's file and line.
13. **Given** the same cycle, but the schema allows cycles for that reference type, **When**
    validation runs, **Then** no cycle finding is reported.
14. **Given** a section moved by hand from `rule-a` to `rule-b` while references still point to
    `rule-a#grace-period`, **When** validation runs, **Then** each reference is reported as "target
    deleted since last lock (was at `<path>`)", and the fix suggests
    `plumb rename-id rule-a#grace-period rule-b#grace-period`.

---

### User Story 2 - See what an edit affects (Priority: P1)

As an agent that just edited a file or section, I run `plumb impact` on it and get the dependents I
must review. By default only hard dependencies are followed; soft references are included only on
request. Direct dependents are listed separately from transitive ones, sorted by review priority.
Cycles are handled safely.

**Why this priority**: This is the core value: turning "which other files might need to change?"
from a guess into a complete, deterministic list.

**Independent Test**: On a fixture corpus with a known dependency graph, run impact on chosen
targets and compare the output to the expected direct and transitive dependent lists.

**Acceptance Scenarios**:

1. **Given** file B declares a hard dependency on section `C#limits`, and file A declares a hard
   dependency on B, **When** the user runs impact on `C#limits`, **Then** B is listed as a direct
   dependent and A as a transitive dependent.
2. **Given** a section with no hard dependents but many soft references to it, **When** the user
   runs impact on it with default options, **Then** the impact list is empty.
3. **Given** the same section, **When** the user runs impact including soft references, **Then** the
   direct soft referrers of that section, its enclosing sections and its file are listed and
   clearly marked as soft; soft referrers of its hard dependents are not listed.
4. **Given** a cycle of hard dependencies A → B → C → A, **When** the user runs impact on A,
   **Then** the command terminates, each file is listed once at its shortest distance, and the
   cycle component is reported as its sorted member addresses plus one shortest example cycle
   starting at the smallest address.
5. **Given** a file X depends on file C as a whole, **When** the user runs impact on section
   `C#limits`, **Then** X is listed, because a change to any section changes the file.
6. **Given** the user passes the path of the edited file instead of its ID, **When** impact runs,
   **Then** the result is the same as when passing the ID.

---

### User Story 3 - Detect stale knowledge (Priority: P2)

As a CI job, I run `plumb stale` and get every file whose hard dependencies changed since the last
lock. `plumb lock` records a content fingerprint per section. Formatting-only changes, as defined by
a documented normalization, do not make dependents stale.

**Why this priority**: Impact helps an agent that knows what it changed. Staleness catches changes
nobody followed up on, including edits made without plumb in the loop.

**Independent Test**: Lock a fixture corpus, change a section that has hard dependents, and check
that exactly those dependents are reported; then make a formatting-only change elsewhere and check
that nothing new is reported.

**Acceptance Scenarios**:

1. **Given** a locked corpus where B hard-depends on `C#limits`, **When** the content of `C#limits`
   changes and stale runs, **Then** B is reported as stale, naming `C#limits` as the changed
   dependency.
2. **Given** a locked corpus, **When** a section is only re-wrapped, its list markers changed from
   `-` to `*` and its emphasis markers from `*` to `_`, and stale runs, **Then** no file is
   reported as stale.
3. **Given** a locked corpus, **When** one number in a table cell of a section with hard dependents
   changes, and stale runs, **Then** those dependents are reported as stale.
4. **Given** a corpus with unresolved stale dependents, **When** the user runs lock, **Then** the
   lock is refused and the unresolved dependents are listed.
5. **Given** B is stale because `C#limits` changed, and B itself has since been updated, **When**
   stale runs, **Then** B is reported as resolved by update and does not fail the check.
6. **Given** no lock exists yet, **When** stale runs, **Then** the user is told that no baseline
   exists, and the exit code distinguishes this from "no stale files".
7. **Given** a pull request that changes `C#limits` and also commits an updated lock, but neither
   updates nor acknowledges B, **When** CI computes staleness against the target branch's lock,
   **Then** B is reported as unresolved and the check fails.
8. **Given** a pull request whose committed lock differs from what lock would produce, **When** CI
   runs the lock check, **Then** the check fails.
9. **Given** a lock merge conflict, **When** the user takes either side and re-runs lock, **Then**
   the resulting lock is identical whichever side was taken, and the CI lock check passes.
10. **Given** a validation finding in a file untouched since the committed lock, and no unresolved
    stale dependents, **When** the user runs lock, **Then** the lock is written and the untouched
    finding is listed but does not block; **When** validation runs, **Then** it still reports the
    finding and fails.
11. **Given** an edit that only adds a reference marker with an unknown target, **When** the user
    runs lock, **Then** the file counts as touched and the lock is refused.

---

### User Story 4 - Acknowledge a review (Priority: P2)

As an agent or human, after reviewing a flagged dependent and deciding no change is needed, I run
`plumb ack` with a mandatory reason. The acknowledgement is tied to the specific version of the
dependency that triggered it: if the dependency changes again, the dependent is flagged again.
Acknowledgements are stored in a form that shows up clearly in a git diff and can be reviewed in a
pull request.

**Why this priority**: Not every upstream change requires a downstream edit. Without a recorded,
reviewable way to say "checked, no change needed", flags are either ignored or worked around.

**Independent Test**: Make a dependent stale, acknowledge it, confirm it is no longer unresolved;
then change the dependency again and confirm it is flagged again.

**Acceptance Scenarios**:

1. **Given** B is stale because of `C#limits`, **When** the user acknowledges B against `C#limits`
   with a reason, **Then** B is reported as acknowledged and does not fail the stale check.
2. **Given** the user omits the reason, **When** ack runs, **Then** it is refused with an error.
3. **Given** B was acknowledged against version 2 of `C#limits`, **When** `C#limits` changes to
   version 3, **Then** B is stale again.
4. **Given** an acknowledgement was added, **When** the change is viewed as a diff, **Then** the
   diff shows one readable entry with the dependent, the dependency, the dependency version and the
   reason.
5. **Given** the user tries to acknowledge a dependent that is not currently stale against that
   dependency, **When** ack runs, **Then** it is refused with an explanation.
6. **Given** acknowledgements tied to dependency versions older than the current lock, **When**
   the user runs `plumb ack --prune`, **Then** exactly those entries are removed, and stale reports
   the same result before and after.
7. **Given** a successful lock, **When** the acknowledgements file is inspected, **Then** lock has
   not removed any entry.
8. **Given** a union-merged acknowledgements file with unsorted and duplicate lines, **When**
   validation runs, **Then** it reports the file as not canonical; **When** the user runs
   `plumb ack --normalize`, **Then** the file is rewritten canonically and validation passes.

---

### User Story 5 - Enforce completion in agent loops (Priority: P2)

As a developer, I configure agent hooks so that after a markdown edit the agent receives the impact
list automatically, and the agent cannot finish its task while flagged dependents are neither
updated nor acknowledged.

**Why this priority**: Commands only help if they are run. Hooks make the check automatic and turn
"the agent forgot" into "the agent cannot finish".

**Independent Test**: Feed recorded hook inputs to the hook entry points: after an edit to a section
with hard dependents, confirm the completion check blocks with the list of dependents and the
resolution options, and allows finishing after they are updated or acknowledged.

**Acceptance Scenarios**:

1. **Given** hooks are configured, **When** the agent edits a knowledge file, **Then** the agent
   receives the impact list for that edit without running a command itself.
2. **Given** an edit created unresolved stale dependents, **When** the agent tries to finish,
   **Then** finishing is blocked and the agent is told which dependents remain and how to resolve
   them (update or acknowledge).
3. **Given** all flagged dependents were updated or acknowledged, **When** the agent tries to
   finish, **Then** finishing is allowed and the lock is updated so it can be committed with the
   change.
4. **Given** an edit to a markdown file outside the knowledge base, **When** the hook runs, **Then**
   it does nothing and does not block.

---

### User Story 6 - Scaffold correctly (Priority: P3)

As an agent, I run `plumb new` with a document type to create a file with a valid generated ID and
complete frontmatter, and `plumb link` to insert a correctly typed reference between two IDs, so I
never write the reference syntax by hand.

**Why this priority**: Prevents errors at the source; validation already catches them afterwards.

**Independent Test**: Create files and links only through these commands on an empty corpus and
confirm validation reports zero findings.

**Acceptance Scenarios**:

1. **Given** a schema with document type `rule`, **When** the user creates a new `rule` with a
   title, **Then** a file is created with an ID in the schema's format and all required frontmatter
   fields present, and validation of that file passes (apart from required values the user must
   still fill in, which are listed).
2. **Given** a generated ID would collide with an existing one, **When** new runs, **Then** it is
   refused with the colliding file named.
3. **Given** two existing IDs and a reference type, **When** the user links them, **Then** a
   correctly typed reference is inserted and validation passes.
4. **Given** the same link already exists, **When** link runs again, **Then** nothing changes.
5. **Given** an unknown ID, anchor or reference type, **When** link runs, **Then** it is refused
   with the same finding and suggestion validation would give.
6. **Given** a locked corpus where many files reference `rule-payment-terms` and some
   acknowledgements involve it, **When** the user runs `plumb rename-id` to
   `rule-payment-conditions`, **Then** the file, every reference, the affected acknowledgements and
   the lock are rewritten in one step, validation passes and no document becomes stale.
7. **Given** the new ID already exists, **When** rename-id runs, **Then** it is refused and nothing
   is changed.

---

### User Story 7 - Detect duplicate definitions (Priority: P3)

As a reviewer, I get a finding when the same defined term is declared in more than one file, so
each fact lives in one place.

**Why this priority**: Duplicated definitions are a common source of drift, but the knowledge base
remains usable without this check.

**Independent Test**: Declare the same term in two files of a fixture corpus and confirm one
finding listing both locations.

**Acceptance Scenarios**:

1. **Given** two files that both declare the term "payment term", **When** validation runs,
   **Then** a duplicate-definition finding lists both locations.
2. **Given** the declarations differ only in letter case or surrounding whitespace, **When**
   validation runs, **Then** they are treated as the same term.
3. **Given** a file mentions "payment term" in prose without declaring it, **When** validation
   runs, **Then** no finding is produced.

---

### User Story 8 - Generate agent guidance (Priority: P3)

As a developer, I run `plumb guide` to generate agent instructions (for example a Claude Code skill)
from the schema descriptions, so the guidance never drifts from what validation enforces.

**Why this priority**: Improves agent behavior up front, but agents can work from command output
alone.

**Independent Test**: Generate guidance, change a description in the schema, regenerate, and confirm
the guidance changed accordingly; confirm the check mode detects outdated guidance.

**Acceptance Scenarios**:

1. **Given** a schema, **When** guide runs, **Then** the output covers every document type, field
   and reference type (with its class) using the schema's descriptions, plus the commands an agent
   must run after editing.
2. **Given** unchanged schema, **When** guide runs twice, **Then** the outputs are byte-identical.
3. **Given** committed guidance that no longer matches the schema, **When** guide runs in check
   mode, **Then** it fails and reports that the guidance is out of date.

---

### User Story 9 - Export the graph (Priority: P3)

As a developer, I run `plumb graph` to export the full dependency graph as structured data for
visualization or analysis elsewhere.

**Why this priority**: Useful for analysis, not required for keeping the knowledge base consistent.

**Independent Test**: Export the graph of a fixture corpus and compare it to the expected node and
edge set.

**Acceptance Scenarios**:

1. **Given** a valid corpus, **When** graph runs, **Then** the export contains every file and
   anchored section as a node and every declared reference as an edge with its type, class and
   source location.
2. **Given** a corpus with validation errors, **When** graph runs, **Then** the export is marked
   incomplete and the errors are reported; it is never presented as complete.

---

### Edge Cases

- A file is moved or renamed: no reference breaks, because references use IDs, not paths.
- A heading's text changes: no reference breaks, because anchors are explicit, not derived from
  heading text.
- An anchor is removed while other files still reference it: validation reports every dangling
  reference.
- A markdown file without frontmatter inside the corpus: reported as missing ID and type, unless the
  schema excludes it by pattern.
- Malformed YAML frontmatter: reported as an error with location; the file's references are
  reported as unprocessed, and the run is marked incomplete.
- `plumb.toml` is missing or invalid, or a document type, field or reference type lacks a
  description: every command fails with a schema error before reading the corpus.
- A file or section depends on itself: reported as a self-reference finding.
- Nested sections: a change in a subsection changes its parent section and its file.
- Unanchored headings: their content belongs to the nearest enclosing anchored section, or to the
  file.
- Impact on an ID or anchor that does not exist: an error with a suggestion, not an empty list.
- A dependency is deleted after a lock: validation reports each reference to it as "target deleted
  since last lock (was at `<path>`)", and the staleness check reports its dependents as stale.
- A marker under a level-1 (`#`) heading: reported as an error whose fix points to frontmatter.
- An agent edits the lock or acknowledgements file by hand: the CI lock check catches any lock that
  differs from what lock would produce; a hand-written acknowledgement must still match the current
  dependency fingerprint to have any effect.
- Two branches add acknowledgements concurrently: the stored form merges without conflict when the
  entries differ.
- Files with different line endings or encodings: line endings are normalized; non-UTF-8 files are
  reported as errors.
- A plumb marker inside a fenced code block or inline code: it is code content, not a marker, and
  creates no anchor or reference.
- A heading with two anchor markers, or a reference marker under a heading without an anchor
  marker: reported as errors.
- A comment that starts with `plumb:` but does not parse as a marker: reported as a malformed
  marker, never ignored.
- An HTML comment that does not start with `plumb:`: ordinary content, not a marker.
- A heading's text changes but its anchor marker stays: references to the anchor still resolve; the
  section's fingerprint changes (heading text is content), so its hard dependents become stale.

## Requirements *(mandatory)*

### Functional Requirements

**Schema**

- **FR-001**: plumb MUST read a single schema file, `plumb.toml`, at the corpus root, defining
  document types, required frontmatter fields, ID format, anchor ID format, reference types with
  their class and whether cycles are allowed for them (FR-018a), reference constraints (FR-013a),
  the term-declaration form, and which files belong to the corpus. The marker syntax
  itself is fixed (FR-006a, FR-007a); the schema defines which reference types the markers may
  use.
- **FR-002**: Every document type, field and reference type in the schema MUST carry a
  human-readable description of when to use it; a missing description is a schema error.
- **FR-003**: Every reference type MUST belong to exactly one class: hard dependency or soft
  reference.
- **FR-004**: Validation, scaffolding, graph construction and guidance MUST derive their rules from
  the schema only; no rule may exist that the schema does not express.

**Knowledge files, anchors and references**

- **FR-005**: A knowledge file MUST be a markdown file with frontmatter containing at least a stable
  unique ID and a document type.
- **FR-005a**: An ID MUST NOT change except through `plumb rename-id`, which in one step rewrites
  the ID in its file, every reference to it (frontmatter and markers), every affected entry in the
  acknowledgements file and the lock. Either all of these are rewritten or none are. A rename alone
  MUST NOT make any document stale; this follows from FR-020d, because the rewritten parts are
  excluded from fingerprints. A rename alone MUST NOT make any file touched either (FR-024): for
  each file it rewrites, rename-id updates the file's source hash in the lock to the rewritten
  content, but only if the file was untouched before the rename; a file that was already touched
  stays touched.
- **FR-005b**: `plumb rename-id` MUST also accept section addresses, to rename or move an anchor
  (for example `rule-a#grace-period` to `rule-b#grace-period`). It rewrites every reference,
  acknowledgement and lock entry from the old address to the new one in the same single step, and
  the lock entry keeps its fingerprint under the new address.
  - Within one file, it also rewrites the anchor marker.
  - Across files, the section must already have been moved (the old address no longer exists and the
    new one does); the command does not move section text. Both files' own fingerprints change
    because their content changed, so their file-level dependents are flagged as usual.
  - A section moved by hand without this command is reported under FR-009a. If the same anchor
    exists in exactly one other file, the fix suggests the matching rename-id command.
- **FR-006**: A section anchor MUST be an explicit identifier written by the author, matching the
  schema's anchor ID format, unique within its file, and addressable as `<file-id>#<anchor-id>`.
  Anchors MUST NOT be derived from heading text.
- **FR-006a**: An anchor MUST be declared with the marker `<!-- plumb:anchor <anchor-id> -->`
  placed directly under the heading of the section it names.
- **FR-007**: A reference MUST name its target by ID (optionally with an anchor), never by path, and
  MUST carry a reference type.
- **FR-007a**: File-level references MUST be declared in the file's frontmatter, each with a
  reference type and a target `<target-id>[#<anchor-id>]`.
- **FR-007b**: Section-level references MUST be declared with the marker
  `<!-- plumb:<reference-type> <target-id>[#<anchor-id>] -->` placed directly under the heading of
  the source section, for example `<!-- plumb:requires rule-payment-terms#grace-period -->`. A
  section that declares references MUST also declare an anchor.
- **FR-007c**: "Directly under a heading" means the markers form a block that starts on the first
  non-blank line after the heading, contains only markers and blank lines, and ends at the first
  other content. The heading MUST be level 2 to 6 (`##` to `######`) and MUST be a top-level
  heading: a heading nested in a container (blockquote, list item, footnote, definition list)
  is content of the enclosing section — it neither starts nor ends a section — and any marker
  under or after it is a validation error (`marker.misplaced`). A marker anywhere else,
  including under a level-1 (`#`) heading, is a validation error; for a level-1 heading the fix
  points to frontmatter for file-level references.
- **FR-007d**: Markers MUST be invisible when the markdown is rendered and MUST each occupy their
  own line, so that they read clearly in raw diffs.
- **FR-007e**: Every comment starting with `plumb:` outside code MUST parse as a valid marker; a
  malformed marker or a marker with an unknown reference type is a validation error. Markers inside
  code blocks or inline code are content, not markers.
- **FR-008**: plumb MUST NOT create references or edges that the author did not declare, whether
  from prose, headings, similar names, path mentions or ordinary markdown links.

**Validation**

- **FR-009**: Validation MUST report: missing IDs, duplicate IDs, IDs not matching the schema format,
  missing or unknown document types, missing or invalid required frontmatter fields, malformed
  frontmatter, references to unknown IDs or anchors, untyped references, references with unknown
  types, malformed markers, misplaced markers, multiple anchors under one heading, section
  references without an anchor, duplicate anchors, self-references, reference constraint
  violations (FR-013a), disallowed cycles (FR-018a), duplicate term declarations, an
  acknowledgements file not in canonical form, conflicting acknowledgement entries and malformed
  acknowledgement entries.
- **FR-010**: Each finding MUST state the file, line, rule, offending value and a concrete fix.
- **FR-011**: Where a plausible correct value exists (for example a near-identical existing ID),
  the fix MUST include a suggestion. Suggestions MUST be deterministic and MUST NOT affect which
  findings are reported or the exit code.
- **FR-012**: A malformed reference MUST be an error; it MUST NOT be silently skipped. If any file
  could not be processed, the result MUST be marked incomplete.
- **FR-009a**: A reference to an ID or anchor that is absent now but present in the committed lock
  MUST be reported as "target deleted since last lock (was at `<path>`)", distinct from "unknown
  ID", which is used for IDs never recorded in the lock.
- **FR-013**: Validation MUST report all findings in one run, not stop at the first.
- **FR-013a**: The schema MUST let reference types declare constraints between document types:
  - **cardinality**: a minimum and/or maximum number of references of a given type (or class) from
    a document of type X to documents of type Y, for example "every procedure MUST have at least one
    `requires` reference to a rule";
  - **direction**: a prohibition on references of a given type (or class) from documents of type X
    to documents of type Y, for example "a regulation MUST NOT have a hard dependency on a
    procedure".
  A document's references are counted across its frontmatter and all its section markers.
  Each constraint MUST carry a description (FR-002).
- **FR-013b**: A constraint violation MUST be a validation error with the same reporting
  requirements as other findings (FR-010–FR-012): file, line (the offending reference, or the
  frontmatter for a missing one), the violated constraint, the offending value or actual count,
  and a concrete fix.

**Impact**

- **FR-014**: Impact MUST accept a file ID, a file path or a section (file ID plus anchor) as the
  changed item.
- **FR-015**: A change to a section MUST be treated as a change to that section, its enclosing
  sections and its file; dependents of any of these are affected.
- **FR-016**: By default impact MUST follow only hard dependencies, transitively. Soft references
  MUST be included only on request. When included, impact MUST list only the direct soft referrers
  of the changed item (its section, enclosing sections and file), marked as soft; soft referrers of
  hard dependents are not listed, and nothing is followed onward from a soft referrer.
- **FR-017**: Impact MUST list direct dependents separately from transitive dependents, sorted by
  review priority, defined exactly as follows:
  - each entry is the source of a reference: a file (`<id>`) or a section (`<id>#<anchor>`);
  - the primary sort key is distance: the number of hard references on the shortest path from the
    changed item, where direct dependents have distance 1 (a dependent reached through an enclosing
    section or the file of the changed item, per FR-015, is also at distance 1);
  - the secondary sort key is the address, compared in plain byte order, so a file sorts just before
    its own sections;
  - each entry lists the references (source file and line) through which it was reached at its
    shortest distance.
- **FR-018**: Impact MUST terminate on cycles and list each dependent once, at its shortest
  distance. Impact MUST report every cycle component it traversed in the form defined in FR-018b.
- **FR-018a**: Validation MUST report cycles in the propagation graph as errors. The propagation
  graph is the relation impact follows: hard references, plus "a change to a section is a change to
  its enclosing sections and its file" (FR-015). Cycles are detected per strongly connected
  component (a maximal group of addresses that can all reach each other). A component is an error
  if any hard reference inside it has a reference type for which the schema does not allow cycles;
  cycles are disallowed unless the schema allows them for that reference type. Self-references are
  reported by their own rule (FR-009), not as cycles.
- **FR-018b**: Each cycle component MUST be reported once, with:
  - its member addresses, sorted in byte order;
  - one example cycle: the shortest cycle through the component's smallest address, starting at
    that address (ties broken by the byte order of the address sequence), with each reference's file
    and line, and containment steps marked as such.
  Detection and reporting MUST take time and output size linear in the size of the graph; individual
  cycles are never enumerated.

**Lock and staleness**

- **FR-019**: Lock MUST record a content fingerprint for every file and anchored section, computed
  over a canonical rendering of the parsed markdown, not over raw bytes.
- **FR-020**: The canonicalization rules below MUST be documented for users and MUST be the only
  definition of "formatting-only change". Each rule MUST be covered by a fixture pair (before and
  after) asserting stale or not stale.

**Canonicalization rules**

Two versions of a section (or file) have the same fingerprint if and only if their canonical
renderings are equal.

- **FR-020a** — Formatting (MUST NOT cause staleness):
  - whitespace and blank lines, including trailing whitespace, line endings and indentation that
    does not change the document structure;
  - line wrapping and reflow of text within a paragraph, list item or table cell;
  - list marker style (`-`, `*`, `+`);
  - emphasis marker style (`*` versus `_`, `**` versus `__`);
  - whitespace inside plumb markers (for example `<!--plumb:anchor  x-->` versus
    `<!-- plumb:anchor x -->`); this follows from FR-020d.
- **FR-020b** — Content (MUST cause staleness):
  - any change to text or numbers;
  - any change to link targets;
  - any change to table cells;
  - any change to heading text;
  - adding or removing emphasis;
  - adding or removing list items.
- **FR-020c** — Derived rules (needed to make the two lists above complete and testable):
  - whitespace inside fenced code blocks and inline code is content, because it is significant
    there;
  - any difference that remains in the parsed document structure and is not listed in FR-020a or
    FR-020d is content. When in doubt, a change is content: a false "stale" is preferred over a
    missed one;
  - frontmatter is compared as parsed data: key order and quoting style are formatting; any value
    change is content, except for the dependency metadata excluded by FR-020d.
- **FR-020d** — Dependency metadata is excluded from fingerprints entirely. It is not content:
  - plumb markers (anchor and reference markers) are removed before a section's or file's
    canonical rendering is computed, so adding, removing or rewriting a marker never causes
    staleness by itself;
  - for the same reason, the file-level references in frontmatter and the frontmatter ID field
    are excluded from the file fingerprint;
  - fixture pairs MUST cover adding, removing and rewriting an anchor marker, a reference marker
    and a frontmatter reference, each asserting no staleness, and a pair where a marker change
    coincides with a text change, asserting staleness.
- **FR-021**: A dependent is stale when a direct hard dependency's fingerprint differs from the one
  recorded in the baseline lock. The baseline is the committed lock by default; stale MUST accept
  another lock as baseline (in CI: the target branch's lock). Staleness is not propagated
  transitively; a dependent of a stale file becomes stale only when that file actually changes.
- **FR-022**: For each stale dependent, stale MUST report the changed dependency and a resolution
  status: unresolved, resolved by update (the dependent or its referencing section changed since the
  baseline lock), or acknowledged.
- **FR-023**: Stale MUST fail only on unresolved dependents, and MUST distinguish "no baseline
  exists" from "nothing is stale".
- **FR-024**: Lock MUST refuse while unresolved stale dependents exist or while validation findings
  exist in files added or changed since the committed lock, listing them. A file counts as added or
  changed ("touched") when it is absent from the committed lock or its source hash differs from the
  one recorded there. The source hash is computed over the normalized content (`\r\n` → `\n`, a
  leading UTF-8 byte order mark removed), never over raw disk bytes, so a checkout with different
  line endings (for example Windows with `core.autocrlf=true`) touches nothing. Unlike fingerprints,
  it includes markers and frontmatter, so marker-only and reference-only edits count. Findings in
  untouched files do not prevent locking; `plumb validate` in CI still reports and fails on every
  finding in the corpus.
- **FR-025**: The lock record MUST be stored in a text form that is stable, sorted and readable in a
  git diff. For every file it MUST also record a source hash (FR-024). For every ID and section
  address it MUST record the file path at lock time, so that
  deleted targets can be reported with their last known location (FR-009a).
- **FR-025a**: Lock MUST be run by the agent's finish hook once the completion check passes, and
  the updated lock is committed together with the change. Humans MAY run it by hand.
- **FR-025b**: Lock MUST offer a check mode that fails when the committed lock differs from what
  lock would produce for the current corpus. CI MUST run this check and MUST compute staleness
  against the target branch's lock, so that a pull request cannot hide stale dependents by updating
  its own lock.
- **FR-025c**: Lock merge conflicts MUST NOT be resolved by hand. The documented procedure is to
  take either side and re-run `plumb lock`; because lock output is deterministic, the CI check in
  FR-025b guarantees the result.
- **FR-025d**: Lock entries are keyed by ID, so moving or renaming a file changes only the recorded
  path. A new file or anchor has no baseline entry and is not stale against anything; a deleted file
  or anchor disappears from the next lock.

**Acknowledgements**

- **FR-026**: Ack MUST require a dependent, the dependency it is acknowledged against, and a
  non-empty reason.
- **FR-027**: An acknowledgement MUST record the dependency's fingerprint at the time of
  acknowledgement and MUST stop applying as soon as that fingerprint changes.
- **FR-028**: Ack MUST refuse to acknowledge a dependent that is not currently stale against the
  given dependency.
- **FR-029**: Acknowledgements MUST be stored in one acknowledgements file at the corpus root, next
  to the lock, as one readable entry each, in sorted order, so that each addition shows as a
  self-contained change in a git diff and concurrent additions merge cleanly. Acknowledging never
  modifies a knowledge file. Every command that writes the file writes it in canonical form (sorted,
  deduplicated, header first). After a union merge, `plumb ack --normalize` restores canonical
  form; it refuses while two entries for the same (dependent, dependency, fingerprint) differ.
- **FR-030**: Lock MUST NOT remove acknowledgements. `plumb ack --prune` MUST remove exactly the
  acknowledgements whose recorded dependency fingerprint differs from that dependency's fingerprint
  in the current lock (including dependencies no longer in the lock). Pruning MUST NOT change any
  staleness result. It is documented for use on the main branch only, because pull requests need
  their acknowledgements for CI's comparison against the target branch's lock; git history keeps
  pruned entries.

**Agent hooks**

- **FR-031**: plumb MUST provide a post-edit hook entry point that, given an edited file, returns
  that edit's impact in a form an agent hook can pass to the agent, and does nothing for files
  outside the corpus.
- **FR-032**: plumb MUST provide a completion-check entry point that fails while unresolved stale
  dependents exist and lists them with how to resolve each. When the check passes, it runs lock
  (FR-025a). Validation findings block only when they are in files added or changed since the
  committed lock (as defined in FR-024); other findings are reported without blocking. The check
  applies exactly the same rule as lock. If plumb cannot complete the check (schema error,
  unreadable input, no corpus found), the check blocks and states the error; it never fails open.
- **FR-033**: plumb MUST document (and MAY generate) the hook configuration for at least one agent
  environment (Claude Code).

**Scaffolding**

- **FR-034**: New MUST create a file of a given document type with an ID in the schema's format,
  derived deterministically from the user's input, and all required frontmatter fields; it MUST
  refuse on ID collision.
- **FR-035**: Link MUST insert a reference of a given type between two existing IDs (optionally with
  anchors), MUST refuse unknown IDs, anchors or types, and MUST be idempotent.

**Duplicate definitions**

- **FR-036**: Terms MUST be declared explicitly in the schema-defined form. Two declarations of the
  same term, compared after case and whitespace normalization, in different files MUST produce a
  finding listing all locations.

**Guidance and graph**

- **FR-037**: Guide MUST generate agent instructions from the schema descriptions only, covering all
  document types, fields, reference types and their classes, the reference and anchor syntax, and
  the commands to run after editing.
- **FR-038**: Guide MUST offer a check mode that fails when existing generated guidance differs
  from what the current schema would generate.
- **FR-039**: Graph MUST export every file and anchored section as a node and every declared
  reference as an edge with its type, class and source location, and MUST mark the export
  incomplete if validation errors exist.

**Cross-cutting**

- **FR-040**: Every command MUST support structured machine-readable output with an explicit format
  version, and documented, stable exit codes.
- **FR-041**: Running any command twice on the same input MUST produce byte-identical output,
  independent of file enumeration order.
- **FR-042**: No command may use an LLM, embeddings or other semantic analysis, require network
  access or require a running service.

**Example schema**

- **FR-043**: plumb MUST provide an example schema, used by the fixture corpus, with four document
  types — regulation, rule, procedure and definition — and reference types that express:
  procedure requires rule and rule requires regulation (hard), and references to definitions
  (soft by default; a hard reference to a definition remains possible). It MUST include at least
  the two example constraints from FR-013a.

### Key Entities

- **Knowledge file**: A markdown file in the corpus with an ID, a document type, frontmatter fields
  and a body. Identity is its ID, not its path.
- **Section**: A part of a file that starts at an anchored heading of level 2 to 6 and extends to
  the next heading of the same or higher level. Identified by file ID plus anchor. Sections can be nested.
- **Reference**: A declared, typed link from a file or section (source) to a file or section
  (target). Has a source location.
- **Reference type**: A named kind of reference defined in the schema, with a description and a
  class.
- **Reference class**: Hard dependency (a change in the target requires review of the source) or
  soft reference (informational, never triggers review).
- **Reference constraint**: A schema rule on a reference type or class between a source and a
  target document type: a cardinality (minimum/maximum count) or a direction prohibition.
- **Schema**: The single project-level definition in `plumb.toml`.
- **Finding**: A validation result with file, line, rule, offending value, fix and optional
  suggestion.
- **Lock record**: The fingerprint of every file and anchored section, the source hash of every
  file, and the path of every ID, at the last lock. Keyed by ID; committed with each change; regenerated, never hand-merged.
- **Acknowledgement**: A record that a dependent was reviewed against a specific version
  (fingerprint) of a dependency, with a reason. Stored as one entry in the single acknowledgements
  file at the corpus root; applies only while the dependency's fingerprint is unchanged; removed
  only by `plumb ack --prune` or `plumb rename-id` (which rewrites it).
- **Term declaration**: An explicit declaration that a file defines a term.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On a fixture corpus of 1,000+ files with deliberately injected errors, validation
  reports 100% of the injected errors with no extra findings, and reports zero findings on the clean
  version of the same corpus.
- **SC-002**: Moving or renaming any file, or changing any heading's text, causes zero broken
  references.
- **SC-003**: On fixture corpora with a known dependency graph, impact lists 100% of hard
  dependents (direct and transitive) and, by default, none that are reachable only through soft
  references.
- **SC-004**: Changing a section with no hard dependents yields an empty default impact list,
  regardless of how many files soft-reference it.
- **SC-005**: 100% of acknowledged dependents become stale again when their dependency changes
  after the acknowledgement.
- **SC-006**: For every canonicalization rule, the fixture pair behaves as specified: 100% of
  formatting-only changes produce zero stale files, and 100% of content changes make the hard
  dependents stale.
- **SC-007**: Every command, run repeatedly on the same input with varied file order, produces
  byte-identical output in 100% of runs.
- **SC-008**: Full validation and graph build of a 2,000-file corpus completes in under 2 seconds,
  and a single changed-file check in under 200 ms, on reference laptop hardware.
- **SC-009**: In golden-tested hook runs, the completion check blocks finishing in 100% of cases with
  unresolved flagged dependents, within Claude Code's Stop-hook block cap. On fixture corpora, 100%
  of changes that reach CI with unresolved dependents fail the stale check against the target
  branch's lock.
- **SC-010**: 100% of files and links created only through the scaffolding commands pass
  validation.
- **SC-011**: Every finding includes a fix, and every unknown-ID finding with a near-identical
  existing ID includes that ID as a suggestion.
- **SC-012**: On fixture corpora, renaming an ID with rename-id causes zero validation findings and
  zero stale documents.
- **SC-013**: On fixture corpora, pruning acknowledgements changes zero staleness results, and a
  pull request that updates its own lock without resolving dependents fails CI in 100% of cases.
- **SC-014**: On fixture corpora, 100% of injected reference-constraint violations (cardinality and
  direction) are reported, with zero findings on the clean corpus.
- **SC-015**: On a generated corpus with many overlapping cycles, the number of reported cycle
  entries equals the number of cyclic components, and validation time grows linearly with corpus
  size.

## Assumptions

- **Section extent**: an anchored section runs from its heading to the next heading of the same or
  higher level; the file fingerprint covers the whole file, including frontmatter.
- **Staleness is direct only**; impact shows the transitive picture. A transitive dependent becomes
  stale only once its direct dependency actually changes.
- **"Updated" means changed since the baseline lock**: a stale dependent counts as resolved by
  update when its referencing section (or the file, for file-level references) changed since the
  baseline lock (FR-021).
  plumb does not judge whether the update is correct.
- **Corpus membership**: every `.md` file under the corpus root belongs to the corpus unless the
  schema excludes it by pattern.
- **Acknowledgement authorship** is taken from version control; plumb stores no user identity.
- **Lock and acknowledgement files** are committed to the repository alongside the corpus.
- **ID generation** for new files is deterministic: derived from the document type and a
  user-supplied title or explicit ID.
- **Term comparison** for duplicate definitions ignores letter case and surrounding or repeated
  whitespace; no other normalization (no stemming, no synonyms).
- **First agent environment** for hooks is Claude Code; others are out of scope for v1 but must be
  possible through the documented entry points.
- **Document types**: plumb is generic; document types come from each project's schema. The
  example schema (FR-043) models regulations, rules, procedures and definitions.
- **Authoring**: agents write the files and humans review raw diffs, so syntax may be strict and
  agent-oriented. Human readability is required only in raw diffs, not for hand-writing.
- **Frontmatter layout** for file-level references (for example one list per reference type) is a
  planning decision, as long as each reference has a type and a target and reads clearly in a diff.

### Non-goals (v1)

- Any LLM or semantic analysis, including detecting contradictions between unlinked text.
- Inferring references from prose, headings, similar names or plain path mentions.
- A built-in visual UI.
- Servers, daemons or multi-user collaboration features.
