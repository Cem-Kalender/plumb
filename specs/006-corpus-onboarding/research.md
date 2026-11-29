# Research: onboarding an existing knowledge base (006)

Each item: decision, rationale, alternatives. Code references are to `main` at 7938b97
(`crates/plumb-core/src/…` unless stated).

## R1 — Managed block: where it is stripped

**Decision**: Detect Markdown managed blocks in the single parse pass (`parse/markdown.rs`): a
begin or end marker counts only as a top-level HTML block whose only content is that marker line
(FR-002a); marker lines inside fenced or indented code, blockquotes or list items are content.
The begin/end text and the `Damage` cases are shared with `managed_block.rs` (005), which keeps
its line-based `locate` for plugin. Add a public `locate_range(text, Style::Markdown)` there, and
have `plumb plugin` compare it with the parser-aware location for corpus files: if they differ
(e.g. marker lines inside a code fence), plugin refuses with `managed-block` (exit 5). This
produces a byte range `managed: Option<Range>` on the parsed document (plus findings for damaged
markers). Then:
- **fingerprints**: `canon::fingerprints` drops every token whose offset lies in the range
  (offset filter, the same mechanism the section split already uses with `partition_point`);
  offsets of the remaining tokens are unchanged, so section ranges stay aligned;
- **source hash** (`canon::source_hash`, called at `parse/mod.rs:236`): computed over the
  normalized content with the range's bytes removed (the hash needs no offsets);
- **text blocks, markers, headings**: `parse_markdown` skips events whose range starts inside the
  block (no `TextBlock`, no heading, no marker is produced); `plumb:` comments found there produce
  `marker.in-managed-block`;
- **snapshot text** (`snapshot::node_text`): the block's bytes are cut out of the file or section
  text before the final newline rule.

**Rationale**: Filtering by offset keeps the single-pass parser and canon's second parse aligned
(both use `markdown::options()`), and changes no fingerprint of a file without a block (golden
safety, SC-010).

**Alternatives**: Blank the block with spaces of equal length: keeps offsets, but spaces still
yield canonical tokens and change fingerprints whenever the block's length changes. Remove the
bytes before parsing: every line number after the block would shift and findings would point at
wrong lines.

## R2 — Damaged blocks and plumb-owned files

**Decision**: Classify the top-level marker lines found by the parser (R1) with
`managed_block.rs`'s `Damage` cases (`BeginWithoutEnd`, `EndWithoutBegin`, `TwoBegins`,
`EndBeforeBegin`); a damage becomes the finding
`managed-block.damaged` at the marker line; no range is stripped then (the file is read as if no
block existed, FR-005). A file whose normalized content outside a well-formed block is whitespace
only is skipped while parsing (`plumb-owned`), before frontmatter checks (FR-006). `Corpus` is
the immutable input (`lib.rs:84`), so the count is carried on `Parsed` (`plumb_owned_files`) and
reported in `validate`'s result, so it is not silent.

**Alternatives**: Treat block-only files as `frontmatter.missing`: would make `plumb plugin`
create a failing file on first run in a corpus that includes `AGENTS.md`.

## R3 — `plugin-in-corpus` narrowed

**Decision**: `in_corpus` (`crates/plumb/src/commands/plugin.rs:72`) checks every planned path:
`b.files`, `b.edits` and `b.blocks`. Skip the `b.blocks` entries whose style is Markdown
(`AGENTS.md`, `GEMINI.md`) in that check. All other kinds
(`owned` files, shared JSON, `.codex/config.toml`) keep the refusal. The planned block write keeps
005's `managed_block::apply` (append at the end after exactly one blank line, or replace the
bytes from begin to end line; CRLF/LF kept), which never touches the frontmatter or any byte
except at the end of the file (first write) or inside the block (rewrite), so frontmatter is
preserved (FR-007a) without a code change; a test pins this with a
frontmatter-bearing `AGENTS.md` and a CRLF variant.

**First write and the lock** (corrected after analysis round 2): `apply` does touch bytes
outside the block on a first write: it appends a line break to an unterminated last line and
then one blank separator line (`managed_block.rs:174-184`). The source hash of the content outside
the block therefore changes on a first write. Extending the plumb-owned range over those bytes
cannot fix this: the originals `text`, `text\n` and `text\n\n` all become
`text\n\n<block>` after a first write, so no range read from the final bytes reproduces all three
original hashes. The same holds for `plumb.snapshot`: `lock --check` also regenerates the
snapshot and compares it byte for byte (`lockfile.rs:364-382`), and the snapshot text of the file
node and of the section that runs to the end of the file (`snapshot::node_text`, `terminated`)
gains the added line break and blank line when they are hard-reference targets (analysis round
3). Decision: on a first write of a Markdown block into a corpus file that is untouched against
the committed lock, `plumb plugin` also rewrites that file's `src` in `plumb.lock` and the text
of that file's records in `plumb.snapshot` (fingerprints unchanged by construction: the added
bytes are whitespace outside canon's tokens and the block is cut), following `rename-id`'s rule
(001/FR-005a: refresh only for files untouched before). A rewrite of an existing block changes
nothing outside it, so lock and snapshot are left alone. Plugin reads the lock and snapshot
only when such a first write into a corpus file is planned; an unreadable or unparseable one
then makes plugin refuse before writing (exit 5). Every other run, including `--check`, never
reads them (005 behaviour). A state file whose bytes do not change is not written or listed. Before a first write, plugin also parses
the planned new text and refuses with `managed-block` when the corpus reading would not see the
appended block as a block (file ending inside an unclosed fence or HTML comment, FR-005).

**Restructuring of `plumb plugin`'s write loop** (honest scope, final after analysis round 6):
today `crates/plumb/src/commands/plugin.rs` (around lines 330-345) writes every planned path on
its own with `settings::write`, sequentially, project-relative, and `fs::apply_plan` writes
`FileEdit`s only through `planned_bytes`, which checks `normalize(raw) == before` and turns every
`\n` into `\r\n` when the raw file contains any `\r\n` (`fs.rs:638-662`); that would re-encode a
block file with mixed line endings. 006 keeps 005 intact for every non-corpus path:
- **every refusal check of a plugin run runs before any write** (`plugin-in-corpus`,
  `root-outside-project`, damaged or disagreeing blocks, planned text not read as a block,
  unreadable lock/snapshot when a first corpus write is planned, symbolic links, unparseable
  shared files);
- **every path outside the corpus** keeps 005's `settings::write` path, unchanged, written first
  in 005's order (so `--out` paths with backslashes and every other 005 case behave exactly as
  today; no `RelPath` change);
- **the corpus batch** is written last through one `fs::apply_plan` call rooted at the corpus
  root: the block files inside the corpus and `plumb.lock`/`plumb.snapshot` (all `RelPath`s
  under the corpus root). Block files use a new **raw-content file kind** of `FileEdit`
  (`edit/mod.rs`, `fs.rs`): `before: Option<raw bytes>`; `None` means the file must still be
  absent (create), `Some` must equal the raw bytes on disk (no normalization); the content is
  written unchanged. `plumb.lock`/`plumb.snapshot` use `apply_plan`'s existing root-file slots.
  The corpus block files are always at the corpus root (`AGENTS.md`/`GEMINI.md` are written at
  the project root, and are corpus files only when the corpus root is the project root), so the
  batch never creates directories and needs no symlink re-check after `create_dir_all`; T021
  asserts this (a planned corpus block path with a directory component is a programming error,
  refused before writing).
- **Failure**: a refusal writes nothing. If the corpus batch fails (a check or temporary write)
  after the non-corpus paths were written, those stay `written` and the corpus paths are
  `not-written`, exit 5, as today's `ApplyError` reports; a rename failing partway inside the
  batch is reported the same way. A run without a corpus block file behaves exactly as 005.

The plugin result (`PluginResult.paths`) gains `lock` and `snapshot` items when those files'
bytes change (contracts/cli.md). With `--host all`, `AGENTS.md` and `GEMINI.md` first writes
share one lock and one snapshot rewrite. `--check` does not list lock or snapshot.

Tests: first write into an `AGENTS.md` that ends with no newline, one newline and a blank line,
each LF and CRLF, with a lock and with the file node and its last section as hard-reference
targets (snapshot records present); `--host all` writing `AGENTS.md` and `GEMINI.md` in one run;
an already touched file; no lock; an unreadable lock and an unreadable snapshot (refused, nothing
written); `--check` output. Afterwards no file is touched and `lock --check` matches.

**Alternatives**: Drop the refusal entirely: the skill file and settings would become corpus
documents without frontmatter (failing validation). Narrow FR-007 to rewrites only: the first
`plumb plugin` run would then make CI's `lock --check` fail on every adopting repository.
Normalize trailing newlines in every file's `src`: changes `src` for existing corpora (SC-010).

## R4 — Path mention sources in the text collector

**Decision**: `TextCollector` (`parse/markdown.rs`) records two new lists per document, in source
order: `code_spans: Vec<(owner_block, content, range)>` from `Event::Code`, and
`link_dests: Vec<(owner_block, dest, range)>` from `Tag::Link`/`Tag::Image` `dest_url` (reference
definitions resolve into the link event's `dest_url` in pulldown-cmark, so for a reference-style
link the destination is recorded at the link's position; an unused definition yields nothing).
The mentioning item is assigned by source offset (innermost section containing the span, as
`assign_owners` does for blocks), not through a `TextBlock`: `TextCollector::close` drops blocks
with no scannable text (`parse/markdown.rs:134-143`), and a list item holding only a code span is
the typical instruction-file line. `close` is changed to keep a block that holds a code span or
link destination, so a block-scoped inline mention marker in the same paragraph or list item
applies to the path mention (003/FR-007). No percent-decoding of destinations (FR-011). The mention
scanner (`mentions.rs`) resolves them after the text scan (R5) and adds `MentionKind::Path` hits.

**Rationale**: Code-span and link-destination positions are discarded today (only a `\0`
boundary survives); recording them in the same pass costs one push per event. Text-scan semantics
(003) are unchanged, so existing mentions stay byte-identical.

**Alternatives**: Scan raw source lines with a regex for backticks: duplicates CommonMark's
code-span rules and breaks on escaped backticks.

## R5 — Path resolution

**Decision**: Build a `BTreeMap<corpus_path, doc_index>` of corpus files with a usable,
unambiguous ID. For each candidate (contracts/syntax.md rules), resolve `dir(mentioning)/p`, then
`p` from the root (root-only for a leading `/`), normalizing `.` and `..` lexically; the first hit
in the map wins. A fragment is compared with the target's anchors. Lookups are O(log n); no
filesystem access (the corpus is already loaded), so the core stays IO-free.

**Alternatives**: Ask the filesystem: IO in the core, and case-insensitive file systems would
resolve `Docs/X.md`, breaking determinism across platforms.

## R6 — Numbering patterns

**Decision** (revised after analysis round 2): a small hand-written parser for the subset of
contracts/schema-toml.md produces an AST; it reports `invalid-pattern` with the exact character
position of anything outside the subset (anchors, `\w`/`\s`/`\D` and other escapes, lazy
quantifiers, `{m,}`, flags, Unicode classes, backreferences, lookaround). From the AST plumb
computes (a) the set of characters a match can contain (literals, classes, `.` = printable ASCII
except space), used for `entries-key-alphabet`, and (b) a maximum match length (unbounded `*`/`+`
→ capped at 64 characters, the key length limit stated in the contract). The AST is printed back
as a `regex` pattern with explicit ASCII classes only (`[0-9]` for `\d`, `[!-~]` for `.`,
negated classes as explicit ASCII complements), wrapped as `^(?:…)$`; with `case = "ignore"` the
printer expands every ASCII letter in literals into its two-case class (`a` → `[aA]`); for a
class it first takes the member set as written, adds the other case of every letter in it
(non-letters unchanged, so `[Z-a]` gains `z` and `A` only), and only then complements a negated
class (so `[^a-z]` excludes both cases); it never uses `(?i)`, because Unicode-aware `(?i)` would also
match look-alikes such as U+212A KELVIN SIGN for `k` and U+017F LONG S for `s`; and compiled with the
`regex` crate (Unicode on; the classes are ASCII by construction, so `&str` matching is valid).
`regex` is a new direct dependency of `plumb-core` (already in `Cargo.lock`; one-line reason:
"finite-automaton regex for schema-declared key patterns, linear time, deterministic"); no
`regex-syntax`.

Matching is **leftmost-longest at each position**, as the contract says: at each token start in a
text block, the candidate ends are the token boundaries within the pattern's maximum length; the
anchored regex is tried from the farthest end to the nearest, and the first full match is the
key at that position. This is not the same as `regex`'s leftmost-first search plus a boundary
check (`ADR-1|ADR-12` would find `ADR-1` and fail the boundary in `ADR-12`), so that shortcut is
rejected. Cost: boundaries per position are few (keys are short) and the length cap bounds them;
measured in T003/T004.

**Rationale**: `regex` has no backtracking and is deterministic; the subset parser gives exact
error positions and the alphabet check that `regex` cannot.

**Alternatives**: Prefix + digits only (`ADR-` + `\d+`): too narrow for `D-2024-03` or `B1a`.
Glob-like patterns: no repetition counts.

## R7 — Definitions and the per-row structure

**Decision**: Extend `TextBlock` with a `form` (`Paragraph`, `Heading{level}`, `TableRow{header}`,
`ListItem{top_level}`) and the byte range of the row or item (for list items: up to the next sibling
item's start, computed when the item closes). Definitions are read from blocks of register
documents: first cell of a body row, first text of a top-level list item, text of a heading of
level 2–6 (a level-1 heading is the document title), each trimmed, matched against the numbering's pattern at offset 0 with a token boundary after.

**Rationale**: `TextBlock` already exists per row and per tight list item; it lacks only the form
and range. Loose list items produce Paragraph blocks today, so the item start is tracked on
`Tag::Item` open.

## R8 — Citations and `key` mentions in the scanner

**Decision**: Citations are a fourth candidate source in `best_at`, with order Address > Key >
Name > Term at equal length (FR-033). Resolution per FR-033 uses a `KeyIndex:
BTreeMap<(numbering, folded key), Vec<Definition>>` plus the scope matcher (R9). Defined →
`MentionKind::Key` hit targeting the innermost addressable item containing the definition (the
entry node when `entries = true`, else the owner section or file). Undefined → `Undefined` hit
with the nearest keys hint (the keys of the numbering sorted by (length, bytes) on either side of
the cited key; deterministic).

## R9 — Scopes

**Decision**: Compile each scope list once into a `globset::GlobSet` (already a dependency of the
`plumb` crate for `[corpus]`; moved or shared so the core can use it, still no new crate) plus a
`BTreeSet<doc_type>`. For each mentioning file the membership of every name source and numbering
is computed once (bitset per file), so the per-occurrence cost is a bit test.

**Alternatives**: Evaluate globs per occurrence: too slow on 10,000-line registers.

## R10 — `plumb.notlinks` file handling

**Decision**: `acks.rs` and `escalations.rs` share nothing but `Malformed` and `is_hash`; their
read/check/render code is duplicated. Add a small generic `record_file` module (header,
`line()`, `key()`, conflict predicate, `read`, `check` → not-canonical/conflicts/malformed,
`render`) and build `notlinks.rs` on it. Acks and escalations are **not** migrated in 006 (no
golden risk; a later cleanup may). Wiring follows the existing pattern: a `notlinks` field in
`EditPlan` (`edit/mod.rs:61`), `entries()`, `apply()`, the root-file loop of `fs::apply_plan`
(`fs.rs:685`), and `edit/rename.rs` (a `rename_in_notlinks` beside `rename_in_acks`, keeping
malformed lines byte for byte). It is **not** loaded by `load_state_files` (`fs.rs:348`) for every
command, unlike `plumb.acks`: only the readers of spec FR-025 load it, through a separate
`load_notlinks` that returns records plus `notlinks_problems`. A malformed line is the input
error `notlinks` (exit 5, `complete: false`, result still printed) in the mention-state readers
(FR-025 (a)); the advisory lists of `impact`, `requirements` and the post-edit hook set
`complete: false` and list it, with unchanged exit codes (FR-025 (b); plan.md Complexity Tracking); every other command never
loads the file. Problem codes `notlinks.*` are never validation findings; `notlink` and `mentions
--apply` refuse to write a malformed (exit 5) or conflicting (exit 1) file.

**Alternatives**: A third copy of the acks code (fastest, but a third place for the same bugs);
migrating acks and escalations now (touches 001/002 goldens for no 006 benefit).

## R11 — Bulk apply

**Decision**: `link` (`edit/link.rs:45`) re-parses the corpus and runs two full validations per
call (before/after, refusing on the first finding the edit introduces); 1,250 calls are
quadratic. Split it into (a) cheap local checks (type known, source and target exist and are
unambiguous, no self reference, `refs` form editable) and (b) a pure text edit on one file
(`write_refs_list` for frontmatter, marker insertion after the last ref line or the anchor line).
`link` keeps calling (a) + (b) + the before/after validation, unchanged. `mentions --apply`
parses once, computes current suggestions, checks every line (contracts/files.md) including (a)
per accept, applies (b) for all accepts in key order on in-memory texts (each edit sees the
previous ones, as successive `link` calls would), validates **once** after all edits, and maps
every introduced finding back to the review line whose inserted reference it is at (same path
and reference line, or for `constraint.*` the same source) → `review.link-refused`, nothing
written. Otherwise all changed files and `plumb.notlinks` go through `fs::apply_plan` (checks
every target, writes temps, renames in sorted order; a failed rename is reported as today).

**Rationale**: Byte equality with sequential `plumb link` calls (FR-044) holds by construction for
the text edit; refusals equal the per-call ones because every finding `link` would refuse on is
either a local check or attributable to its inserted line. One parse and two validations instead
of 1,250 and 2,500.

**Risk**: a finding introduced only by a combination of links (e.g. a `max` constraint exceeded by
two accepts together) is attributed to every contributing line; sequential `link` calls would
refuse only the later one. Acceptable: the apply is refused either way and the report names the
lines (FR-043). Attribution rules, in order: (1) a finding at a reference line inserted by an
accept → that accept's line; (2) a `constraint.*` finding → every accept whose inserted reference
has the constraint's source and reference type; (3) any other introduced finding (for example a
`cycle` component reported at another reference) → every accept whose inserted reference is in
a file the finding names, and if it names none of them, every accept line, each with
`review.link-refused` carrying the finding. Nothing is written in all cases.

## R12 — Entries: addresses, lock, snapshot

**Decision**: Entry address `<doc-id>@<key>` (e.g. `decisions@ADR-12`). `Address` gains an entry
variant: `@` never occurs in a slug, so the form is distinguishable without the corpus (FR-050);
the key part is any non-empty string of ASCII letters, digits, `-`, `_`, `.` (keys outside that
alphabet make `entries = true` a schema error). Graph: entry nodes with a `Contains` edge from
the owner section or file. Lock: node lines with the entry address and `fp` (no `src`), so the
lock reader learns one address form. Snapshot: `node_text` for an entry is the row's or item's
byte range. Only table-row and list-item definitions become entry nodes (analysis rounds 4 and 5): a
heading-defined key is never an address (no alias); it matters only for citation resolution,
where a citation resolves to the innermost addressable item containing the heading (anchored
section, enclosing section or file). Markers under the heading stay 001 section markers, so
001/FR-007b, existing edges and acks are untouched when `entries = true` is switched on.
`<doc-id>@<key>` naming no entry node is an unknown target. Fingerprint: canon tokens in the entry's
range (the same offset split as sections).

Accepted by the lead (2026-11-29). Older plumb binaries reject a lock with entry addresses (strict reader). This only happens when a
schema enables `entries`, which an older binary rejects anyway (`unknown-key`), so no corpus is
readable by one binary version and not the other in a new way.

**Checked** (T005, 2026-11-29): no fixture (`tests/fixtures/**`), example (`examples/`) or eval
schema (branch `002-agent-eval`: `evals/agent/kb`, `evals/agent/nist`) writes `@` in a reference
target (frontmatter `refs` or a marker), declares a `[numberings]` table, has a file named
`plumb.notlinks`, or uses the table form of `[mentions] names` (every `names` is a list of
strings). The new address form, table and file therefore change no existing corpus.

**Inline reference markers in entries** (FR-053): accepted by `inline_html` when the comment is
inside a table row or list item that is an entry of a register with `entries = true`; elsewhere
still `marker.misplaced`.

## R13 — Performance plan

**Decision**: Measure first (tasks Phase 1): the generator gains `--onboarding` (instruction files,
backticked paths, registers incl. one 10,000-line register, numbering citations). Budgets from
FR-063. Stop-and-report thresholds: full mentions scan with paths and keys > 300 ms, post-edit
> 150 ms, or an in-memory apply of 1,500 decisions > 1.5 s on 2,000 files + register.

**Measured** (T003/T004, 2026-11-29; `docs/benchmarks.md` "Onboarding (006)"): on
`plumb_fixtures::onboarding(1, 2000)` (942 path mentions, 2,069 definitions, 633 citations, a
10,000-line register), in memory, release build: full mentions scan with paths and keys
25.1–26.2 ms (threshold 300 ms); post-edit after a register row edit, including the inbound
citations of its keys, 42.7–43.0 ms (150 ms); apply of 1,500 decisions with one validation
44.3–45.0 ms (1.5 s). All below the thresholds. The key scan needs a prefilter: testing every
token start against the anchored pattern cost 122–140 ms for the full scan and 136–158 ms for the
post-edit path (above 150 ms once); finding candidate starts with the unanchored pattern first
gives the numbers above with identical matches, so T054 keeps it.

## R14 — Agent A/B evaluation

**Decision**: Eval repository branch `002-agent-eval`, new scenario "onboard": the agent gets the
synthetic onboarding fixture without references and the task "declare the references this
knowledge base relies on and lock it". Arm A: plumb 0.1.1 plugin (its example schema, with the instruction files then added to the corpus by the task so both arms see the same documents); arm B: plumb with 006. Claude
only, same model, prompt and budget, 3 runs per arm. Metrics (SC-007): plumb tool calls, cost,
recall and precision against the truth set, references without an accept line (from the review
files and the final diff). Graded by script, not by a model.

## R15 — Synthetic onboarding fixture

**Decision**: Generated by `plumb-fixtures` with a fixed seed (`--onboarding`, seed 6), committed
as `tests/fixtures/onboarding/` (about 300 files, including the 10,000-line `docs/decisions.md`
register with keys `ADR-1`…`ADR-1999`) together with a hand-written `expected/` truth
set (hub links, false suggestions, undefined citations, `B` numbering resolutions). The generated
2,000-file benchmark corpus uses the same option at larger size. All names and contents are
invented.

## R16 — Example schema change and its ripple (analysis round 2)

**Decision**: `[doc_types.instructions]` gets `dir = "."`. `dir` is required
(`schema/parse.rs:720`) and `check_dir` accepts `"."`, but `plumb new` builds the path as
`format!("{}/{slug}.md", dt.dir)` and `RelPath::new` rejects a `.` segment, so `plumb new` would
panic on `expect` (`edit/new.rs:92`). Fix in 006 (bug fix with a fixture): `dir = "."` means the
corpus root, so `plumb new instructions "Claude"` writes `claude.md` at the root (an agent renames
it to `CLAUDE.md` when it wants a host to read it; the guide's "Directory: ." states where). No
schema-language change. Other dirs (e.g. `agents/`) were rejected: instruction files are read by
hosts at the root or in the directory they govern, never in a dedicated folder. The "example
corpus" earlier specs mention does not exist in `examples/`; the instruction-file example lives
in the synthetic `tests/fixtures/onboarding/` and `tests/fixtures/instruction-files/` only.

The ripple is deliberate and planned (tasks T022a): the example schema must stay byte-identical to
the TOML block in 001's contracts/schema-toml.md (`example_schema_matches_contract`); every fixture
schema that extends the example must contain its lines in order
(`fixture_schemas_extend_the_example_schema`; 82 fixture schemas carry today's exact exclude line,
the rest are listed deviations or schema-error fixtures), so all of them gain the new exclude line and the
`instructions` type; the invoicing fixture README's "byte copy" note and
`schema_including_instruction_files()` (`cli_plugin_hosts.rs:734`) and the tests that use the
literal old exclude line (`cli_plugin.rs:572`, `:607`, `claude_guard.rs:789`, `cli_basics.rs:357`)
are updated; every guide, skill
and host golden derived from the example gains the `instructions` doc-type section, an allowed
SC-010 difference. Fixtures stay extending the example (no new `DELIBERATE_DEVIATIONS`), because the
test's purpose is that fixtures exercise the shipped schema.
