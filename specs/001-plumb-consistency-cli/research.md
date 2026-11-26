# Research: plumb

Each entry: Decision, Rationale, Alternatives considered. Crate versions checked on crates.io on
2026-11-26.

## R1. Markdown parser

- **Decision**: pulldown-cmark 0.13 with `ENABLE_TABLES`, `ENABLE_YAML_STYLE_METADATA_BLOCKS` and
  `into_offset_iter()`. Smart punctuation, footnotes and other extensions stay off.
- **Rationale**: every requirement is met by the event stream. Byte offsets give line numbers and
  the edit ranges `link` and `rename-id` need. A one-line `<!-- … -->` comment is a CommonMark HTML
  block (type 2), so markers arrive as `Html` events, and comments in code arrive as code text —
  which gives FR-007e for free. Events do not record bullet characters or emphasis delimiters, so two
  of the formatting rules are structural, not string hacks. It is fast and allocation-light, which
  matters for the 200 ms budget.
- **Alternatives**: comrak builds a full AST with source positions and has more extensions, but
  allocates a tree per file and is slower; no requirement needs its extras. markdown-rs: smaller
  ecosystem, no advantage here.

## R2. Frontmatter (YAML)

- **Decision**: take the metadata block text from pulldown-cmark and parse it with saphyr's event
  parser (`saphyr-parser`, saphyr 0.4) into plumb's own ordered value tree with line numbers. Accept a
  restricted subset: one document, no anchors/aliases, no tags, no complex keys, no duplicate keys.
- **Rationale**: serde_yaml (archived 2024) and serde_yml (deprecated) are out. Working from
  parser events lets plumb report exact lines and reject constructs whose behavior differs between
  YAML libraries — deterministic behavior comes from the restricted subset, not from the library.
  Agents write the files, so a strict subset costs nothing.
- **Alternatives**: yaml-rust2 (maintained, also event-based; saphyr is its successor by the same
  maintainers); serde-saphyr / serde_norway (serde convenience, but less control over spans and
  duplicate keys).

## R3. Canonicalization and fingerprints

- **Decision**: a section's canonical form is a token stream derived from pulldown-cmark events over
  the section's byte range, hashed with BLAKE3 and truncated to 128 bits (32 hex chars). Rules
  (implementing FR-020a–d):
  1. Marker `Html` events are dropped (FR-020d); other HTML is kept verbatim (trimmed).
  2. Adjacent `Text` events are joined; `SoftBreak` becomes a space; whitespace runs collapse to one
     space; text is trimmed at block boundaries. This covers whitespace, blank lines and reflow.
  3. `Paragraph` start/end directly inside a list `Item` is dropped, so tight vs loose lists (blank
     lines between items) hash the same.
  4. Tags keep only semantic attributes: heading level, list ordered flag and start number, link and
     image destination and title, code-block info string, table column alignment.
  5. `Code` and code-block text are kept byte-exact (whitespace in code is content).
  6. Emphasis and list bullets need no rule: the events carry no delimiter character.
  7. `HardBreak` is kept (it is visible in the parse, so it is content by FR-020c).
  8. Tokens are written length-prefixed into the hasher, so no two streams collide by concatenation.
  9. File fingerprint = canonical frontmatter (keys sorted, `id` and `refs` removed, values as parsed
     scalars) + the whole body's token stream.
- **Rationale**: hashing a structure derived from the parse makes "formatting-only" an explicit,
  testable list. 128 bits keeps lock lines short with negligible collision risk.
- **Alternatives**: re-render to normalized markdown and hash the text (pulldown-cmark-to-cmark):
  extra dependency, and its output is not specified to be stable across versions. Raw-text
  normalization with regexes: fragile and wrong for code.
- **Fixtures**: one before/after pair per rule, plus every pair listed in FR-020d.

## R4. Lock and acknowledgement formats

- **Decision**: JSON Lines with a header line and one entry per line, fixed key order, sorted
  entries ([contracts/lock-format.md](contracts/lock-format.md)). Recommend
  `plumb.acks merge=union` in `.gitattributes`.
- **Rationale**: one entry per line gives minimal diffs. JSON strings handle any reason text and
  path safely; serde_json is already a dependency. Union merge lets concurrent acknowledgements merge
  without conflicts; the lock is regenerated instead (FR-025c).
- **Alternatives**: TOML (multi-line tables are readable, but rewriting tends to reformat, and union
  merge breaks multi-line entries); a custom tab-separated format (needs its own escaping rules).

## R5. Frontmatter layout for file-level references

- **Decision**: a reserved `refs` key: a map from reference type to a list of targets
  ([contracts/markers.md](contracts/markers.md)).
- **Rationale**: one target per line in diffs; grouping by type makes the kind of each dependency
  visible at a glance; `link` appends to one list.
- **Alternatives**: a list of `{type, target}` objects (twice the lines); one top-level key per
  reference type (collides with schema fields).

## R6. IDs and anchors without regular expressions

- **Decision**: fixed character rules: ID = `<id_prefix>-<slug>`, slug and anchor
  `[a-z0-9]+(-[a-z0-9]+)*` with schema-defined maximum lengths. `plumb new` derives the slug from
  the title: lowercase ASCII letters and digits are kept, every other run of characters becomes one
  hyphen, the result is trimmed and truncated at a hyphen. An empty slug requires `--id`. If the
  generated ID already exists, `new` refuses and requires `--id`; it never adds suffixes.
- **Rationale**: deterministic, readable in diffs, and no regex engine needed (Principle VIII). The
  schema still controls prefixes and lengths.
- **Alternatives**: schema-supplied regex (adds the regex crate; derived rules for `new` become
  impossible to generate); transliterating non-ASCII titles (needs Unicode tables, and the results
  differ between libraries).

## R7. Graph, impact and cycles

- **Decision**: petgraph 0.8 `DiGraph`, nodes inserted in address byte order.
  - **Impact**: a 0-1 BFS over reversed propagation edges. Hard references cost 1; containment
    (section → enclosing section → file) costs 0. Seeds are the changed items. Neighbors are
    visited in address order, and every reference that reaches a node at its shortest distance is
    recorded in `via` (FR-017).
  - **Cycles**: `petgraph::algo::kosaraju_scc` on the propagation graph (not `tarjan_scc`, which
    recurses once per node on a path and overflows the stack on a long cyclic chain). A component is reported if it
    has more than one member and contains a hard reference whose type has `allow_cycles = false`.
    Members are sorted. The example cycle comes from a BFS inside the component from the smallest
    member back to itself, visiting neighbors in address order, so it is the shortest cycle and the
    smallest such sequence. Linear in graph size (FR-018b).
  - **Constraints**: evaluated after the graph is complete, per document, counting both frontmatter
    and marker references (FR-013a).
- **Rationale**: as specified by the user; petgraph's Kosaraju is linear and iterative, and the
  components are sorted by smallest member afterwards, so their order never matters.
- **Alternatives**: a hand-written graph (fewer dependencies, but more code to get right).

## R8. Determinism enforcement

- **Decision**:
  - `clippy.toml` `disallowed-types` bans `std::collections::HashMap`/`HashSet` in `plumb-core`.
    Internal uses that never reach output need `#[allow]` with a comment.
  - File discovery (walkdir + globset) collects paths, converts them to `/`-separated `RelPath`s
    and sorts them in byte order.
  - Rayon parses files in parallel into a `Vec` indexed by the sorted order. Graph construction
    and output run single-threaded on sorted data.
  - Output and lock contain only corpus-relative paths and values derived from input.
  - Line endings are normalized (`\r\n` → `\n`) before parsing.
- **Rationale**: Principle I, made mechanical so a reviewer cannot miss it.
- **Test**: the determinism test (Principle I gate) runs every command through the CLI layer twice
  per fixture: once with a shuffled directory listing (injected through a `Lister` trait in
  discovery) and once each with 1 and 8 rayon threads, then compares bytes. Shuffling at `Corpus`
  level would prove nothing, because `Corpus.files` is a `BTreeMap`.

## R9. No git dependency

- **Decision**: plumb never runs git or links libgit2. CI passes the target branch's lock:
  `git show origin/main:plumb.lock > "$RUNNER_TEMP/base.lock"` and then
  `plumb stale --baseline "$RUNNER_TEMP/base.lock"`.
- **Rationale**: as specified by the user. It also keeps the core testable with in-memory locks.
- **Edge**: when the target branch has no lock yet, CI skips the comparison and says so; `stale`
  without any lock exits 4.

## R10. Performance strategy

- **Early confirmation**: the single-file impact benchmark (2,000-file generated corpus, no cache) is
  one of the first tasks, before any feature that assumes no cache is needed.
- **Decision**: no cache at first. Impact needs every file's references, so every command reads and
  parses the whole corpus in parallel. `impact` and `validate` skip fingerprinting except where
  needed (`impact --changed` hashes only the target file). Add a `.plumb/` cache only if the
  benchmarks show the single-file budget cannot be met without it.
- **Rationale**: about 2,000 files of a few KB each is ~10 MB. pulldown-cmark parses well over
  100 MB/s on one core, so a parallel parse is tens of milliseconds and fits the 200 ms budget with
  room for YAML and graph construction. To be confirmed by the criterion benchmark early in
  implementation.
- **Benchmarks**:
  - **Merge gate**: instruction counts with gungraun 0.20 (the renamed successor of iai-callgrind;
    same author and model) on Linux. CI benchmarks the PR and its merge base in the same job and fails
    on a regression above the threshold.
  - **Threshold**: proposed at 3% of total instructions per benchmark, recorded in
    `docs/benchmarks.md` (Principle VI). Changing it is a docs change, reviewed like any other.
  - **Local wall-clock**: criterion 0.8, checking the absolute budgets (full validate of 2,000 files
    under 2 s, single-file impact under 200 ms).

## R11. Claude Code hooks

- **Decision**: two adapter subcommands, `plumb hook claude post-edit` and `plumb hook claude stop`
  ([contracts/cli.md](contracts/cli.md)). They read the hook's stdin JSON and print the documented
  output JSON.
- **Facts used** (Claude Code hooks reference, code.claude.com/docs/en/hooks, checked 2026-11-26):
  - PostToolUse input has `tool_input.file_path`; context reaches Claude only through
    `hookSpecificOutput.additionalContext` (plain stdout does not), capped at 10,000 characters.
  - Stop blocks with `{"decision":"block","reason":…}` and exit 0; input has `stop_hook_active`.
    Claude Code lets the agent stop after eight consecutive blocks without a tool call.
  - On Windows, hooks run in Git Bash or PowerShell, and `file_path` uses backslashes.
- **Rationale**: compared with shell scripts using jq, the adapters work identically on all
  platforms, need no extra tools, and the hook output format is covered by golden tests.
- **Minimum Claude Code version**: 2.1.143 (first version with the Stop-hook block cap), confirmed by
  the user and documented in `docs/hooks.md`.
- **Adapters translate only**: no logic of their own; truncation is always announced with the
  omitted count and the full-list command (Principle III), with golden tests.
- **Block messages** state the three options: update the dependent, acknowledge it with a reason,
  or report the unresolved dependents to the user.
- **Open check during implementation**: confirm whether `MultiEdit` still exists as a tool name.
  Keeping it in the matcher is harmless either way.

## R12. Output contract tooling

- **Decision**: serde + serde_json for output; JSON Schema generated with schemars 1.x into
  `schemas/`, committed, and compared in a test; golden tests with insta 1.x (JSON snapshots); clap
  4.x for the CLI.
- **Rationale**: the schema files are derived from the same types that produce the output, so they
  cannot drift (Principle II applied to the output contract).

## R13. Fixture generator

- **Decision**: workspace crate `plumb-fixtures` (`publish = false`, dev-only). It uses
  `rand_chacha::ChaCha8Rng` with a fixed seed — reproducible across platforms and rand versions —
  to generate policy corpora of 1,000 and 2,000 files:
  - exactly 10% regulations (3–6 articles each), 30% rules (2–4 sections), 40% procedures
    (2–5 steps), 20% definitions (one section, one declared term);
  - references are declared **per section**, so the graph is denser than "per document"
    suggests: every rule section `requires` 1–2 regulation articles, every procedure step
    `requires` 1–3 rule sections (so a procedure has at least 2), and 60% of the
    non-definition documents (≈ 49% of all files) `uses-term` one definition — half in
    frontmatter `refs`, half as a marker in the first section;
  - measured on the seed-1, 2,000-file corpus: 4.5 articles per regulation; 2.9 sections and
    4.4 `requires` per rule (1.5 per section); 3.5 steps and 7.1 `requires` per procedure (2.0
    per step); 7,872 graph nodes and 15,175 edges. Benchmarks (docs/benchmarks.md) depend on
    these densities; changing them changes the baseline.
  - Only the raw `next_u64` stream of `ChaCha8Rng` is used (with a modulo), not rand's
    distribution helpers, so a corpus depends only on the seed, the file count and the
    generator code.

  Broken variants apply mutations from a catalog (typo in a target, deleted anchor, duplicate ID,
  misplaced marker, marker in a `#` section, constraint violation, injected cycle, duplicate term,
  malformed YAML, …). Each mutation records its expected finding (rule, path, line, value) in a
  manifest. Corpora are built in memory; CLI tests write them to a temp directory.
- **Rationale**: Principle VII; manifests make "reports every injected error exactly" a
  mechanical assertion (SC-001).

## R14. Hints

- **Decision**: Levenshtein distance from strsim 0.11. Candidates are restricted to the right kind
  (IDs, anchors of the target file, reference types, doc types, fields). A candidate qualifies if
  its distance is ≤ 2 and ≤ a third of the value's length. The best is the smallest distance, then
  byte order; one suggestion per finding. Hints are computed after the finding list is final and
  never change it.
- **Suggestion rule** (decided by the project owner, verbatim):

  > LOCAL RULE — a suggestion must (a) make the reported finding go away when applied, and (b) not cause a new finding at the same spot: same reference (incl. its constraint.forbid, ref.self, ambiguity, unknown target/anchor), same frontmatter key or field (incl. duplicate key and the field's value kind/enum/date), same anchor or ID (incl. duplicates), and (c) for an id.format or anchor change on an address that other documents reference, suggest the `plumb rename-id <old> <new>` command instead of a hand edit (or no suggestion if rename-id cannot apply). Cascades elsewhere (e.g. a repaired type exposing field checks, constraint.min/max of a now-checkable document, newly checkable unsourced refs) are allowed and must be documented in R14.

  Implementation: every hint names the slot its text would be written in (`validate/suggest.rs`:
  reference type, target, rename, anchor, ID, field, document type, or a closed vocabulary), and
  `Checker::finalize` applies the rules that text would face there, returning the text, a
  `plumb rename-id` command (rule c), or nothing. The property test
  `applied_suggestions_follow_the_local_rule` applies every suggestion in all fixtures, the
  generated broken corpora and the review probes and checks (a) and (b) exactly.
- **Documented cascades** (new findings away from the repaired spot, allowed): a repaired type
  exposes that type's field checks (`field.missing`, `field.invalid`, `field.unknown`); a
  repaired ID or type makes the document subject to its constraints (`constraint.min`,
  `constraint.max`, `constraint.forbid`) and cycle detection (`cycle`); a repaired ID or anchor
  gives the references under it a source, so they are newly checkable (`ref.self`, and the
  constraints above).
- **Complexity**: large candidate sets (all IDs; the anchors of one file) are indexed once per
  validation in a trie (`hints::NearIndex`). A query walks the trie with one Levenshtein row per
  node and stops where the whole row exceeds the allowed distance, so its work is the number of
  trie nodes within that distance of a prefix of the value, not the number of candidates; only
  the near candidates, best first, are checked against the rule, and the first acceptable one is
  used. Resolving all hints is near linear in the corpus (deterministic work-count test
  `hint_resolution_work_is_linear`: 4× the unknown targets or unknown anchors costs < 6× the
  counted work; quadratic would be 16×).
- **Alternatives**: hand-written Levenshtein (about 30 lines, saves one tiny dependency; acceptable
  either way); Jaro-Winkler (worse on hyphenated IDs).

## R15. Applying edits (`new`, `link`, `rename-id`, `ack`, `lock`)

- **Decision**: the core returns an `EditPlan` (byte-range edits and full new contents for lock and
  acks). The CLI writes each file to a temp file in the same directory, then renames all of them.
  If any temp write fails, nothing is renamed and the command exits 5. If a rename fails partway
  (rare), the command lists exactly which files were and were not replaced and exits 5 — loud, not
  silent.
- **Rationale**: as close to atomic as a filesystem allows without a journal, and fully testable in
  the core.

## R16. Release builds

- **Decision**: a GitHub Actions matrix building `x86_64-unknown-linux-musl`,
  `aarch64-unknown-linux-musl`, `x86_64-apple-darwin`, `aarch64-apple-darwin` and
  `x86_64-pc-windows-msvc` (with `+crt-static`).
- **Note**: macOS does not support fully static binaries; the binary links only the system library
  (libSystem), which is present on every Mac. Linux (musl) and Windows builds are fully static.

## R17. Dependency list (Principle VIII, one-line reasons)

| Crate | Where | Reason |
|-------|-------|--------|
| pulldown-cmark | core | CommonMark parsing with offsets (R1). |
| saphyr-parser | core | YAML events with positions for the restricted frontmatter subset (R2). |
| blake3 | core | Fast, stable content hash (R3). |
| petgraph | core | Graph and SCC (Kosaraju, R7). |
| serde, serde_json | core | Output, lock and acks (R4, R12). |
| toml | core | `plumb.toml` (schema). |
| strsim | core | Edit distance for hints (R14). |
| schemars | core (feature `json-schema`) | Generated JSON Schema files (R12). |
| rayon | core | Parallel parsing (R8). |
| clap | cli | Argument parsing. |
| walkdir, globset | cli | File discovery and include/exclude patterns. |
| rand_chacha | fixtures (dev) | Seeded, portable generator (R13). |
| rand | fixtures (dev) | `Rng`/`SeedableRng` traits for the ChaCha generator (only `next_u64` is used, R13); pinned exactly with rand_chacha. |
| tempfile | dev | Temporary corpus directories for CLI tests and generated corpora on disk. |
| insta | dev | Golden tests. |
| gungraun, criterion | dev (benches) | Instruction-count gate and wall-clock checks (R10). |

None of these introduces nondeterminism into output, provided R8 holds.
