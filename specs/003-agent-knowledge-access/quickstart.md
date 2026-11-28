# Quickstart: validating 003 end to end

Prerequisites: a release build of the 003 branch (`cargo build --release`), the fixtures in
`tests/fixtures/`, and for the eval part the eval repository on branch `002-agent-eval`. Expected
outputs are the hand-written goldens; this guide names what to look for.

## 1. Unlinked mentions (US1)

```console
$ cd tests/fixtures/invoicing
$ plumb mentions
```

Expect one unlinked `address` mention: `proc-dunning#step-2` names
`rule-payment-terms#standard-term`, with the link command and the marker
([contracts/cli.md](contracts/cli.md)).

```console
$ plumb impact rule-payment-terms#standard-term
```

For the hook, in a scratch copy of the fixture: edit `rules/payment-terms.md` (e.g. `30 days` →
`45 days` in `#standard-term`) and pipe `tests/fixtures/hooks/stdin/post-edit.json` to
`plumb hook claude post-edit`, with `{CWD}` replaced by the copy, `{FILE_PATH}` by the edited
file and `{TRANSCRIPT}` by `/dev/null`.

Expect the dependents unchanged and the "Named without a declared reference" block naming
`proc-dunning#step-2`; the last line of impact is the declared-only sentence.

Then, in a scratch copy: add `<!-- plumb:mention rule-payment-terms#standard-term -->` inside the
step-2 paragraph and run `plumb mentions --all` (status `marked`); or run `plumb link
proc-dunning#step-2 requires rule-payment-terms#standard-term` (status `linked`). In both cases
`plumb validate`, `plumb check` and `plumb stale` exit codes are those of the unchanged copy, apart
from the staleness the edit itself causes.

Term and name mentions: `tests/fixtures/terms/clean` with the overlay `tests/fixtures/terms/mentions`
copied over it (`[mentions] terms = "uses-term"`), and
`tests/fixtures/mentions-names` (`names = ["code"]`, including an ambiguous code).

## 2. Coverage (US2)

```console
$ cd tests/fixtures/invoicing
$ plumb coverage --from procedure --from-kind section --to regulation
```

Expect exactly `proc-credit-note#step-2`, `proc-dunning#step-3`, `proc-invoice-issuing#step-2`.

```console
$ plumb-fixtures generate --seed 2026 --files 2000 --out <scratch>/large
$ cd <scratch>/large && plumb coverage --from regulation --from-kind section --to procedure --direction downstream --format json
```

Expect `uncovered_count` 42 and the addresses of the eval's L3 truth set
(`tests/fixtures/coverage-l3/truth.json`).

NIST-like slice: `tests/fixtures/nist-slice`:

```console
$ plumb coverage --from control --from-kind file --from-where status=active \
    --to control,enhancement --to-where status=active --via related --direction downstream --max-depth 1
```

Expect the hand-written list in the fixture's `expected/`.

## 3. Reference profile (US3)

```console
$ cd tests/fixtures/nist-slice-wrong-enhances && plumb ref-profile --ref-type enhances
```

Expect `control -> control 2` with both examples. On `tests/fixtures/nist-slice`, copy every
suggested block into `plumb.toml` (scratch copy) and run `plumb validate`: no new finding; copy the
same schema into the wrong-enhances fixture: two `constraint.forbid` findings.

## 4. Wording and guide (US4, US5)

`plumb impact`, `plumb requirements`, `plumb stale` end with the fixed lines of
[contracts/guide.md](contracts/guide.md). The guide goldens are `tests/fixtures/guide/*/expected-SKILL.md`
(and `decision-rules/mcp-SKILL.md` for MCP access); in a scratch copy of a fixture, `plumb guide`
writes `.claude/skills/plumb/SKILL.md` equal to its golden and `plumb guide --check` then passes; it
fails on the guides committed before 003 (`crates/plumb/tests/cli_guide.rs`).

## 5. Determinism, schemas, performance

```console
$ cargo test --workspace                       # includes determinism.rs over all new outputs
$ cargo test -p plumb-core --features json-schema
$ cargo bench -p plumb-core --bench wallclock  # mention scan, post-edit path, coverage, ref-profile
```

Record the numbers in docs/benchmarks.md (< 200 ms hook; < 2 s commands).

## 6. Agent eval re-run ([LEAD], eval repository)

On branch `002-agent-eval`: apply R15's harness changes, run L3 ×2 and cov-* ×3 (scripts blocked),
S1 ×2, Q1 ×2, Q2 ×2 and 3a AU ×3 plus the replay; grade against SC-001–SC-005; write
`evals/agent/results/after-003.md`.
