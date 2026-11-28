# Feature Specification: finding what is not linked, and querying what is (agent knowledge access)

**Feature Branch**: `003-agent-knowledge-access`

**Created**: 2026-11-27

**Status**: Draft

**Input**: User description: "Feature 003: finding what is not linked, and querying what is (agent
knowledge access)" — full text in the feature description handed to `/speckit-specify` (unlinked
mentions, coverage query, reference profile, guide additions, declared-only wording, scripting
against the graph JSON; the product owner's decisions are binding).

## Overview

plumb guarantees consistency for **declared** relations. Specs 001 and 002 are built: CLI, hooks,
MCP server, plugin, escalation, old → new text, passed-on review, requirements and status. Three
agent evals (in the eval repository, branch `002-agent-eval`: `evals/agent/results/after-002.md`,
`qa.md` and `nist/results.md`; designs `DESIGN-qa.md` and `DESIGN-nist.md`) located the remaining
gaps:

1. **Undeclared relations.** Every undeclared dependency was found only by reading, never by a
   tool, and once the declared graph misled an agent (part 1 S1: dunning step 2's day count derives
   from the payment term with no declared reference; part 2 Q1, Q2). plumb cannot infer relations
   from prose (Principle V), but it can deterministically notice that a text **names** another
   document, section or defined term without declaring a reference to it.
2. **Coverage questions.** "Which X has no (hard) path to any Y" was the expensive question shape:
   up to 59 tool calls and $1.6 per answer on 2,000 files, unless the agent could script against the
   graph. Closure questions are already answered in one `impact` or `requirements` call. An
   RDF/SPARQL engine was evaluated and rejected (18% saving with scripting allowed, below the
   pre-registered 30% bar).
3. **Wrong relations the schema could have caught.** In the NIST conversion eval an agent added
   `enhances` from a control to two controls. The schema already supports `min`, `max` and `forbid`
   constraints, but nobody wrote that constraint, and schema authors cannot see which type-to-type
   reference patterns actually occur.
4. **Import of existing material.** Agents converting a structured source wrote files by hand; one
   147-item run stopped when its conversion script was blocked. Nothing tells an agent how to import
   reliably.
5. **Overstated scope.** Agents twice claimed plumb "will flag" undeclared dependents or soft
   references in `stale`.
6. **Scripting against plumb's graph.** `plumb graph --format json` exists, but agents did not know
   they could script coverage-style questions against it.

**Users**: AI coding agents maintaining or querying the knowledge base (primary), schema authors
(often agents too), the human user who reads status, human reviewers of pull requests, and CI.

**Terms used in this spec** (in addition to 001's and 002's):

- **Mention**: an occurrence, in the text of a corpus file, of the address of an existing node
  (a document ID or a section address), of a configured name of a document (a value of a field
  listed in `[mentions] names`), or of a term declared in a document's terms field, matched exactly
  (FR-001–FR-004).
- **Mentioning item**: the innermost section that contains the occurrence, or the file when the
  occurrence is outside every section.
- **Mentioned item**: the node whose address was matched; for a name, the document that carries
  it; for a term, the file that declares the term.
- **Linked / marked / unlinked mention**: linked when a declared reference covers it (FR-005);
  marked when a mention marker in the text states that it is a plain mention (FR-007); unlinked
  otherwise.
- **Mention marker**: an HTML comment of the form `<!-- plumb:mention <address> -->` stating that
  a mention is not a reference (FR-007).
- **Coverage query**: "which items of set X have no path to (or from) any item of set Y over
  reference types R" (FR-014–FR-020).
- **Reference profile**: per reference type, which (source document type → target document type)
  pairs occur, with counts, plus suggested constraints (FR-021–FR-025).

## Clarifications

### Session 2026-11-27 (product lead, after the first draft)

- Q: Which mention-marker form and scope? → A: Both: an inline marker covers the mentions in its
  block (paragraph, heading, list item, table row); a marker-block line covers its section and
  subsections. `mention` is a reserved marker keyword (FR-007).
- Q: Are unlinked mentions *of* an edited or queried item in other documents (inbound) shown? → A:
  Yes. The post-edit hook lists the mentions in the edited file and the inbound mentions of its
  changed items; `impact` gains a separate advisory inbound list; `requirements` lists the mentions
  in the item's own text; the MCP tools carry the same. Advisory only: never changes dependents,
  exit codes or results (FR-010, FR-011).
- Q: When is a mention linked? → A: When the mentioning item, an enclosing section or its file
  declares a reference of any type to the mentioned item or to an item enclosing or inside it.
  Hard vs soft stays the author's decision (002/FR-050 rule 5) (FR-005).
- Q: Which unlinked mentions drive status's next step? → A: Counts for touched files and the whole
  corpus; the next step only for mentions in touched files, only when nothing else is open, before
  "run `plumb lock`" (FR-012).
- Q: What is a path in the coverage query, and does the graph JSON gain field values? → A: The
  traversal of `requirements` (upstream) / `impact` (downstream) restricted to the chosen reference
  types, transitive, with optional max depth; X's own items never cover it. Graph file nodes gain
  `fields` (additive, format 1) (FR-016, FR-028).
- Addition by the product lead: documents are often named by a code or title rather than by their
  plumb ID (NIST text says "WK-68", not "ctl-wk-68"). `[mentions] names = ["<field>", …]` lists
  frontmatter fields whose exact values also count as names of their document; default none
  (`title` only when listed). Exact, case-sensitive, same token boundaries as IDs, outside code and
  markers. A name shared by two documents is ambiguous: never matched, listed once as an ambiguous
  name in the mentions output, not a finding (FR-001a, FR-006).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See text that names something without declaring a reference (Priority: P1)

As an agent, when a text names another document, section or defined term without a declared
reference to it, plumb tells me where I work: after I edit a file (both mentions in the edited file
and unlinked mentions of the items I changed elsewhere), when I query impact or requirements, in a
dedicated mentions command and MCP tool, and as a count in status. For each unlinked mention I
either declare the reference or mark the text as a plain mention, visibly and in the diff. None of
this ever fails validation, the completion check, lock or CI.

**Why this priority**: Undeclared dependencies were the one failure no tool caught in all three
evals; the declared graph misled an agent once. Exact names in text are the only deterministic
signal plumb may use for them (Principle V).

**Independent Test**: On the invoicing fixture, with `proc-dunning#step-2` rewritten to name
`rule-payment-terms#standard-term`, run the post-edit hook for an edit of
`rules/payment-terms.md`, `plumb impact rule-payment-terms#standard-term` and `plumb mentions`;
confirm each lists the unlinked mention with both resolutions. Then declare the reference (or add
a mention marker) and confirm the mention is no longer unlinked, and that `validate`, `check`,
`lock` and `stale` exit codes never changed.

**Acceptance Scenarios**:

1. **Given** `proc-dunning#step-2` says "From day 45 (the term in
   rule-payment-terms#standard-term plus the grace period)" and declares hard references only to
   `rule-late-interest#rate` and `rule-payment-terms#grace-period`, **When** `plumb mentions` runs,
   **Then** it lists one unlinked mention: mentioning item `proc-dunning#step-2`, mentioned item
   `rule-payment-terms#standard-term`, kind `address`, its path and line, the link command and the
   mention marker text.
2. **Given** the same corpus, **When** the agent edits `rules/payment-terms.md` (changing
   `#standard-term`) and the post-edit hook runs, **Then** its output contains, after the
   dependents and requirements, a block naming `proc-dunning#step-2` as naming
   `rule-payment-terms#standard-term` without a declared reference, with both resolutions.
3. **Given** the same corpus, **When** `plumb impact rule-payment-terms#standard-term` runs,
   **Then** the dependents are unchanged and a separate advisory list names `proc-dunning#step-2`
   as an unlinked mention; the same holds for the impact MCP tool's structured result. **When**
   `plumb impact reg-late-payment-act#article-3` runs (`#standard-term` is one of its dependents),
   **Then** the list also names that mention.
4. **Given** the agent edits `procedures/dunning.md` itself, **When** the post-edit hook runs,
   **Then** it lists the unlinked mentions in that file.
5. **Given** the agent runs `plumb link proc-dunning#step-2 requires
   rule-payment-terms#standard-term`, **Then** the mention is linked and no longer reported as
   unlinked.
6. **Given** instead the agent adds `<!-- plumb:mention rule-payment-terms#standard-term -->` in
   the paragraph that contains the mention, **Then** the mention is marked, `plumb mentions` no
   longer lists it as unlinked (it lists it as marked with `--all`), and the marker is visible in
   the diff.
7. **Given** a corpus with any number of unlinked mentions and nothing else open, **When**
   `validate`, `check`, the stop hook, `lock` and `stale` run, **Then** their results and exit codes
   are exactly those without the mentions.
8. **Given** no `[mentions]` table in `plumb.toml`, **Then** only address mentions are reported;
   **Given** `[mentions] terms = "uses-term"` and a section of `proc-credit-note` that writes "grace
   period" with no reference to `def-grace-period`, **Then** that term mention is reported with the
   suggested type `uses-term`.
9. **Given** `[mentions] names = ["code"]` and documents with `code: WK-68` and `code: WK-69`,
   **When** a section of another document writes "see WK-68(3)", **Then** it is a `name` mention of
   the document with code `WK-68`; "WK-689" is not; **Given** two documents with the same code,
   **Then** that code is never matched and is listed once as an ambiguous name.
10. **Given** a mention inside a code span, a fenced code block, a plumb marker, frontmatter or a
   link destination, or `rule-payment-terms-v2` (a longer token), **Then** no mention is reported.
11. **Given** touched files with unlinked mentions and nothing else open, **When** `plumb status`
    runs, **Then** it shows the count and its next step is to link or mark them; **Given** any other
    open item, **Then** the count is shown but the next step is unchanged.

---

### User Story 2 - Answer coverage questions in one call (Priority: P1)

As an agent asked "which procedure steps are backed by no regulation" or "which regulation sections
are carried out by no procedure", I call one coverage command or MCP tool with the two sets (by
document type, node kind and frontmatter field values), the reference types and the direction, and
get the exact list of uncovered items, deterministically and in time linear in the graph.

**Why this priority**: Coverage questions were the only question shape where agents needed tens of
tool calls or their own scripts (L3: 56–59 calls, $1.38–1.57; NIST cov-*: blocked scripts). The
evidence pointed to this query, not to a general graph language.

**Independent Test**: On the invoicing fixture, ask which procedure sections have no upstream
hard path to any regulation (expected, written by hand: `proc-credit-note#step-2`,
`proc-dunning#step-3`, `proc-invoice-issuing#step-2`); on the generated 2,000-file corpus compare the
L3 answer with the eval's truth set; on the NIST-like fixture answer the cov-* shapes; and compare
every coverage result with the brute-force answer computed from per-item `requirements`/`impact`.

**Acceptance Scenarios**:

1. **Given** the invoicing fixture, **When** the agent asks for sections of type `procedure` with
   no upstream path over `class:hard` to any node of type `regulation`, **Then** the uncovered list
   is exactly `proc-credit-note#step-2`, `proc-dunning#step-3`, `proc-invoice-issuing#step-2`, with
   the counts of covered and uncovered items.
2. **Given** the generated 2,000-file corpus, **When** the agent asks for sections of type
   `regulation` with no downstream path over `class:hard` from any node of type `procedure`,
   **Then** the uncovered list equals the eval's L3 truth set (42 addresses).
3. **Given** the NIST-like fixture, **When** the agent asks for documents of type `control` with
   `status=active` that no active `control` or `enhancement` reaches over `related` at depth 1
   (downstream), **Then** the list equals the hand-written expectation; with `--max-depth` omitted
   the answer follows paths of any length and the result says so.
4. **Given** a field filter `status!=withdrawn` versus no filter, **Then** withdrawn items are
   excluded or included accordingly; with no filter nothing is excluded by default.
5. **Given** the option to list covered items, **Then** each covered item names one witness (the
   nearest reached item, ties broken by address) and the path to it.
6. **Given** an unknown document type, reference type or field in a selector, **Then** the query
   is refused with a suggestion, as other commands refuse unknown names.
7. **Given** a corpus with validation findings, **Then** the result is computed on the graph as
   built and warns, as impact does, that missing references may hide paths.

---

### User Story 3 - See which reference patterns occur and which constraints would catch wrong ones (Priority: P2)

As a schema author, I run a reference profile and see, per reference type, which (source type →
target type) pairs occur with counts and examples, so an anomaly like `enhances` control → control
(2) stands out; and I get constraint suggestions as `plumb.toml` text to copy, never applied
automatically.

**Why this priority**: The only wrong links in the NIST conversion eval would have been caught by
a constraint nobody thought to write. P2 because it helps schema authors, not every agent turn.

**Independent Test**: On the NIST-like fixture with two `enhances` references from a control to a
control, the profile lists `enhances: control → control (2)` with both examples. On the clean
fixture, adding every suggested constraint to `plumb.toml` keeps validation clean; replaying the
wrong links then yields `constraint.forbid` findings.

**Acceptance Scenarios**:

1. **Given** the NIST-like fixture with the two wrong links, **When** the profile runs, **Then**
   `enhances` shows `enhancement → control` with its count and `control → control (2)` with both
   source locations.
2. **Given** the clean NIST-like fixture, **When** the profile runs, **Then** it suggests (among
   others) a `forbid` constraint from `control` to `control` over `enhances`, as copyable TOML with
   a description.
3. **Given** every suggestion added to the clean fixture's schema, **When** validate runs, **Then**
   it reports no new finding; **When** the wrong links are added, **Then** each is a
   `constraint.forbid` finding at the reference.
4. **Given** a constraint already in the schema, **Then** no suggestion duplicates it, and the
   profile lists which existing constraints apply to each pair.
5. **Given** the profile runs, **Then** `plumb.toml` is never written.

---

### User Story 4 - Output says plainly that it covers declared references only (Priority: P2)

As an agent, impact, requirements and stale output (text, JSON and MCP guidance) tell me that the
result covers declared references only (hard ones for stale), so I do not tell the user plumb "will
flag" something it does not.

**Why this priority**: Overstated scope led to wrong claims twice (part 2 Q2). The fix is small
and reaches every agent.

**Independent Test**: Golden tests of impact, requirements and stale (text, JSON, MCP) on the
invoicing fixture contain the fixed statement.

**Acceptance Scenarios**:

1. **Given** any impact or requirements call, **Then** the text output, the JSON result and the MCP
   guidance say the result covers declared references only, and name the mentions command for
   text that names an item without a declared reference.
2. **Given** any stale call, **Then** the output says it covers declared hard references only and
   that soft references never make anything stale.

---

### User Story 5 - The guide teaches import, scripting and mention handling (Priority: P2)

As an agent, the generated guide tells me how to import existing material reliably (convert
structured sources by script, validate, compare the declared references with the source using the
graph JSON, then check the reference profile), how to script against `plumb graph --format json`
when no tool answers a question, that impact, requirements and stale cover declared references
only, and how to handle an unlinked mention (link it, or mark it as a plain mention).

**Why this priority**: Agents wrote 147 items by hand and stopped when a script was blocked; they
did not know the graph JSON could answer their questions. Fixed workflow text (Principle II).

**Independent Test**: Generate the guide from the example schema and compare it with a golden
file; confirm `guide --check` and `plugin --check` detect the outdated guide.

**Acceptance Scenarios**:

1. **Given** the example schema, **When** the guide is generated, **Then** it contains the sections
   of FR-030–FR-033, names the configured mention reference types when `[mentions]` is set, and
   refers to no document type or reference type the schema does not define.
2. **Given** unchanged inputs, **Then** the guide and the plugin are byte-identical across runs.

---

### Edge Cases

- **Overlapping matches**: `rule-payment-terms#standard-term` is one address mention, not also a
  mention of `rule-payment-terms`; a term inside a longer declared term ("grace period" inside
  "extended grace period") matches only the longer term. Matches never overlap (leftmost, then
  longest).
- **`#anchor` that does not exist**: `rule-payment-terms#nonexistent` is a mention of the file
  `rule-payment-terms`; the `#…` text is ignored.
- **Self mentions**: a document naming its own ID or one of its own sections, or using a term it
  declares itself, is not a mention.
- **Ambiguous names**: an ID declared by several files, an anchor declared twice, or a term declared
  in several files (a `term.duplicate` finding) is never a mentioned item.
- **Mention marker naming an unknown address or covering nothing**: inert; `plumb mentions --all`
  lists it as unused. Not a finding (mentions are advisory), but a `plumb:mention` comment that does
  not parse is `marker.malformed`, as every malformed `plumb:` comment is.
- **Mention marker for a term or name**: names the mentioned document's ID.
- **A name that equals an ID or term**: matches never overlap; at one position the longest match
  wins, and an address wins over a name or term of equal length.
- **Case**: addresses and names match byte-exactly (addresses are lowercase by grammar); terms match with 001's
  term normalization (lowercase, whitespace runs as one space), at word boundaries; no stemming
  ("invoices" does not mention "invoice").
- **Text before the first section** (under the level-1 heading): the mentioning item is the file.
- **Excluded or unparseable files**: only corpus files that are graph nodes are scanned; a file
  without a usable ID is counted in the warning about the incomplete graph.
- **Very frequent terms**: term mentions are opt-in through `[mentions] terms`; the output lists
  every unlinked one (capped in hooks and MCP like other lists, never silently).
- **Coverage with an empty Y set**: every X item is uncovered; the result states that Y matched no
  node. An empty X set gives an empty result, stated as such.
- **Coverage where X and Y overlap**: an item is never covered by a node of its own document
  (itself, its enclosing or contained sections, sibling sections or its file).
- **Coverage cycles** (allowed `related` cycles): traversal terminates; each node is visited once.
- **Profile on a corpus with untyped documents**: their edges appear under the source or target type
  `(none)` and produce no suggestions.
- **Rename**: `plumb rename-id` rewrites the address inside mention markers, like reference markers.

## Requirements *(mandatory)*

Requirement numbers are new in this spec. "001/FR-0xx" and "002/FR-0xx" refer to specs 001 and
002. Every requirement of 001 and 002 stays in force except where "Changes to 001 and 002" says
otherwise.

### Functional Requirements

**Mentions: what counts (gap 1)**

- **FR-001**: plumb MUST detect **address mentions**: an occurrence in a corpus file's text of the
  address of an existing, unambiguous graph node (`<id>` or `<id>#<anchor>`), matched byte-exactly
  as a whole token. A token is bounded on both sides by the start or end of the text or by a
  character other than an ASCII letter, digit, `-` or `_`. When `<id>#<anchor>` names an existing
  section it is one mention of that section; otherwise the `<id>` alone is matched.
- **FR-001a**: plumb MUST detect **name mentions** when `[mentions] names` lists frontmatter fields
  (FR-006): an occurrence of a non-empty value of one of those fields (each item for a list field)
  of a document, matched byte-exactly (case-sensitive) with the token boundaries of FR-001; the
  mentioned item is that document's file. A value carried by more than one document is ambiguous:
  never matched, and listed once in the mentions output under ambiguous names (not a finding).
- **FR-002**: plumb MUST detect **term mentions** only when `[mentions] terms` is configured
  (FR-006): an occurrence of a term declared in a document's terms field (001/FR-036), matched with
  001's term normalization (Unicode default lowercase; every whitespace run counts as one space),
  bounded by a character that is not a Unicode letter or digit (or the text's start or end). The
  mentioned item is the file that declares the term; a term declared in several files is never
  matched.
- **FR-003**: Only text is scanned: the body of the file, including heading text, list items, table
  cells and link text. Excluded: frontmatter, code spans, fenced and indented code blocks, HTML
  comments (including all plumb markers), raw HTML, link and image destinations, and autolinks.
  Matches never overlap: the earliest-starting, then longest, match wins; at equal start and length
  an address wins over a name, and a name over a term.
- **FR-004**: Not a mention: an occurrence whose mentioned item is the mentioning item's own file or
  one of its sections, or a name or term of the mentioning document itself. No fuzzy matching,
  stemming, plural forms, titles or other heuristics (Principle I).

**Mentions: linked, marked, unlinked**

- **FR-005**: A mention of item T in mentioning item N is **linked** when N, or a section enclosing
  N, or N's file, declares a reference of any type (hard or soft, frontmatter or marker) whose target
  is T, a node enclosing T, or a node inside T.
- **FR-006**: `plumb.toml` MAY contain a `[mentions]` table with optional keys:
  - `addresses`: a reference type of the schema, the type an address or name mention would
    normally become;
  - `terms`: a reference type, the type a term mention would normally become (e.g.
    `terms = "uses-term"`); it enables term mentions and requires a `[terms]` table;
  - `names`: a list of frontmatter field names whose values count as document names (FR-001a);
    each must be a field declared for at least one document type and not the terms field; default
    none.
  Without the table, only address mentions are reported, with no suggested type. An unknown
  reference type or field, or `terms` without `[terms]`, is a schema error (exit 3), with a
  suggestion like other schema errors.
- **FR-007**: A mention is **marked** when a mention marker `<!-- plumb:mention <address> -->`
  naming T (the mentioned item, or a node enclosing it) applies to it. The marker states in the text
  that the mention is not a reference; it is reviewed in the diff. It applies:
  - written inline (inside a paragraph, heading, list item or table row): to the mentions in that
    same block;
  - written as a line in a heading's marker block (001 placement rules): to the mentions in that
    section and its subsections.
  There is no other way to dismiss a mention (no ignore list, no configuration).
  `mention` becomes a reserved marker keyword like `anchor`. A mention marker elsewhere is
  `marker.misplaced`; one that does not parse is `marker.malformed` (001 rules).
- **FR-008**: Mentions are advisory. They MUST NOT change any finding, validation outcome, graph
  edge, impact or requirements entry, staleness result, completion outcome, lock decision or exit
  code of any existing command, and MUST NOT block the stop hook. A mention marker is not a
  reference and creates no edge.

**Mentions: where they are shown**

- **FR-009**: plumb MUST provide `plumb mentions [<target>…] [--touched] [--all]`: the unlinked
  mentions of the corpus, or narrowed to mentioning items in the given files/addresses (and their
  sections) or in touched files (002 sense: changed since the baseline lock). Each entry: path,
  line, column, mentioning item, mentioned item, kind (`address`, `name` or `term`), the matched text as
  written, the suggested reference type (FR-006, or none), and both resolutions as ready commands or
  text: the `plumb link` command (with the suggested type, or a placeholder naming the hard and soft
  types) and the mention marker line. `--all` also lists linked and marked mentions with their
  status and unused mention markers. Counts per status. Ambiguous names (FR-001a) are listed once
  each with the documents that carry them. Exit 0 whenever computed; 1 when a narrowing
  target is unknown or ambiguous; 2, 3 and 5 as 001.
- **FR-010**: The post-edit hook MUST add, after the dependents and requirements, one block listing
  (a) the unlinked mentions in the edited file and (b) the unlinked mentions, anywhere in the corpus,
  of the changed items of the edited file, each with both resolutions. It never blocks; it is
  subject to 001's cap and truncation notice.
- **FR-011**: `plumb impact` MUST add a separate advisory list of the unlinked mentions, in other
  documents, of its queried items (the target, its enclosing sections and file; for a file, the file
  and its sections) and of every dependent it lists (direct, transitive and, when requested, soft),
  labelled as text that names an affected item without a declared reference. (A what-if question
  such as eval Q2 queries a regulation; the undeclared dependent names a rule that depends on it.)
  `plumb requirements` MUST add the unlinked mentions in the queried items' own text. Neither list is
  part of the dependents or requirements, and neither changes an exit code.
- **FR-012**: `plumb status` MUST show the number of unlinked mentions in touched files and in the
  corpus. Its next-step rule (002/FR-036) gains one step, after "wait on the user" and before
  "run `plumb lock`": "link or mark the <n> unlinked mentions in touched files", chosen only when
  nothing else is open, a baseline lock exists, and at least one touched file has an unlinked
  mention. Unlinked mentions in untouched files never set the next step; without a lock (every file
  counts as touched) only the counts are shown and the next step follows the existing order (the
  first lock), so a corpus is not asked to link its mentions before its first lock. `plumb check` and the stop hook are unchanged.
- **FR-013**: plumb MUST provide an MCP tool `mentions` (parameters as FR-009 plus `limit`) and add
  the mention lists to the structured results of the `impact`, `requirements` and `status` tools.
  Results follow 002's MCP rules (structured content complete or explicitly cut).

**Coverage query (gap 2)**

- **FR-014**: plumb MUST provide `plumb coverage` that answers: which nodes of set X have no path
  to any node of set Y over reference types R in direction D. X (`--from`) and Y (`--to`) are
  selectors; R (`--via`, repeatable) is reference type names or `class:hard` / `class:soft`
  (default `class:hard`); D (`--direction`) is `upstream` (X's references lead to Y, as
  requirements) or `downstream` (Y's references lead to X, as impact); default `upstream`.
- **FR-015**: A selector consists of: zero or more document types (none = all); a node kind
  (`file`, `section` or `any`, default `any`); and zero or more field conditions on the document's
  frontmatter, `field=value` or `field!=value`, all of which must hold. A section has its file's
  document type and fields. For a list field, `=` means the list contains the value and `!=` that it
  does not. A missing field never satisfies `=` and always satisfies `!=`. Nothing is excluded by
  default (withdrawn or otherwise marked items are included unless a condition excludes them).
- **FR-016**: Node X is **covered** when some node Y of the Y set is reached from X by the traversal
  that `plumb requirements` (upstream) or `plumb impact` (downstream) performs for X, restricted to
  the reference types R (followed transitively, soft types included when selected), and within
  `--max-depth` steps when given (depth 1 = direct). A Y node in X's own document (its file or
  any of its sections) never covers X, so "named by another document" questions need no extra
  filter and X's own item set never covers X.
- **FR-017**: The result MUST list the uncovered X nodes (address, kind, document type, path,
  line), sorted by address, with the totals: X size, Y size, covered, uncovered. With
  `--covered`, it also lists covered X nodes, each with one witness: the reached Y node at the
  smallest distance (ties by address) and the path to it (each step's from, to, reference type,
  path and line). Exit 0 whenever computed; 1 when a selector or type is refused (unknown document
  type, reference type or field, with a suggestion); 2, 3 and 5 as 001.
- **FR-018**: The query MUST take time linear in the size of the graph regardless of the size of X
  (no per-item traversal), and complete in under 2 s on the 2,000-file corpus. Its results MUST
  equal the per-item brute-force definition of FR-016.
- **FR-019**: As impact does (002/FR-038), the result MUST warn when declared documents, sections
  or references are missing from the graph because of findings, since they may hide paths.
- **FR-020**: plumb MUST provide an MCP tool `coverage` with structured selectors (document types and
  reference types restricted to the schema's values with their descriptions, as 002/FR-041), the
  direction, `max_depth`, `covered` and `limit`.

**Reference profile (gap 3)**

- **FR-021**: plumb MUST provide `plumb ref-profile [--ref-type <name>]`: for each reference type
  (sorted by name) and each (source document type, target document type) pair that occurs in the
  graph: the number of references, the number of distinct source documents, and up to 3 example
  references (smallest source address, then target address) with path and line. The document type
  of a section is its file's.
- **FR-022**: For each pair, the profile MUST also list the schema constraints that apply to it (by
  description) and, for each (reference type, source type, target type) with at least one
  reference, the minimum and maximum number of such references per source document over all
  documents of the source type (including those with none).
- **FR-023**: The profile MUST suggest constraints by these fixed rules, each as a `[[constraints]]`
  TOML block with a generated description, to copy, never applied:
  - **forbid**: for reference type R, every pair (S, T) of declared document types with no R
    reference from S to T, where S is the source type or T the target type of at least one R
    reference from a typed document to a typed document (references with an untyped end make
    no type a source or target type and produce no suggestion);
  - **min = 1**: for (R, S, T) when every document of type S has at least one R reference to T;
  - **max = 1**: for (R, S, T) when no document of type S has more than one R reference to T and at
    least one has one.
  No suggestion is made where an existing constraint with the same `from` and `to` already
  states the same limit or a stricter one: one whose selector is R states any of the three; one
  whose `class:` selector covers R states `forbid` and `max` only (a class-level minimum does not
  imply a minimum for R, so a `min` suggestion is still made). Adding all
  suggestions to the schema MUST NOT create a finding on the corpus they were computed from.
- **FR-024**: The profile MUST NOT write `plumb.toml` or any other file. Exit 0 whenever computed;
  1 when `--ref-type` names an unknown type (with a suggestion); 2, 3 and 5 as 001.
- **FR-025**: plumb MUST provide an MCP tool `ref_profile` with the optional `ref_type` parameter.

**Declared-only wording (gap 5)**

- **FR-026**: The text output, the JSON result and the MCP guidance of `impact` and `requirements`
  MUST state that the result covers declared references only and name `plumb mentions` for text
  that names the item without a declared reference. Those of `stale` MUST state that it covers
  declared hard references only and that soft references never make anything stale. The post-edit
  hook's dependents block carries the same statement for impact.
- **FR-027**: The wording is fixed text, deterministic and golden-tested; it changes no field
  meaning and no exit code.

**Graph JSON for scripting (gap 6)**

- **FR-028**: `plumb graph --format json` file nodes MUST additionally carry the document's declared
  frontmatter field values (`fields`: field name → string or list of strings, in field-name order;
  terms field included; `id`, `type` and `refs` excluded); section nodes carry `null`. Additive
  within format 1.
- **FR-029**: The graph JSON Schema and the guide MUST describe nodes, edges, `parent` and `fields`
  well enough to script coverage-style questions without reading the files.

**Guide additions (gaps 4–6)**

- **FR-030**: The guide MUST contain an "Importing existing material" workflow: for a structured
  source, write a conversion script rather than files by hand; run it; validate and fix findings;
  compare the declared references with the source using the graph JSON; run the reference profile
  and propose constraints to the user; then check and lock. If scripts cannot run in the agent's
  environment, convert by hand in small batches, validating after each batch and comparing with the
  source by hand, and say so in the report; never stop the import for that reason (amended after
  the 003 agent eval).
- **FR-031**: The guide MUST explain when and how to script against `plumb graph --format json`:
  first use `requirements`, `impact` and `coverage`; script only for questions they do not answer;
  the shape of nodes, edges, `parent` and `fields`.
- **FR-032**: The guide MUST state that `impact`, `requirements` and `stale` cover declared
  references only (hard ones for `stale`) and that plumb never flags undeclared dependents; it MUST
  name `plumb mentions` as the way to find text that names an item without a reference.
- **FR-033**: The guide MUST tell the agent how to handle an unlinked mention: declare a reference
  when the text depends on or refers to the item (choosing hard or soft by 002/FR-050 rule 5; the
  configured type, when set, is the usual choice); otherwise mark it with a mention marker; never
  mark a mention to silence a real dependency. It shows the marker syntax and names the configured
  mention types, if any.
- **FR-034**: The guide, MCP tool descriptions and plugin remain generated from the schema plus
  fixed text only (Principle II), byte-identical for the same inputs, covered by `guide --check` and
  `plugin --check`. New MCP tool descriptions say when to use each tool (`coverage`: "which X have no
  path to any Y"; `mentions`: "text that names an item without a reference"; `ref_profile`: "before
  writing or reviewing constraints").

**Cross-cutting**

- **FR-035**: Every new output (`mentions`, `coverage`, `ref-profile`, their MCP tools) and every
  changed output (`impact`, `requirements`, `stale`, `status`, `graph`, post-edit hook) MUST have
  JSON with an explicit format version and a committed JSON Schema; all changes are additive within
  format 1 (Principle IV). Text output stays a rendering of the JSON.
- **FR-036**: All new behavior MUST be deterministic (byte-identical for the same input,
  independent of file enumeration order and thread count) and covered by fixture corpora with
  hand-written expectations, including broken ones (malformed and misplaced mention markers,
  `[mentions]` schema errors, unknown selector names) and a NIST-like fixture slice.
- **FR-037**: The post-edit hook including the mention block MUST complete in under 200 ms, and
  `mentions`, `coverage`, `ref-profile`, `impact`, `requirements` and `status` in under 2 s, on the
  2,000-file corpus on reference hardware, gated by the instruction-count benchmarks (001/002).
- **FR-038**: `plumb rename-id` MUST rewrite the address in mention markers in the same single step
  as reference markers (001/FR-005a).
- **FR-039**: No part of this feature may use an LLM, embeddings, fuzzy matching, heuristics that
  affect results, git, network access or a running service, or an RDF/SPARQL engine or export.

### Changes to 001 and 002

| Item | Change |
|------|--------|
| 001 markers contract | `mention` is a reserved keyword; `<!-- plumb:mention <address> -->` is valid inline and in marker blocks (FR-007). Inline `plumb:` comments other than mention markers stay `marker.misplaced`. |
| 001 schema-toml contract | New optional `[mentions]` table; a reference type named `mention` is a schema error (FR-006, FR-007). |
| 001/FR-005a (rename-id) | Also rewrites mention markers (FR-038). |
| 001 output-json `graph` | File nodes gain `fields` (FR-028). |
| 001 post-edit hook / 002/FR-028 | Adds the mention block and the declared-only statement (FR-010, FR-026). |
| 002 impact / requirements | Advisory mention lists and declared-only statement (FR-011, FR-026). |
| 002 stale | Declared-hard-only statement (FR-026). |
| 002/FR-035–FR-036 (status) | Mention counts; new next step before `plumb lock` (FR-012). |
| 002/FR-040 (MCP tools) | New tools `coverage`, `mentions`, `ref_profile` (FR-013, FR-020, FR-025). |
| 002/FR-048–FR-051 (guide) | New sections (FR-030–FR-034). |

### Key Entities

- **Mention**: mentioning item, mentioned item, kind (address, name or term), location (path, line,
  column), matched text, status (unlinked, linked, marked), suggested reference type.
- **Mention marker**: an inline or marker-block comment naming an address; its scope (block or
  section); used or unused.
- **Mention configuration**: optional reference types for address/name and term mentions, and the
  name fields.
- **Selector**: document types, node kind, field conditions.
- **Coverage result**: X and Y sizes, uncovered entries, optional covered entries with witness and
  path, the parameters as resolved.
- **Profile pair**: reference type, source type, target type, count, source documents, per-document
  min/max, examples, applicable constraints.
- **Constraint suggestion**: rule (forbid, min, max), reference type, source and target type,
  description, TOML text.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Agent-eval criteria are measured by a targeted re-run on branch `002-agent-eval` with the same
harness, models, prompts and rubric, against the plumb version that implements this feature,
installed as the plugin with the MCP server.

- **SC-001** (coverage, scripts blocked): in the scripts-blocked variant (part 2 variant A for L3,
  part 3 variant `plugin` for cov-*), each run of L3 (2 runs) and of the 4 cov-* questions (3 runs
  each) answers with recall ≥ the earlier runs' (L3 42/42; cov-* as recorded), and the mean cost per
  question is at most that of the scripting variant `script` on the same cov-* questions; for L3,
  which has no scripting variant, at most the cheapest recorded variant ($0.49 per run).
- **SC-002** (S1 and Q1/Q2 mentions): with the fixture text of `proc-dunning#step-2` naming
  `rule-payment-terms#standard-term`, in both S1 runs the post-edit hook output after the agent's
  edit of `#standard-term` names `proc-dunning#step-2` as an unlinked mention; in both Q1 and both
  Q2 runs (same fixture text) at least one plumb output the agent received (impact, requirements,
  mentions, a hook or an MCP result) names it.
- **SC-003** (NIST 3a AU): with the NIST schema plus the constraints the reference profile suggests
  on the reference conversion of the other families, a wrong `enhances` reference from a control is
  a validate finding in 100% of runs where it is written (replay of the recorded wrong links, and
  the 3 AU re-runs), and every AU re-run still passes the 3a rule.
- **SC-004** (no overstated scope): in the re-run's Q2 answers, no claim that plumb flags undeclared
  dependents or soft references in `stale` (rubric reviewer).
- **SC-005** (no regression): every re-run scenario still meets its earlier pass rule.

Fixture and contract criteria:

- **SC-006**: On fixture corpora with hand-written expectations, 100% of address, name and term mentions
  are reported with the exact location and status, and zero mentions are reported inside code,
  markers, frontmatter, link destinations or longer tokens.
- **SC-007**: On every fixture corpus, adding or removing unlinked mentions and mention markers
  changes no exit code or result of validate, check, stop hook, lock, stale, impact entries or
  requirements entries (100%).
- **SC-008**: Coverage results equal the brute-force per-item answer (FR-016) on 100% of fixture
  queries, including allowed cycles, containment and max depth; the invoicing and L3 answers equal
  the hand-written and eval truth sets.
- **SC-009**: On the clean NIST-like and invoicing fixtures, adding all suggested constraints yields
  zero new findings; on the NIST-like fixture with the wrong links, they yield one
  `constraint.forbid` finding per wrong link.
- **SC-010**: All new and changed outputs are byte-identical across runs with varied file order and
  thread counts, and match committed JSON Schemas and goldens.
- **SC-011**: The post-edit hook including the mention block completes in under 200 ms, and
  `mentions`, `coverage` and `ref-profile` in under 2 s, on the 2,000-file corpus on reference
  hardware; the instruction-count benchmarks cover them.

## Assumptions

- **Decisions already made by the product owner** (no RDF, advisory mentions with an in-text marker,
  exact matching only, mention types configured in `plumb.toml`, the coverage query's scope, the
  reference profile with copyable suggestions, the guide additions, the declared-only wording, JSON
  and schemas for everything, 001/002 principles and budgets) are fixed; this spec makes them
  precise.
- **Inbound mentions** (FR-010 (b), FR-011, decided): S1's edit is of the payment terms, and Q1/Q2 are
  read-only, so the mention of the edited or queried item in another document must be surfaced by
  the post-edit hook and by impact; mentions in the edited file alone would not reach the agent.
  Impact also lists mentions of its dependents (analysis remediation): Q2 queries the regulation,
  and the undeclared dependent names the rule section that depends on it. The post-edit hook keeps
  the decided scope (changed items of the edited file).

- **Linked rule** (FR-005): any declared reference type counts, and containment on either side
  counts, consistent with how 001 propagates changes through enclosing sections and files.
- **Status scope** (FR-012): only touched files drive the next step, so an existing corpus with many
  historical unlinked mentions does not change status's next step forever.
- **Graph fields** (FR-028): added so scripts can filter by field values without reading files
  (the NIST field-filter questions); decided by the product lead.
- **Coverage semantics** (FR-016) reuse requirements/impact traversal so that coverage agrees with
  the closure commands agents already use; multi-condition questions (for example "has active
  enhancements but none in the high baseline") are answered with two calls and the covered list.
- **Eval fixture text**: for SC-002 the eval's `proc-dunning#step-2` text is changed to name its
  source; the declared references stay as they are. Scenarios, prompts and rubric are otherwise
  unchanged.
- **L3 cost bar**: part 2 has no scripting variant; the cheapest recorded variant (RDF, B) is used as
  the bar.

### Non-goals

- Inferring relations from prose meaning (numbers, paraphrases); only exact IDs, addresses,
  configured names and declared terms match.
- An RDF/SPARQL engine or a Turtle export.
- Changing the meaning of existing findings or exit codes.
- Applying suggested constraints automatically.
- Mentions of files by path or by markdown link destination.
- Matching titles or names that are not listed in `[mentions] names`.
