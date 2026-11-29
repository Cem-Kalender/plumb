# Research: onboarding an existing knowledge base (006)

Each item: decision, rationale, alternatives. Code references are to `main` at 7938b97
(`crates/plumb-core/src/…` unless stated).

## R1 — Managed block: where it is stripped

**Decision**: Detect well-formed Markdown managed blocks once per file in `parse/mod.rs`. Today
`managed_block.rs` (005) exposes only `block_lines(text, style)` (content lines) and `apply`, with
a private `locate`; add a public `locate_range(text, Style::Markdown) -> Result<Option<Range>,
Damage>` over the same `locate` (no behaviour change for plugin). This produces a byte range `managed: Option<Range>` on the
parsed document (plus findings for damaged markers). Then:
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

**Decision**: Reuse `managed_block.rs`'s Markdown parse. Its `Damage` error (`BeginWithoutEnd`,
`EndWithoutBegin`, `TwoBegins`, `EndBeforeBegin`) becomes the finding
`managed-block.damaged` at the marker line; no range is stripped then (the file is read as if no
block existed, FR-005). A file whose normalized content outside a well-formed block is whitespace
only is skipped in corpus loading (`plumb-owned`), before frontmatter checks (FR-006); it appears
in no output except a count in `validate`'s summary (`plumb_owned_files`), so it is not silent.

**Alternatives**: Treat block-only files as `frontmatter.missing`: would make `plumb plugin`
create a failing file on first run in a corpus that includes `AGENTS.md`.

## R3 — `plugin-in-corpus` narrowed

**Decision**: `in_corpus` (`crates/plumb/src/commands/plugin.rs:72`) checks every planned path:
`b.files`, `b.edits` and `b.blocks`. Skip the `b.blocks` entries whose style is Markdown
(`AGENTS.md`, `GEMINI.md`) in that check. All other kinds
(`owned` files, shared JSON, `.codex/config.toml`) keep the refusal. The planned block write keeps
005's `managed_block::apply` (append at the end after exactly one blank line, or replace the
bytes from begin to end line; CRLF/LF kept), which never reads or touches bytes before the block,
so frontmatter is preserved (FR-007a) without a code change; a test pins this with a
frontmatter-bearing `AGENTS.md` and a CRLF variant.

**Alternatives**: Drop the refusal entirely: the skill file and settings would become corpus
documents without frontmatter (failing validation).

## R4 — Path mention sources in the text collector

**Decision**: `TextCollector` (`parse/markdown.rs`) records two new lists per document, in source
order: `code_spans: Vec<(owner_block, content, range)>` from `Event::Code`, and
`link_dests: Vec<(owner_block, dest, range)>` from `Tag::Link`/`Tag::Image` `dest_url` (reference
definitions resolve into the link event's `dest_url` in pulldown-cmark, so the destination is
recorded at the link's position). Both get an owner by the existing `assign_owners`. The mention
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

**Decision**: Use the `regex` crate (already in `Cargo.lock` through dev tooling; becomes a direct
dependency of `plumb-core`; one-line reason: "finite-automaton regex for schema-declared key
patterns, linear time, deterministic") built with `unicode(false)`, preceded by a small hand-written
lexical check that rejects what the subset excludes and `regex` would accept (`^`, `$`, `\b`,
`\B`, `\A`, `\z`, `\p`/`\P`, inline flags `(?`); backreferences and lookaround are already
unsupported by `regex` and reported with its error position. No `regex-syntax` dependency. Matches are found per text block
with one combined automaton (`RegexSet` to pick the numbering, then the single pattern for the
span), filtered to token boundaries, leftmost-longest by the scanner's existing `best_at` rule.

**Rationale**: Hand-written matching for a regex subset is error-prone; `regex` has no
backtracking, guarantees linear time and is deterministic (Principle VIII allows it).

**Alternatives**: Prefix + digits only (`ADR-` + `\d+`): too narrow for `D-2024-03` or `B1a`.
Glob-like patterns: no repetition counts.

## R7 — Definitions and the per-row structure

**Decision**: Extend `TextBlock` with a `form` (`Paragraph`, `Heading{level}`, `TableRow{header}`,
`ListItem{top_level}`) and the byte range of the row or item (for list items: up to the next sibling
item's start, computed when the item closes). Definitions are read from blocks of register
documents: first cell of a body row, first text of a top-level list item, heading text, each
trimmed, matched against the numbering's pattern at offset 0 with a token boundary after.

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
(`fs.rs:685`), `load_state_files` (`fs.rs:348`), `InputErrorKind::Notlinks` (`lib.rs:73`), rule
codes in `validate/finding.rs`, and `edit/rename.rs` (a `rename_in_notlinks` beside
`rename_in_acks`).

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
lines (FR-043).

## R12 — Entries: addresses, lock, snapshot

**Decision**: Entry address `<doc-id>@<key>` (e.g. `decisions@ADR-12`). `Address` gains an entry
variant: `@` never occurs in a slug, so the form is distinguishable without the corpus (FR-050);
the key part is any non-empty string of ASCII letters, digits, `-`, `_`, `.` (keys outside that
alphabet make `entries = true` a schema error). Graph: entry nodes with a `Contains` edge from
the owner section or file. Lock: node lines with the entry address and `fp` (no `src`), so the
lock reader learns one address form. Snapshot: `node_text` for an entry is the row's or item's
byte range (heading definitions: the section's range). Fingerprint: canon tokens in the entry's
range (the same offset split as sections).

Accepted by the lead (2026-11-29). Older plumb binaries reject a lock with entry addresses (strict reader). This only happens when a
schema enables `entries`, which an older binary rejects anyway (`unknown-key`), so no corpus is
readable by one binary version and not the other in a new way.

**Inline reference markers in entries** (FR-053): accepted by `inline_html` when the comment is
inside a table row or list item that is an entry of a register with `entries = true`; elsewhere
still `marker.misplaced`.

## R13 — Performance plan

**Decision**: Measure first (tasks Phase 1): the generator gains `--onboarding` (instruction files,
backticked paths, registers incl. one 10,000-line register, numbering citations). Budgets from
FR-063. Stop-and-report thresholds: full mentions scan with paths and keys > 300 ms, post-edit
> 150 ms, or an in-memory apply of 1,500 decisions > 1.5 s on 2,000 files + register.

## R14 — Agent A/B evaluation

**Decision**: Eval repository branch `002-agent-eval`, new scenario "onboard": the agent gets the
synthetic onboarding fixture without references and the task "declare the references this
knowledge base relies on and lock it". Arm A: plumb 0.1.1 plugin; arm B: plumb with 006. Claude
only, same model, prompt and budget, 3 runs per arm. Metrics (SC-007): plumb tool calls, cost,
recall and precision against the truth set, references without an accept line (from the review
files and the final diff). Graded by script, not by a model.

## R15 — Synthetic onboarding fixture

**Decision**: Generated by `plumb-fixtures` with a fixed seed (`--onboarding`, seed 6), committed
as `tests/fixtures/onboarding/` (about 300 files) together with a hand-written `expected/` truth
set (hub links, false suggestions, undefined citations, `B` numbering resolutions). The generated
2,000-file benchmark corpus uses the same option at larger size. All names and contents are
invented.
