<!--
Sync Impact Report
==================
Version change: 1.0.0 → 1.1.0

Bump rationale (MINOR):
- No principle is removed, and no rule is redefined in a way that makes previously compliant
  results non-compliant. Under this constitution's versioning rules that rules out MAJOR.
- Principle I: what plumb guarantees is unchanged. Validation outcomes, exit codes, graph edges,
  impact and staleness results stay strictly heuristic-free and deterministic. Heuristics are now
  allowed only in diagnostic hints and fix suggestions, which are advisory and still
  deterministic. This narrows the scope of a ban; it does not redefine the guarantee.
- Principle II: adds a new MUST (schema descriptions drive agent guidance), so the guidance is
  materially expanded.
- Principle VI: the budgets are unchanged. Only the enforcement mechanism changes, from wall-clock
  timing to deterministic instruction-count benchmarks.
- Governance: less ceremony; all automated quality gates are kept.
- Judgment call: this could be read as MAJOR, because Principle VI's merge gate is replaced and
  Principle I is reworded. MINOR was chosen because no code depended on the old gate and the
  guarantees that users rely on are unchanged.

Modified principles:
- I. Determinism (NON-NEGOTIABLE): heuristics allowed in diagnostic hints and fix suggestions only;
  they are excluded from all results; hints must be deterministic.
- II. Schema Is the Single Source of Truth: schema language must support human-readable
  descriptions; agent guidance is generated from them.
- VI. Performance Budget: absolute budgets become targets verified on reference hardware; merge
  gate uses instruction-count regression against main; wall-clock benchmarks are local-only.
- VIII. Minimal Footprint: dependency justification reduced to a one-line reason; ban on
  non-deterministic dependencies kept.

Modified sections:
- Development Workflow & Quality Gates: performance gate and dependency gate updated; the
  Constitution Check is a short checklist, and only deviations need an explanation.
- Governance: amendment is a commit stating change, reason and version bump, with this report
  updated; written proposals removed.

Added sections: none
Removed sections: none

Dependent templates checked (not modified by this command):
- .specify/templates/plan-template.md: ✅ consistent. Its "Constitution Check" gates are filled in
  from this file at plan time, and its "Complexity Tracking" table is already filled only for
  violations.
- .specify/templates/spec-template.md: ✅ consistent; no constitution-specific rules.
- .specify/templates/tasks-template.md: ⚠ conflict (already present in 1.0.0). It says "Tests are
  OPTIONAL - only include them if explicitly requested", while Principle VII requires fixture
  tests for every feature. It also has no task slots for fixture corpora or instruction-count
  benchmarks.

Deferred TODOs:
- The instruction-count regression threshold and the reference hardware are deliberately left to
  the benchmark documentation; they are not set in this constitution.
-->

# plumb Constitution

plumb is a deterministic consistency tool for large markdown knowledge bases edited by AI agents
and humans. This constitution defines the non-negotiable rules every feature, change and review
MUST satisfy.

## Core Principles

### I. Determinism (NON-NEGOTIABLE)

- The core — parsing, validation, graph construction, impact analysis and staleness detection —
  MUST NOT use an LLM, embeddings, fuzzy matching, statistical scoring or any other heuristic to
  produce its results.
- Results means validation outcomes, exit codes, graph edges, impact results and staleness
  results. Heuristics MUST NOT affect any of them.
- Heuristics (for example edit-distance suggestions such as
  `unknown ID "rule-paymnet-terms", did you mean "rule-payment-terms"?`) MAY be used in diagnostic
  hints and fix suggestions. These are advisory output, added only after the result is final.
  This is the same distinction Principle V makes for edge suggestions.
- Diagnostic hints and fix suggestions MUST still be deterministic: the same input produces the
  same hints in the same order.
- The same input MUST always produce byte-identical output. "Input" means the files on disk, the
  schema, the configuration and the command-line arguments; nothing else.
- Output ordering MUST be stable and defined (e.g. sorted by path, then position), never dependent
  on filesystem enumeration order, hash-map iteration order, thread scheduling or locale.
- Any value that varies between runs (current time, environment) MUST enter only through an
  explicit, overridable input so that tests can pin it.

**Rationale**: plumb is a gate that agents and CI trust. A check that can pass on one run and fail
on the next cannot be trusted, debugged or cached. Helpful hints are welcome as long as they
never change the verdict.

### II. Schema Is the Single Source of Truth

- Validation, scaffolding, graph construction and agent guidance MUST all be derived from one
  schema definition.
- No component MAY hardcode a rule, field, document type or edge type that the schema does not
  express. If a rule is needed, the schema language is extended first.
- Changing the schema MUST be sufficient to change behavior in every derived component; there MUST
  NOT be a second place to update.
- The schema language MUST support a human-readable description for every document type, field
  and reference type, explaining when to use it. Agent guidance is generated from these
  descriptions, so derived guidance never needs a second source.

**Rationale**: Duplicated rules drift. When guidance given to agents disagrees with what validation
enforces, the knowledge base degrades in exactly the way plumb exists to prevent.

### III. Fail Loudly

- A malformed, unresolved or ambiguous reference MUST be reported as an error. It MUST NOT be
  silently skipped, dropped from the graph or downgraded to a warning by default.
- Every error MUST identify the file, the location within it, the offending value and the
  violated schema rule.
- Partial results MUST NOT be presented as complete. If any input could not be processed, the
  command's exit status and output MUST say so.

**Rationale**: A missing edge is worse than a failing build. A silently dropped edge makes impact
and staleness analysis wrong without anyone knowing.

### IV. Machine-First Interface

- Every command MUST support JSON output.
- JSON output MUST carry an explicit format version. Within a major format version, changes MUST
  be additive only; removing or changing the meaning of a field requires a new major version.
- Exit codes MUST be documented and stable, so hooks can act on them without parsing text.
- Human-readable output is a rendering of the same result, never a source of information that the
  JSON lacks.

**Rationale**: The primary consumers are AI agents, git hooks and CI pipelines. They need a
contract, not prose.

### V. Explicit Over Inferred

- An edge exists only where an author declared it in a form the schema defines.
- plumb MUST NOT infer relationships from prose, headings, similar names, co-location or any other
  implicit signal.
- Features that would suggest candidate edges, if ever added, MUST live outside the deterministic
  core and MUST NOT affect validation, graph or impact results.

**Rationale**: Inferred edges are guesses. Guesses make the graph non-reproducible and blur
responsibility for what the knowledge base actually asserts.

### VI. Performance Budget

- Targets: full validation and graph build of a 2,000-file knowledge base completes in under
  2 seconds on a laptop, and an incremental check of a single changed file completes in under
  200 ms.
- These targets MUST be verified on reference hardware, and the results MUST be recorded in the
  benchmark documentation.
- The merge gate MUST use deterministic instruction-count benchmarks (for example iai-callgrind)
  and MUST fail on a regression above a defined threshold compared to the main branch. The
  threshold is defined in the benchmark documentation.
- Wall-clock benchmarks MUST remain available for local runs but MUST NOT block merges.

**Rationale**: plumb runs inside agent loops and pre-commit hooks. If it is slow, it gets skipped.
Wall-clock timing on shared CI runners is noisy; a flaky gate would break the spirit of
Principle I.

### VII. Test Against Realistic Corpora

- Every feature MUST be tested against fixture knowledge bases that resemble real use in size,
  structure and messiness.
- Fixture sets MUST include deliberately broken knowledge bases (malformed references, missing
  targets, cycles where disallowed, schema violations) with the expected errors asserted exactly.
- Every bug fix MUST add or extend a fixture that reproduces the bug.
- Golden-output tests MUST cover JSON output so that format changes are caught.

**Rationale**: Unit tests on toy inputs miss the failure modes that matter. The broken corpora
prove that Principle III actually holds.

### VIII. Minimal Footprint

- plumb MUST ship as a single self-contained binary.
- plumb MUST NOT require any runtime service: no daemon, database server, network access or
  external API.
- Every new third-party dependency MUST come with a one-line reason in the PR description or
  commit message.
- Dependencies that introduce non-determinism are prohibited.

**Rationale**: A consistency tool must be trivial to install in any repo, hook or CI job, and must
behave the same everywhere.

## Technical Constraints

- **Distribution**: one static binary per supported platform; no installer-time downloads.
- **Offline operation**: all commands MUST work without network access.
- **State**: any on-disk cache MUST be an optimization only. Deleting it MUST NOT change results,
  and a stale cache MUST be detected and ignored, never trusted.
- **Concurrency**: parallelism is permitted only where it does not affect output content or order
  (see Principle I).
- **Output contract**: JSON format versions and exit codes are documented alongside the schema
  language and versioned independently of the binary.

## Development Workflow & Quality Gates

A change MUST NOT merge unless all of the following hold:

1. **Determinism gate**: the test suite runs the core twice on each fixture corpus (including with
   varied file enumeration order) and asserts byte-identical output.
2. **Fixture gate**: new or changed behavior is covered by fixture corpora, including at least one
   broken corpus asserting the expected errors.
3. **Contract gate**: JSON golden outputs pass, or the change bumps the output format version
   according to Principle IV.
4. **Performance gate**: instruction-count benchmarks show no regression above the defined
   threshold compared to the main branch (Principle VI).
5. **Schema gate**: reviewers confirm no rule was hardcoded outside the schema (Principle II).
6. **Dependency gate**: any added dependency has a one-line reason in the PR description or commit
   message (Principle VIII).

Reviews MUST explicitly check compliance with each Core Principle the change touches.

Each feature plan contains a Constitution Check as a short checklist of the Core Principles. Only
deviations need an explanation, recorded in the plan's complexity tracking with the reason and the
simpler alternative that was rejected.

## Governance

- This constitution supersedes all other project practices, guidelines and conventions. Where a
  spec, plan or task conflicts with it, the constitution wins until amended.
- **Amendments**: an amendment is a commit to `.specify/memory/constitution.md` whose message
  states the change, the reason and the version bump, and which updates the Sync Impact Report.
- **Versioning** follows semantic versioning:
  - MAJOR: a principle is removed or redefined in a backward-incompatible way.
  - MINOR: a principle or section is added, or guidance is materially expanded.
  - PATCH: clarifications, wording and typo fixes with no semantic change.
- **Compliance review**: the Constitution Check checklist is completed before design and again
  after design. Every pull request review MUST verify the quality gates above.

**Version**: 1.1.0 | **Ratified**: 2026-11-26 | **Last Amended**: 2026-11-26
