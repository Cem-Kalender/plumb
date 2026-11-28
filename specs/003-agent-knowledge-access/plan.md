# Implementation Plan: finding what is not linked, and querying what is (agent knowledge access)

**Branch**: `003-agent-knowledge-access` | **Date**: 2026-11-27 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/003-agent-knowledge-access/spec.md`

## Summary

003 extends the 002 binary; it does not restructure it.

- **Core additions** (`plumb-core`, IO-free):
  - text blocks and mention markers recorded by the existing markdown pass (R1, R4);
  - the mention index and scanner for addresses, configured names and terms (R2), and the
    linked/marked rule (R3);
  - the coverage query: a reference-type filter on the propagation traversal and a linear
    two-label multi-source BFS (R6);
  - the reference profile with constraint suggestions, reusing the constraint counter (R8);
  - `[mentions]` in the schema; `fields` in the graph export; mention lists and `covers` in
    impact, requirements and stale; status counts and the `link-mentions` next step;
  - guide sections and MCP tool definitions for the three new tools.
- **CLI additions** (`plumb`, thin): commands `mentions`, `coverage`, `ref-profile`; the post-edit
  adapter's mention block; three MCP tools in the existing hand-written server.
- **No new crates or dependencies.**
- **Testing**: 001/002's model (hand-written fixtures and goldens, determinism test, gungraun gate),
  plus a property test of coverage against brute force, mention cases added to existing fixtures, a
  NIST-like fixture slice, and a targeted agent-eval re-run as final acceptance.

## Technical Context

**Language/Version**: Rust stable (toolchain 1.100), edition 2024. Same workspace as 001/002.

**Primary Dependencies**: unchanged (pulldown-cmark, petgraph, serde, serde_json, schemars, toml,
blake3, rayon as before). Matching is in-house (R2).

**Storage**: none new. Reads `plumb.toml` (new `[mentions]` table), corpus files, `plumb.lock`
(touched files). Writes nothing new; `rename-id` also rewrites mention markers.

**Testing**: `cargo test`, insta goldens. New fixtures:
- mention cases added to existing fixtures (`invoicing`: `proc-dunning#step-2` names its source;
  `terms`: term mentions; `markers-in-code`: excluded positions) with their goldens reviewed;
- new: `mentions-basic`, `mentions-names`, `mentions-markers` (incl. broken: misplaced, malformed,
  unused), `mentions-schema-errors`, `coverage-containment`, `nist-slice` and
  `nist-slice-wrong-enhances`;
- the generated 2,000-file corpus with `--mentions` and the eval's L3 truth set.

**Target Platform**: as 001/002.

**Project Type**: CLI tool plus library (Cargo workspace), unchanged.

**Performance Goals**: post-edit hook including the mention block < 200 ms; `mentions`, `coverage`,
`ref-profile`, `impact`, `requirements`, `status` < 2 s on the 2,000-file corpus; instruction-count
gate as 001/002. The mention scan is measured first (R13, task T003).

**Constraints**: byte-identical output; no git, network or daemon; JSON and JSON Schema for every
new output; additive within format 1; no change to any existing finding, exit code or result.

**Scale/Scope**:
- 3 new subcommands (21 in total) and 3 MCP tools (15);
- 1 new `plumb.toml` table; 1 reserved marker keyword;
- no new finding rule codes; 5 new schema error codes (`[mentions]`, `reserved-name`);
- 39 FRs + FR-001a.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Pre-design check (2026-11-27):

- [x] **I. Determinism**: mentions are exact token, name and normalized-term matches; coverage and
  the profile are pure functions of the graph, schema and arguments; suggestion rules are fixed;
  all output sorted (contracts/output-json.md).
- [x] **II. Schema single source**: which reference type a mention suggests, which fields are names,
  and whether terms are matched come from `[mentions]`; coverage selectors and profile types come
  from the schema; guide and tool texts are schema plus fixed workflow text.
- [x] **III. Fail loudly**: results with missing graph items say so (`graph_findings`,
  `complete: false`); ambiguous names and unused markers are listed, never silently dropped; MCP
  cuts are explicit.
- [x] **IV. Machine-first**: three new JSON results with schemas; all changes additive; no new
  exit code.
- [x] **V. Explicit over inferred**: a mention is a hint, never an edge (FR-008); only the agent's
  explicit `link` creates a reference; dismissal is an explicit marker in the text.
- [x] **VI. Performance**: budgets unchanged; scan measured first; new benchmarks under the gate.
- [x] **VII. Realistic corpora**: existing fixtures extended, NIST-like slice, broken fixtures for
  markers and schema, generated corpus with mentions.
- [x] **VIII. Minimal footprint**: no new dependency.

**Under strain (no violation)**:
- **V**: a mention suggests a candidate edge, which Principle V allows only outside the
  deterministic core and never affecting validation, graph or impact results. Reading applied here
  (as Principle I does for hints): the "core" is the result computation (parsing into the model,
  validation, graph, impact entries, staleness, completion). `mentions.rs` is not called by any of
  them; it runs on the parsed documents after the result is final, and its output goes only into
  separate advisory fields (`mentions`) and text blocks, like hints. The crate it lives in
  (`plumb-core`, chosen for IO-free testing) is code organization, not the core in Principle V's
  sense. Mentions are exact matches, not inferences. SC-007 / T021 test that no result, edge or
  exit code changes. Reviewers confirm this reading at the US1 checkpoint.
- **I**: term matching uses 001's normalization (lowercase, whitespace), which is exact and
  locale-independent; no stemming.

Post-design re-check (after Phase 1): all items still pass. The design adds no file, cache,
service or dependency. Every new output has a contract, a schema and a golden plan.

## Project Structure

### Documentation (this feature)

```text
specs/003-agent-knowledge-access/
├── plan.md              # This file
├── research.md          # Phase 0: R1–R15
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1: end-to-end validation, incl. the eval re-run
├── contracts/
│   ├── cli.md           # new/changed commands, post-edit block, status next step
│   ├── output-json.md   # new/changed JSON results
│   ├── syntax.md        # mention grammar, linked rule, mention marker, [mentions], suggestion TOML
│   ├── mcp.md           # coverage, mentions, ref_profile tools; changed tools; guidance
│   └── guide.md         # guide sections and declared-only wording
├── checklists/requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
├── plumb-core/src/
│   ├── parse/markdown.rs   # CHANGED: text blocks with offset maps; inline mention markers (R1, R4)
│   ├── parse/markers.rs    # CHANGED: `mention` keyword
│   ├── schema/parse.rs     # CHANGED: [mentions], reserved `mention`
│   ├── mentions.rs         # NEW: MentionIndex, scanner, linked/marked rule, MentionsResult (R2, R3, R5)
│   ├── coverage.rs         # NEW: selectors, RefFilter traversal, two-label multi-source BFS (R6, R7)
│   ├── profile.rs          # NEW: reference profile and suggestions (R8)
│   ├── graph.rs            # CHANGED: propagation predicate parameterized by RefFilter
│   ├── validate/constraints.rs # CHANGED: counting function shared with profile
│   ├── impact.rs / requirements.rs / stale.rs # CHANGED: mentions lists, `covers`
│   ├── status.rs           # CHANGED: mention counts, link-mentions step
│   ├── export.rs           # CHANGED: node `fields`
│   ├── guide.rs            # CHANGED: four sections, tool lines, marker syntax
│   ├── mcp_tools.rs        # CHANGED: three tools, descriptions, instructions sentence
│   ├── edit/rename.rs      # CHANGED: mention markers
│   └── output.rs           # CHANGED: new result types (+ schemars)
├── plumb/src/
│   ├── cli.rs              # CHANGED: mentions, coverage, ref-profile
│   ├── commands/           # NEW: mentions.rs, coverage.rs, ref_profile.rs (thin)
│   ├── hook.rs             # CHANGED: post-edit mention block
│   ├── mcp/tools.rs        # CHANGED: dispatch for three tools
│   └── render.rs           # CHANGED: text for new commands, blocks, declared-only lines
└── plumb-fixtures/         # CHANGED: `--mentions` option for generated corpora; NIST-like slice generator not needed (hand-written)
tests/fixtures/             # new and extended corpora (Technical Context)
schemas/                    # mentions, coverage, ref-profile; changed impact, requirements, stale, status, graph
docs/                       # benchmarks.md (mention scan, coverage), claude-code.md (new tools), mentions.md (NEW: user doc)
```

**Structure Decision**: no new crate. All semantics are in `plumb-core` and testable in memory;
the CLI adds argument parsing, rendering and the hook block, matching 001/002's thin CLI.

## Agent eval harness (acceptance, not part of this repository's build)

On branch `002-agent-eval` of the eval repository (`evals/agent`), research R15:
- the kb's `proc-dunning#step-2` names `rule-payment-terms#standard-term` (references unchanged),
  re-locked with the plumb under test;
- L3 (part 2, variant A) and cov-* (part 3, variant `plugin`), scripts blocked, with the new plugin;
- 3a AU with the NIST schema plus `ref-profile` suggestions from the other families, plus a
  deterministic replay of the two recorded wrong `enhances` links;
- S1 (2 runs) and Q1/Q2 (2 runs each) with the changed fixture.
Graded with the earlier rubric and scorers; results in `evals/agent/results/after-003.md`.

## Order of work (for /speckit-tasks)

1. Performance spike first: text blocks + scanner prototype over the generated corpus with
   mentions; measure the full scan and the post-edit inbound path (R13). Stop and report if over
   the R13 limits.
2. Foundation: schema `[mentions]`, `mention` keyword and marker forms, text blocks, graph
   `fields`, RefFilter in graph traversal; fixtures.
3. US1 mentions (core → command → hook → impact/requirements → status → MCP).
4. US2 coverage (core with property test → command → MCP). Can run in parallel with US1 after the
   foundation.
5. US3 profile; US4 wording; US5 guide (last, it names everything).
6. Benchmarks, determinism sweep, docs, then the eval re-run ([LEAD]).

## Decisions made at plan time

1. **Same-document witnesses** (spec FR-016, edge cases): a Y node in X's own document never covers
   X. Reason: exact linear computation (R6) and the natural reading of "named by another document";
   the spec was amended accordingly.
2. **Mention column** counts Unicode scalar values (agents and editors count characters, not bytes).
3. **`complete: false`** for `mentions` when `graph_findings > 0`, like `graph` (Principle III);
   `coverage` and `ref-profile` keep `complete: true` and warn, like `impact`.

## Complexity Tracking

No constitution violations. Deviations from the planning input:

| Deviation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Two-label multi-source BFS for coverage | FR-018: linear regardless of |X| with exact same-document exclusion. | Per-item BFS: quadratic on 2,000 files. |
| Prefilter for inbound mentions in the hook | Keeps the 200 ms budget with term mentions enabled. | Persistent index: a cache file for a problem the prefilter solves. |

### T070 constitution review (Polish, `git diff main...HEAD` of spec 003)

Reviewed after all stories and the Polish follow-ups. No violation found; recorded points:

- **V (mentions are advisory)**: `crates/plumb-core/src/mentions.rs` is called only after a result
  is final: `impact::mentions_of` (after `compute`), `requirements` (after the requirement lists),
  `status::unlinked_counts` (after the completion check; it feeds only the `mentions` counts and
  the lowest-priority `link-mentions` next step), and the post-edit hook's last block. Validation,
  graph build, staleness, completion and every exit code never call it. Tested by SC-007/T021
  (`mentions_invariance.rs`, all fixtures, table and markers on/off) and, since Polish, by
  `mentions_agree_with_impact_and_requirements` and `post_edit_lists_equal_the_full_scan` (the
  inbound prefilter equals the full scan, including a final sigma before `.` + letter).
- **II (no hardcoded type or field)**: the only domain wording in non-test source was the
  `coverage` MCP tool description's example ("steps backed by no regulation, sections carried out
  by no procedure"); removed in Polish, and the `mentions` description now names only the mention
  kinds the schema enables (contracts/mcp.md amended). A test checks that no tool description names
  a document type or reference type of the example schema. Literal type names remain only in
  `#[cfg(test)]` modules and benches.
- **I**: no `HashMap`/`HashSet`, clock or randomness added; `fold_lower` (the prefilter's
  lowercase) is a fixed mapping. Determinism sweep `sweep_003` covers every new output.
- **IV**: three new results with schemas; all other changes additive (CHANGELOG); no new exit code.
- **VI**: SC-011 numbers in docs/benchmarks.md (Polish section). The gungraun benchmarks
  `mentions_full` and `post_edit_with_mentions` build but have not been executed (no Valgrind on
  the reference machine); CI records their first counts.
- **VIII**: no dependency added (`Cargo.toml`/`Cargo.lock` unchanged against `main`).

| Deviation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| The MCP guide names the `link` tool only in "Unlinked mentions" (003 text); 002's workflow and decision-rule text keep `plumb link`, as they keep `plumb ack`, `plumb escalate` | The MCP access paragraph already maps every command to its tool; 003's new section is where the review asked for the tool name. | Renaming every command in 002's shared text for MCP: a larger golden change outside 003's scope. |

