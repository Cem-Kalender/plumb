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

## Run record (T071, 2026-11-29)

Sections 1–5 run with the release build of the branch on scratch copies of
`tests/fixtures/onboarding/` (300 files; a git repository for section 1), one fresh copy for
sections 1–3, one for 4 and one for 5. All expectations held:

1. `validate`: no findings in 300 files (exit 0). `lock`, then `plugin --host all`: not refused, 15
   paths written, the first block write into `AGENTS.md` and `GEMINI.md` listed
   `plumb.lock (refreshed for plumb's first block)` (no `plumb.snapshot` line: its bytes did not
   change, which the contract allows); `AGENTS.md` still starts with its frontmatter.
   `lock --check` match, `stale` nothing, `status` nothing changed. A line edited inside plumb's
   block: `lock --check` still matches (exit 0), `plugin --check` reports one path out of date
   (exit 1). End marker deleted: `validate` reports `managed-block.damaged` (exit 1), `plugin`
   refuses with an input error (exit 5).
2. Path mentions from the instruction files: 49 of the 49 hub links of `expected/hub-links.txt`
   found with their source, target and text (100 %, SC-001); none of the 66 candidates of
   `expected/path-negatives.txt` reported.
3. `mentions --review`: 282 keys, the same keys as `expected/decisions.jsonl`. First `--apply`:
   261 accepted, 21 rejected (exit 0); second: nothing to change, 261 already linked, 21 already
   dismissed (exit 0). `validate` clean, `lock` written; `mentions` lists no unlinked mention and
   none of the 8 keys of `expected/false-suggestions.jsonl` (SC-002). An unrelated sentence edited
   in a section with a rejected `Glossary` mention: still not listed; the word removed: `mentions
   --all` lists the record as unused, `notlink --prune` removes it (1 pruned). The bad review
   files live in `tests/fixtures/review-apply/bad-reviews/` (not under `onboarding/expected/`):
   all 11 refused with exit 1 on the onboarding copy, nothing written.
4. `mentions --format json`: `result.undefined` equals `expected/undefined.json` (13 citations).
   With `undefined = "finding"` on `adr`: `validate` exits 1 with 5 `citation.undefined`
   findings at exactly the 5 `adr` locations.
5. The fixture schema has no `entries = true` and its register ID is `register-decisions`, so the
   run added `entries = true` to `[numberings.adr]` and used
   `plumb link policies-access-invoice-0010#scope requires register-decisions@ADR-12` (the
   fixture has no `policies-retention`). Row `ADR-13` changed: nothing stale. Row `ADR-12`
   changed: exactly `policies-access-invoice-0010#scope` stale against
   `register-decisions@ADR-12`; `requirements` shows only the `ADR-12` row as its text.

Section 6's numbers are in `docs/benchmarks.md` ("T067"); the wall-clock group is `t006`, not
`onboarding`.
