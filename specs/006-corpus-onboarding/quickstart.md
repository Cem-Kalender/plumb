# Quickstart: validating 006 end to end

Prerequisites: the 006 build (`cargo install --path crates/plumb --locked`), the committed
synthetic fixture `tests/fixtures/onboarding/` (research R15) copied to a scratch directory and
initialized as a git repository. Expected outcomes are the hand-written files in
`tests/fixtures/onboarding/expected/`.

## 1. Instruction files in the corpus (US1)

```sh
cd /tmp/onboard && plumb validate              # 0 findings: CLAUDE.md, AGENTS.md carry frontmatter
plumb lock                                      # lock before the first block write
plumb plugin --host all                         # not refused; first write lists <kb>/plumb.lock and <kb>/plumb.snapshot
head -5 AGENTS.md                               # frontmatter unchanged, first
plumb lock --check && plumb stale && plumb status   # match; nothing stale; nothing touched
# edit one line inside plumb's block by hand, then:
plumb lock --check && plumb plugin --host all --check   # lock still matches; plugin --check reports the block mismatch
```

Damaged block: delete the end marker in `AGENTS.md` → `plumb validate` reports
`managed-block.damaged`; `plumb plugin` exits 5 (`managed-block`). Contracts:
[syntax.md](contracts/syntax.md).

## 2. Path mentions (US2)

```sh
plumb mentions CLAUDE.md --format json | jq '[.result.entries[] | select(.kind=="path")] | length'
```

Expected: at least 90% of `expected/hub-links.txt` (SC-001); none from fenced blocks, globs,
`:line` suffixes or outside paths (`expected/path-negatives.txt`).

## 3. Review and apply (US4) with rejections (US3)

```sh
plumb mentions --review > review.jsonl           # compare its keys with expected/decisions.jsonl
plumb mentions --apply expected/decisions.jsonl  # the hand-decided review file; one command
plumb mentions --apply expected/decisions.jsonl  # second run: edits empty
plumb validate && plumb lock
plumb mentions                                  # rejected false suggestions not listed (SC-002)
```

Edit an unrelated sentence in a section with a rejected mention; `plumb mentions` still does not
list it (FR-023). Remove the mentioned word; `plumb mentions --all` lists the record as unused;
`plumb notlink --prune` removes it. Bad review files (`expected/bad-reviews/*.jsonl`) are refused
with nothing written, every bad line listed. Formats: [files.md](contracts/files.md).

## 4. Numberings and undefined citations (US5)

The fixture schema declares `[numberings.adr]` (register `decisions`) and two `B` numberings
scoped to `policies/**` and `procedures/**`.

```sh
plumb mentions --format json | jq '.result.undefined'   # equals expected/undefined.json
```

Set `undefined = "finding"` on `adr` → `plumb validate` exits 1 with `citation.undefined`
findings at exactly those locations. Contract: [schema-toml.md](contracts/schema-toml.md).

## 5. Entries (US6, if built)

```sh
plumb link policies-retention#scope requires decisions@ADR-12 && plumb lock
# change the row ADR-13 in docs/decisions.md
plumb stale                                     # nothing stale
# change the row ADR-12
plumb stale                                     # exactly policies-retention#scope, entry text only
plumb requirements policies-retention#scope     # shows the ADR-12 row, not the register
```

## 6. Budget and A/B

- `cargo bench -p plumb-core --bench wallclock -- onboarding` on the generated 2,000-file
  corpus with `--onboarding` (FR-063); numbers in `docs/benchmarks.md` ("Onboarding (006)").
- Agent A/B ([LEAD], eval repository branch `002-agent-eval`, research R14): results in
  `evals/agent/results/after-006.md`, judged against SC-004 and SC-007.
