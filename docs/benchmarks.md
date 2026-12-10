# Benchmarks

Principle VI: the absolute budgets are targets verified on reference hardware and recorded
here; the merge gate uses instruction counts (gungraun, Linux): **3% of total instructions
(`ir`) per benchmark**, against the baseline stored by the last push to `main`. How the gate runs
today and its cases: [The merge gate since 2026-12-09](#the-merge-gate-since-2026-12-09) at the
end of this file (the sections in between are a dated record).

| Budget | Target |
|--------|--------|
| Full validation and graph build, 2,000 files | < 2 s |
| Single-file check (impact / hook) | < 200 ms |

## Generated corpora are pinned

Benchmarks run on corpora from `crates/plumb-fixtures` (seed 1). The generator uses only the
raw `ChaCha8Rng` output stream (`next_u64` plus a modulo), and `rand` / `rand_chacha` are pinned
to exact versions (`=0.10.4`, `=0.10.0`) in the workspace, so a corpus never changes on a
dependency update. The test `seed_one_is_stable` fails if the seed-1 corpus changes; when that
happens on purpose, benchmark baselines must be re-recorded.

## T027 — no-cache gate (2026-11-26)

Reference machine: Apple M5 Pro, 18 cores, 48 GiB RAM, macOS 26.7.3, rustc 1.100.0, release
profile (thin LTO, `codegen-units = 1`).

Corpus: generated, seed 1, 2,000 files → 7,872 graph nodes, 15,175 edges.

`cargo bench -p plumb-core --bench wallclock` (criterion, 20 samples; median of the estimate):

| Step | Median |
|------|--------|
| (a) parse + graph build of the in-memory corpus | 9.46 ms |
| (b) `plumb.lock` read for the corpus | 9.22 ms |
| (c) single-target reverse lookup (hard refs + containment; regulation article with the most dependents, 81) | 0.003 ms |
| **(a) + (b) + (c)** | **18.7 ms** |

Result: **pass** — far below 200 ms with no cache; no `.plumb/` cache is needed (R10).

### End to end through the CLI

The core numbers exclude the filesystem. Measured separately: the release binary reading the
same corpus from disk (warm page cache) with the hidden `debug-parse` command (discovery, reads,
parse, graph, text output), median of 21 runs:

| Version | Median | Notes |
|---------|--------|-------|
| Sequential file reads | 159.4 ms | Opening 2,000 files dominates (Python's walk + read of the same tree: 111 ms). |
| Parallel file reads (rayon, order-preserving collect) | 64.7 ms | Adopted in `crates/plumb/src/fs.rs`. |

Process start-up alone is 2.4 ms (`plumb --version`). The single-file budget must be re-checked
on the real `impact --changed` path (T088), which adds lock reading and fingerprinting of the
edited file to the same discovery and read cost.

## T027 re-run after the round-2 review rework (2026-11-26)

Same machine and corpus. Changes since the first run: sorted neighbor iteration, ambiguity
detection in the graph build, comment-based marker detection, symlink following and
exclude-based directory pruning in discovery.

| Step | Median |
|------|--------|
| (a) parse + graph build | 12.33 ms |
| (b) `plumb.lock` read | 10.59 ms |
| (c) single-target reverse lookup (81 dependents) | 0.005 ms |
| **(a) + (b) + (c)** | **22.9 ms** — pass |

Release binary end to end (`debug-parse`, warm cache, median of 21 runs):

| Corpus | Median | Min | Max |
|--------|--------|-----|-----|
| 2,000 generated files | 74.6 ms | 66.6 ms | 451.8 ms |
| same + a `.git` directory with 51,000 files, excluded by `**/.*/**` (pruned, never read) | 68.4 ms | 65.0 ms | 156.7 ms |
| same + `.git`, not excluded (walked; no file matches `**/*.md`) | 109.2 ms | 106.0 ms | 113.0 ms |

Following symbolic links costs one `stat` per entry; the corpus-only median moved from 64.7 ms
to 74.6 ms (within run-to-run noise of a few ms plus that cost). Pruning makes an excluded
`.git` free; without the exclusion, walking it adds ~35–40 ms. Occasional single runs above
400 ms are system noise (first run after a build, other load) and do not affect the medians.

## Re-run after review round 4

Same machine, corpora and method as the round-2 re-run; code adds non-regular-file reporting
during discovery.

| Measurement | Result |
|---|---|
| T027 (a) parse + graph, 2000 files | 9.67 ms |
| T027 (b) lock read, 2000 files | 8.94 ms |
| T027 (c) reverse lookup | 0.004 ms |
| **T027 total** | **18.6 ms** (budget 200 ms) |
| Release `debug-parse`, corpus only (median of 21) | 66.9 ms |
| + 51k-file `.git`, pruned by `**/.*/**` | 66.8 ms |
| + 51k-file `.git`, not excluded | 106.2 ms |

No regression against round 2 (22.9 ms T027 total; 74.6 / 68.4 / 109.2 ms end to end).

## T057 — real impact and full validate (2026-11-26)

Same machine and corpus (generated, seed 1, 2,000 files; 7,872 nodes, 15,175 edges). Target:
`reg-vendor-vendor-0021#article-2`, the regulation article with the most propagation
dependents; impact with `--soft` gives 2 changed items, 10 direct, 30 transitive, 0 soft
entries and no cycles. The corpus has no findings.

`cargo bench -p plumb-core --bench wallclock` (criterion, 20 samples; median of the estimate).
Both include parsing and the graph build; impact also runs validation for its findings count:

| Step | Median | Budget |
|------|--------|--------|
| (d) `impact` on one target, in-memory corpus | 19.31 ms | < 200 ms |
| (e) full `validate`, in-memory corpus | 19.38 ms | < 2 s |

Release binary end to end (discovery, reads, output; warm page cache; median of 21 runs):

| Command | Median | Min | Max |
|---------|--------|-----|-----|
| `plumb impact <target> --soft` (text) | 77.2 ms | 72.8 ms | 373.0 ms |
| `plumb impact <target> --soft --format json` | 76.2 ms | 72.1 ms | 78.9 ms |
| `plumb validate` | 73.2 ms | 70.1 ms | 88.2 ms |

Result: **pass** for both budgets. Impact runs the full validation to count findings, which is
why (d) ≈ (e); the BFS itself is the 0.004 ms of T027 (c) order. The single-file budget is
re-checked on `impact --changed` (lock read and fingerprinting) in T088.

## T088 — the real `impact --changed` path (2026-11-26)

Same machine and corpus (generated, seed 1, 2,000 files). The edit appends a paragraph to the
section of `regulations/incident-supplier-0027.md` with the most dependents (the regulation file
whose sections have the most propagation dependents); the committed lock is the generated one.

`cargo bench -p plumb-core --bench wallclock -- t088` (criterion, 20 samples): reading the lock,
parsing the whole corpus (every file is fingerprinted while parsing; no cache), comparing the
edited file's fingerprints with the lock, and computing impact (2 changed items, 8 direct, 31
transitive dependents):

| Step | Median | Budget |
|------|--------|--------|
| (f) `impact --changed`, in-memory corpus | 40.5 ms | < 200 ms |

Release binary end to end (discovery, reads, output; warm page cache; median of 21 runs), after
appending a paragraph to the end of that file:

| Command | Median | Min | Max |
|---------|--------|-----|-----|
| `plumb impact --changed regulations/incident-supplier-0027.md` | 82.3 ms | 76.8 ms | 100.3 ms |
| `plumb hook claude post-edit` (stdin: the Edit's hook JSON) | 80.9 ms | 77.3 ms | 103.6 ms |
| `plumb hook claude stop` (blocks: unresolved dependents) | 82.8 ms | 79.6 ms | 86.6 ms |

Result: **pass** — the single-file budget holds on the real path without a cache, so the R10
decision (no `.plumb/` cache) stands. Fingerprinting every file during the parse (rather than
only the edited one) is included in these numbers.

## T115–T117 — instruction-count gate and current wall-clock results (2026-11-26)

### The merge gate

`crates/plumb-core/benches/instructions.rs` (gungraun 0.20, Valgrind/Callgrind) counts
instructions for: full `validate` and parse + graph of the generated 2,000-file corpus, a
single-file `impact --changed`, `stale`, and cycle detection on the cycle-heavy generated corpus
(`plumb_fixtures::cycle_heavy`: rings of 10 rules linked in groups of three, so each group is
one component of 30 rules with many overlapping cycles) at 1,000 and 2,000 files; the
2,000-file count should be about twice the 1,000-file count (SC-015).

- **Threshold: 3% of total instructions (`ir`) per benchmark.** The CI job `bench-gate` in
  `.github/workflows/ci.yml` benchmarks the merge base (`--save-baseline=base`) and the pull
  request (`--baseline=base --callgrind-limits='ir=3%'`) in the same job on the same runner;
  gungraun exits non-zero on a regression above the limit. Changing the threshold is a change
  to this file and to `THRESHOLD` in the workflow, reviewed like any other.
- **Not executed locally.** The reference machine (Apple M5 Pro, macOS arm64) has no Valgrind,
  so the instruction counts have not been measured yet, and it has not been checked that the
  threshold is met on the main branch. `cargo bench --no-run` confirms the benchmarks build.
  The first run of the CI job on Linux records the first numbers; the task's "threshold met on
  main" check (T117) is open until then.

### Current wall-clock results

Reference machine: Apple M5 Pro, 18 cores, 48 GiB RAM, macOS 26.7.3, rustc 1.100.0, release
profile (thin LTO, `codegen-units = 1`). Generated corpus, seed 1, 2,000 files → 7,872 nodes,
15,175 edges. `cargo bench -p plumb-core --bench wallclock` (criterion, 20 samples, median):

| Benchmark | Median | Budget |
|-----------|--------|--------|
| (a) parse + graph build | 13.26 ms | — |
| (b) `plumb.lock` read | 8.87 ms | — |
| (c) reverse lookup (81 dependents) | 0.004 ms | — |
| (d) `impact` on one target (incl. validation) | 21.53 ms | < 200 ms |
| (e) full `validate` | 21.61 ms | < 2 s |
| (f) `impact --changed` on one edited file | 32.72 ms | < 200 ms |

All budgets hold with a wide margin. End-to-end numbers of the release binary are in the T121
section below.

### End to end (T121 quickstart run)

Release binary on the generated 2,000-file corpus (seed 1) on disk, warm page cache, median of
21 runs:

| Command | Median | Min | Max |
|---------|--------|-----|-----|
| `plumb validate` | 78.6 ms | 75.1 ms | 208.1 ms |
| `plumb impact reg-vendor-vendor-0021#article-2` | 78.4 ms | 75.9 ms | 84.1 ms |
| `plumb stale` | 74.9 ms | 69.1 ms | 82.3 ms |
| `plumb lock --check` | 78.2 ms | 74.8 ms | 82.8 ms |

### Cycle detection is linear (counted work)

`graph::tests::cycle_detection_work_is_linear_on_overlapping_cycles` counts the items cycle
detection touches on the cycle-heavy corpus (10 components at 1,000 files, 20 at 2,000, each 30
rules with overlapping cycles) and requires at most 2.5× the work for 2× the files. Measured:
2,569 → 4,731 items (1.84×). This check runs in `cargo test` on every platform; the instruction
counts above complement it on Linux.

## 002 T095–T097 — snapshot, status, check, passed-on review and MCP (2026-11-27)

Reference machine as above: Apple M5 Pro, macOS 26.7.3, rustc 1.100.0, release profile (thin
LTO, `codegen-units = 1`).

### Scenario

`plumb_fixtures::scenario(1, 2000)` (also `plumb-fixtures generate --seed 1 --files 2000
--scenario --out <dir>`): the generated 2,000-file corpus (seed 1) with `plumb.lock` and
`plumb.snapshot` committed, a paragraph appended to the section of
`regulations/incident-supplier-0027.md` with the most dependents (the T088 edit), and
`plumb.acks` holding one acknowledgement of a direct dependent of that section that has hard
dependents of its own. `plumb stale` then reports 10 pairs, 2 of them passed on, with old texts
from the snapshot; the post-edit hook reports 2 changed items, 8 direct and 31 transitive
dependents and 1 old → new text.

### Snapshot size (FR-019, research R2)

| Corpus | `plumb.snapshot` | Entries | Corpus markdown |
|--------|------------------|---------|-----------------|
| generated, seed 1, 2,000 files | 1,038,826 bytes | 2,547 | 2,623,644 bytes |

Measured on the file `plumb-fixtures generate` writes (the same text `plumb lock` writes) and
printed by the wall-clock benchmark (`T097 snapshot …`). Research R2 estimated ≈1.1 MB.

### Wall clock, in-memory corpus

`cargo bench -p plumb-core --bench wallclock -- t095` (criterion, 20 samples; median of the
estimate). Each includes parsing and the graph build:

| Benchmark | Median | Budget |
|-----------|--------|--------|
| (g) post-edit hook core work: `impact --changed` (with the no-lock fallback) + old → new texts of the edited file from the snapshot | 34.96 ms | < 200 ms |
| (h) `status` (completion check, changed addresses, lock and snapshot regenerated for the "lock current" test) | 38.16 ms | < 2 s |
| (i) `check` (completion check) | 30.94 ms | < 2 s |
| (j) `stale` with passed-on pairs, old → new texts and requirements | 21.75 ms | < 2 s |
| (k) `lock`, writing lock and snapshot (unedited corpus) | 38.94 ms | < 2 s |

The same run re-measured the 001 benchmarks: (a) 13.64 ms, (b) 10.73 ms, (c) 0.004 ms,
(d) 29.94 ms, (e) 22.47 ms, (f) 39.89 ms — all within budget.

### MCP round trip (SC-016)

`cargo bench -p plumb --bench mcp` (criterion, 20 samples) against the scenario written to a
temporary directory; the server is the release-profile `plumb mcp` process:

| Benchmark | Median | Budget |
|-----------|--------|--------|
| (l) `tools/call status` → response on a running server | 175.99 ms | < 2 s |
| (m) cold: process start, `initialize`, `tools/call status`, end of input | 195.00 ms | < 2 s |

Before criterion runs, the benchmark itself checks the median of 5 warm round trips (here
177.0 ms) against the 2 s budget and fails above it; CI runs it in the `bench-gate` job. A
read-only tool runs its command twice (JSON, then text; `crates/plumb/src/mcp/tools.rs`), which
is why a round trip costs about twice the CLI's `status`.

### End to end, release binary

The scenario on disk, warm page cache, 21 runs each (`plumb` from `cargo build --release`):

| Command | Median | Min | Max | Exit |
|---------|--------|-----|-----|------|
| `plumb hook claude post-edit` (stdin: the Edit's hook input for the edited file) | 96.3 ms | 92.8 ms | 480.2 ms | 0 |
| `plumb hook claude stop` (blocks: unresolved dependents) | 90.8 ms | 87.4 ms | 95.9 ms | 0 |
| `plumb status` | 98.6 ms | 95.9 ms | 104.1 ms | 0 |
| `plumb check` | 89.6 ms | 87.7 ms | 94.5 ms | 1 |
| `plumb stale` | 80.9 ms | 77.0 ms | 95.5 ms | 1 |
| `plumb stale --format json` | 80.2 ms | 77.2 ms | 83.6 ms | 1 |
| `plumb lock --check` (unedited corpus, lock and snapshot match) | 83.2 ms | 81.0 ms | 142.2 ms | 0 |
| `plumb mcp`: `initialize`, `tools/call status`, end of input | 194.6 ms | 189.5 ms | 299.9 ms | 0 |

Result: **pass** — the post-edit hook with the snapshot stays under 200 ms (96 ms median; the
single 480 ms run is the first run after the build), `status`, `check` and `stale` far under
2 s, and the MCP round trip under 2 s. No cache is needed (the R10 decision of 001 stands).

### Instruction counts: not measured here

`crates/plumb-core/benches/instructions.rs` gained the gungraun benchmarks
`post_edit_with_snapshot`, `status`, `check`, `stale_passed_on_and_texts` and
`lock_with_snapshot` on the same scenario. The reference machine has no Valgrind, so **no
instruction counts were measured**: `cargo bench --workspace --no-run` only confirms that they
build. Their baselines are recorded by the first `bench-gate` run on Linux CI, which then
compares every pull request against the merge base (threshold 3% `ir`, as above).

## Mentions (003) — T003 early performance check (2026-11-27)

Reference machine as above (Apple M5 Pro, macOS 26.7.3, rustc 1.100.0, release profile). Other
builds ran on the machine at the same time (load average 5–10 on 18 cores); medians below are
from the quietest of several rounds.

### Corpus

`plumb_fixtures::with_mentions(1, 2000)` (also `plumb-fixtures generate --seed 1 --files 2000
--mentions --out <dir>`): the seed-1 generated corpus plus a required `code` field in every
document (`RG-1`, `RL-201`, …), `[mentions] names = ["code"]`, `terms = "uses-term"`, and in 30%
of the sections (own seeded stream) a paragraph naming document IDs, section addresses, codes and
declared terms; some names are in code spans, some repeat a declared reference. 23,269 text
blocks; the full scan finds 2,186 mentions (1,320 address, 452 name, 414 term). `plumb validate`
reports no findings and `plumb lock --check` matches.

### In-memory (criterion, 20 samples, median)

`cargo bench -p plumb-core --bench wallclock -- t003`:

| Benchmark | Median | Target |
|-----------|--------|--------|
| (m) parse + graph build, including text-block extraction | 14.61 ms | — |
| (n) mention index build (addresses, names, terms) | 1.71 ms | — |
| (o) full mention scan (every document) | 41.52 ms | < 150 ms |
| (p) inbound scan with prefilter, items of `rules/access-tax-0331.md` (5 inbound mentions, equal to the full scan's) | 0.57 ms | — |
| (p2) inbound scan with prefilter, items of `definitions/expense-safety-1759.md` (8 inbound; its terms need the lowercase prefilter) | 9.73 ms | — |
| (q) post-edit core work of (g) plus index, outbound scan of the edited file and inbound scan of its changed items (a paragraph appended to the first section of `rules/access-tax-0331.md`) | 39.13 ms | — |

Text-block extraction runs inside the existing markdown pass. Its cost, measured as T027 (a)
parse + graph on the unchanged seed-1 corpus before and after the change, alternating builds:
13.75 → 15.98 ms and 14.66 → 15.06 ms, about 0.4–2 ms.

### End to end, release binary

The corpus on disk, the same edit to `rules/access-tax-0331.md`, stdin the recorded Edit hook
input for that file, warm page cache, 21 runs per round, three alternating rounds:

| Binary | Medians of the rounds |
|--------|-----------------------|
| `plumb hook claude post-edit` (this commit: extraction in the parse, no mention block yet) | 101.0 / 100.1 / 101.3 ms |
| same, with the mention work of (q) added to the hook (index, outbound, inbound; a measurement-only build, not committed) | 103.2 / 102.6 / 100.5 ms |

Result: **pass** — full scan 41.5 ms (stop rule: 150 ms), post-edit hook with the mention work
about 103 ms end to end (stop rule: 120 ms; budget 200 ms). No aho-corasick fallback is needed
(research R2, R13). Under heavy machine load (load average 15) single rounds of both binaries
rose to 180–210 ms medians alike; the difference between them stayed within noise.


## Coverage (003) — T051 (2026-11-27)

FR-018: `plumb coverage` answers in time linear in the graph whatever the size of X, under 2 s on
the 2,000-file corpus. Measured on the development machine (macOS, arm64).

### In-memory (criterion `t051`, 10 samples, median; `plumb_fixtures::generate(1, 2000)`)

| Case | Median |
|------|--------|
| (r) L3 shape with `--covered` (908 regulation sections → 3,597 procedure nodes, downstream, `class:hard`; 56 uncovered): parse, graph, findings count, search, lists | 27.3 ms |
| (s) every node → every node, `class:hard` + `class:soft`, `--covered`, upstream | 32.4 ms |
| (s) the same, downstream | 29.1 ms |

### End to end, release binary

`plumb coverage --from regulation --from-kind section --to procedure --direction downstream
--covered` on the eval's corpus (`generate --seed 2026 --files 2000`, the L3 truth set of 42):
0.12–0.13 s warm (0.57 s on the first, cold run).

The work count (`coverage::tests::coverage_work_is_linear_in_the_graph`, a 500 → 2,000 rule
chain where every X node's traversal spans the rest of the chain) grows 4.7× for 4× the input;
a per-item traversal on the same corpora grows 16.0× and fails the same bound. With `--covered`
the listed witness paths are output (their total length is quadratic on such a chain); the work
besides one step per listed path step stays linear. The instruction-count bench
`coverage_l3_covered` (gungraun) covers the L3 shape with `--covered`.

## Mentions (003) — US1 (mention block in the post-edit hook), 2026-11-27

Same corpus and edit as T003; the machine was under heavy load from other builds (load average
13–22 on 18 cores), so absolute numbers are higher than T003's quiet-machine ones.

In-memory (`cargo bench -p plumb-core --bench wallclock -- t003`, criterion, 20 samples, median):
(m) parse + graph 21.0 ms; (n) index 2.3 ms; (o) full scan **with statuses** (linked/marked rule,
unused markers) 65.8 ms (target < 150 ms); (p) inbound, rule file 3.0 ms; (p2) inbound,
definition file 14.6 ms; (q) post-edit core work including `mentions::post_edit` (unlinked
outbound and inbound mentions, classified) 45.2 ms.

End to end, release binaries, 21 runs per round, alternating with the integration-branch binary
(phases 1–2, no mention block):

| Binary | Medians of the rounds |
|--------|-----------------------|
| `plumb hook claude post-edit`, this story | 130.8 / 138.6 / 147.3 ms (load 22); 115.6 / 117.8 / 115.0 ms (load 13–15) |
| same, integration branch without the mention block | 125.7 / 139.8 / 129.3 ms (load 22); 111.8 / 117.2 / 107.8 ms (load 13–15) |

The mention block adds about 3–5 ms over the same binary without it; under this load both
binaries are near or above the 120 ms stop rule, which T003 measured at about 103 ms on a quiet
machine. Re-measured in the 003 Polish section below (T067).

## 003 Polish — SC-011 on reference hardware (T067), 2026-11-28

Reference machine: Apple M5 Pro, 18 cores, 48 GiB RAM, macOS 26.7.3, release profile (thin LTO,
`codegen-units = 1`). Other work ran on the machine at the same time (load average 3–8 on 18
cores). Corpus: `plumb-fixtures generate --seed 1 --files 2000 --mentions` (the T003 corpus:
2,186 mentions; lock and snapshot committed).

### Post-edit hook end to end, against the integration binary

The Polish change to the inbound prefilter (`fold_lower`: block text and terms' first words
lowercased with `ς` read as `σ`, so `ΝΌΜΟΣ.Α` is found as the full scan finds it) runs on every
post-edit with term mentions. Measured against the integration-branch binary (all stories, before
Polish) under the same load: each edit is a paragraph appended to the end of the file in a fresh
copy of the corpus, stdin the Edit hook input for that file, 21 runs per round, three rounds
alternating the binaries. Both binaries print byte-identical hook output for both edits.

| Edit | Binary | Medians of the rounds | Min | Max |
|------|--------|-----------------------|-----|-----|
| `rules/access-tax-0331.md` (rule) | Polish | 99.9 / 99.9 / 99.3 ms | 95.5 ms | 153.2 ms |
| | integration | 99.9 / 98.7 / 100.4 ms | 96.2 ms | 109.1 ms |
| `definitions/expense-safety-1759.md` (definition; its terms need the lowercase prefilter) | Polish | 115.2 / 114.6 / 116.9 ms | 110.5 ms | 128.6 ms |
| | integration | 114.4 / 115.1 / 114.1 ms | 110.5 ms | 123.1 ms |

Result: **pass** (budget 200 ms); the difference is within run-to-run noise. A first version that
lowercased character by character (no ASCII fast path) measured 117.8–119.2 ms against
114.1–116.0 ms for the definition edit (about 3 ms slower); the committed version lowercases with
`str::to_lowercase` and replaces `ς` only when present. A cache of the lowercased block text was
not added: the hook runs the prefilter once per process, so a cache could not save anything.

### Commands end to end (< 2 s)

Release binary, same corpus with the rule edit applied (so `--touched` and `status` have a touched
file), 21 runs each:

| Command | Median | Min | Max | Exit |
|---------|--------|-----|-----|------|
| `plumb mentions` | 145.2 ms | 140.7 ms | 194.9 ms | 0 |
| `plumb mentions --all` | 144.4 ms | 142.4 ms | 161.5 ms | 0 |
| `plumb mentions --touched` | 142.8 ms | 135.7 ms | 151.5 ms | 0 |
| `plumb coverage --from regulation --from-kind section --to procedure --direction downstream --covered` | 84.0 ms | 81.7 ms | 90.7 ms | 0 |
| `plumb ref-profile` | 79.7 ms | 78.0 ms | 86.1 ms | 0 |
| `plumb impact rule-access-tax-0331` | 93.0 ms | 90.3 ms | 99.6 ms | 0 |
| `plumb impact --soft def-expense-safety-1759` | 102.8 ms | 100.1 ms | 111.8 ms | 0 |
| `plumb requirements rule-access-tax-0331` | 78.0 ms | 73.7 ms | 82.3 ms | 0 |
| `plumb status` | 168.9 ms | 160.6 ms | 203.3 ms | 0 |
| `plumb graph --format json` | 95.9 ms | 91.9 ms | 102.3 ms | 0 |

Result: **pass**, all far below 2 s.

### In-memory (criterion, 20 samples, median)

`cargo bench -p plumb-core --bench wallclock -- 't003|t051'` after the Polish change: (m) parse +
graph 15.18 ms; (n) index 1.70 ms; (o) full scan with statuses 59.93 ms; (p) inbound, rule file
2.37 ms; (p2) inbound, definition file 14.97 ms; (q) post-edit core work with mentions 39.89 ms;
(r) coverage L3 with `--covered` 24.52 ms; (s) every node → every node 28.02 ms upstream,
26.12 ms downstream.

### Instruction counts: not measured here

`crates/plumb-core/benches/instructions.rs` gained `mentions_full` (`mentions --all` core work)
and `post_edit_with_mentions` (the hook's core work with the mention block, for the rule edit and
the definition edit). As before, the reference machine has no Valgrind: `cargo bench --workspace
--no-run` only confirms they build; the first `bench-gate` run on Linux CI records their baselines.

## View (004)

### T004 — layout spike (2026-11-28)

Reference machine: Apple M5 Pro, macOS 26.7.3, rustc 1.100.0, release profile (as T027).

Corpora: `plumb_fixtures::generate(1, 2000)` (2,000 documents, 4 folders, 9,248 document links,
5 folder pairs with links) and `generate(1, 1000)` (1,000 documents, 4 folders, 4,511 links).
The generated corpora put about 500 documents into each folder circle, the dense case the
Barnes–Hut repulsion is for (research R2).

`cargo bench -p plumb-core --bench wallclock -- t004` (criterion, 10 samples; median):

| Step | 1,000 files | 2,000 files | Stop above |
|------|-------------|-------------|------------|
| (t) `view_layout`: layout alone (three phases, 400 + 400 + 500 ticks, and the guarantee) | 143.9 ms | 363.8 ms | 600 ms |
| (u) `view_build`: parse, graph, validation, export, view input, layout | 160.1 ms | 396.5 ms | 1.5 s |

Of the 2,000-file layout, the document phase takes most of the time; split by force (one
instrumented run, not committed): many-body 245 ms, collision 67 ms, links 50 ms.

Result: **pass**, under both stop-and-report limits; no fallback (fewer ticks, θ = 1.2, coarser
grid) is needed. The layout is slower than research R2's estimate (50–150 ms) because about
500 documents share each circle and the many-body cut-off of 160 units covers most of a circle,
so the quadtree is opened deeper than in a spread-out graph.

`view_build` does not yet contain the body trees and the data block (US1/US2); the command end
to end (load from disk, build, page assembly, write) is measured once `plumb view` exists (task
T030) and in T067: `plumb-fixtures generate --seed 1 --files 2000 <dir>`, then the release binary
`plumb view --cwd <dir>` repeated, median of 21 runs.

### T004 re-run with `plumb view` (US1, 2026-11-28)

Same machine and profile. `view_build` is now `view::build` (the view data with labels, groups,
links, not-shown counts, and the layout; the body trees follow in US2):

| Step | 1,000 files | 2,000 files | Stop above |
|------|-------------|-------------|------------|
| (t) `view_layout` | 144.9 ms | 369.0 ms | 600 ms |
| (u) `view_build` | 160.8 ms | 397.8 ms | 1.5 s |
| `plumb view` end to end (release binary: load from disk, build, page assembly, atomic write), median of 21 runs | 177.9 ms | 470.2 ms | 1.5 s (budget 2 s, SC-006) |
| File size (no bodies yet; fonts 227,468 bytes of it) | 706,311 bytes | 1,191,870 bytes | — |

End-to-end commands: `plumb-fixtures generate --seed 1 --files <n> --out <dir>`, then
`plumb --cwd <dir> view --out <file>` 21 times, wall clock per run. Result: **pass**. The
full timing with document text and `--no-text` is task T067 (US7).

### T067 — end to end with document text, `--no-text`, frame times (US7, 2026-11-28)

Same reference machine (Apple M5 Pro, 18 cores, 48 GiB, macOS 26.7.3, rustc 1.100.0, release
profile). The view now carries the body trees (US2) and the page has the picking grid and
viewport culling (research R10).

`plumb view` end to end with the release binary (load from disk, build, page assembly, atomic
write): `plumb --cwd <dir> view --out <file> [--no-text]`, 22 runs, the first dropped, median of
21 (min–max in brackets):

| Corpus | With text | `--no-text` | Budget |
|--------|-----------|-------------|--------|
| `generate --seed 1 --files 1000` | 203.3 ms (196.8–232.9), 1,734,527 bytes | 192.4 ms (183.7–198.8), 726,739 bytes | — |
| `generate --seed 1 --files 2000` | 511.7 ms (493.5–587.9), 3,211,318 bytes | 487.9 ms (470.5–521.9), 1,212,298 bytes | 2 s (SC-006) |

The file sizes include the embedded fonts (227,468 bytes) and the page (41,402 bytes); the rest
is the data block (2,000 files: 2,942,448 bytes with text, 943,428 without). Result: **pass**,
about a quarter of the budget.

`cargo bench -p plumb-core --bench wallclock -- t004` (criterion, 10 samples, median), now with
the body trees in `view_build`:

| Step | 1,000 files | 2,000 files |
|------|-------------|-------------|
| (t) `view_layout` | 137.8 ms | 359.2 ms |
| (u) `view_build` (with body trees) | 156.4 ms | 417.4 ms |

Instruction counts: `crates/plumb-core/benches/instructions.rs` gained `view_2000` (the view
build with layout, body trees and the data block's serialization, in memory). The reference
machine has no Valgrind; `cargo bench --workspace --no-run` only confirms it builds, and the
first `bench-gate` run on Linux CI records its baseline.

Browser frame times (SC-007): `tests/browser/perf.mjs` on the 2,000-file view with
`PLUMB_REFERENCE_HW=1`, headless Chrome 158 on the same machine; the scripted sequence of 40
wheel zoom steps through both levels, 20 drags at the group level, 20 at the document level and
a fly-to; `__plumbView.frames()` (the duration of each redraw, `draw()`), three runs:

| Viewport | Redraws | Max | Median | p95 | Bound (strict) |
|----------|---------|-----|--------|-----|----------------|
| laptop 1280×700, DPR 1 | 368 | 3.8–4.8 ms | 0.3–0.9 ms | 1.5–2.3 ms | 50 ms / 16 ms |
| phone 390×844, DPR 2 | 426 | 4.1–7.9 ms | 0.8–1.0 ms | 2.3–3.2 ms | 50 ms / 16 ms |

Result: **pass**. `frames()` measures the script time of a redraw (the canvas commands); the
rasterization runs afterwards in the browser. A separate one-off check (not committed): one wheel
step per animation frame for 120 frames at both viewports gave a frame interval of 16.7–16.8 ms
throughout (60 frames per second, no dropped frame), with and without the picking grid and
culling. The grid and culling leave the picture unchanged: 54 canvas states (load, zoom steps,
drag, hovers, a selection, zooming out; both viewports; the 2,000-file and invoicing views)
were byte-identical (`toDataURL`) between the renderer before and after the change.

## Onboarding (006)

### T003/T004 — performance spike (2026-11-29)

Reference machine: Apple M5 Pro, 18 cores, macOS 26.7.3, rustc 1.100.0, release profile; other
work ran at the same time (load average 2–4 on 18 cores).

Corpus: `plumb_fixtures::onboarding(1, 2000)` (also `plumb-fixtures generate --seed 1 --files
2000 --onboarding --out <dir>`): 2,000 files with six instruction files, 942 path mentions
(backticked paths and link destinations), `docs/decisions.md` with 10,000 lines and keys
`ADR-1` … `ADR-1999`, two `B` registers (2,069 definitions in all) and 633 citations, 107 003
name mentions. The spike code was `plumb_core::spike006` (prototypes of research R5, R6 and R11,
replaced by the stories; removed in Polish, T067).

`cargo bench -p plumb-core --bench wallclock -- t006` (criterion, 10 samples, median of two
rounds):

| Benchmark | Median | Stop-and-report threshold (research R13) |
|-----------|--------|------------------------------------------|
| (v) full mention scan with paths and keys: 003's scan, every path mention resolved, every key definition and citation | 25.1–26.2 ms | 300 ms |
| (w) post-edit after one row of `docs/decisions.md` changed: the 003 post-edit work of (q) plus the register's outbound path mentions and citations, its inbound path mentions and every citation of its keys | 42.7–43.0 ms | 150 ms |
| (w1) parse of the edited corpus alone | 15.4–16.2 ms | — |
| (w2) the 006 post-edit additions alone | 1.66–1.67 ms | — |
| (x) in-memory apply of 1,500 decisions: one parse, the suggestions, 1,500 reference markers in key order, one validation | 44.3–45.0 ms | 1.5 s |

Result: **all below the thresholds**; the stories proceed (T004).

The first version of the key scan tested every token start against the anchored pattern (a
candidate-end vector per token): (v) 122–140 ms, (w) 136–158 ms (one round above the 150 ms
threshold), (w2) 96 ms. The committed prototype first finds the next position where the
unanchored pattern matches (`regex`'s literal prefilter) and runs the leftmost-longest test only
there; definitions and citations are the same (2,069 and 633). The numbering scan of T054 keeps
this prefilter.

### T056 — the real citation scan replaces the spike prototype (2026-11-29)

Same machine and corpus as T003, one round, other work running (load average 7–11 on 18
cores). (v) and (w) now run the real code: (v) is `mentions::all` (every address, name, path and
`key` mention with its status, every undefined citation: 1,612 mentions, 942 of them path and 563
key mentions, 70 undefined citations); (w) uses `mentions::post_edit_block` (the edited
register's outbound mentions and undefined citations, and the inbound mentions of its changed
items through the prefilter, `key` mentions included). The numbering-scan prototype is removed
from `plumb_core::spike006`; (x) is still the apply prototype (T045 replaces it).

| Benchmark | Median | Threshold |
|-----------|--------|-----------|
| (v) full mention scan with paths and keys | 41.9 ms | 300 ms |
| (w) post-edit after one row of `docs/decisions.md` changed | 56.2 ms | 150 ms |
| (w1) parse of the edited corpus alone | 17.6 ms | — |
| (w2) the post-edit mention block alone | 14.1 ms | — |
| (x) in-memory apply of 1,500 decisions (prototype) | 51.8 ms | 1.5 s |

The scan keeps the prefilter: each text block's key starts come from the numbering's unanchored
pattern (`Matcher::key_starts`), and the inbound scan reads a document only when a numbering
with a definition in a target document applies to it and its pattern matches the block text.

### T066 — entries on the 10,000-line register (US6, 2026-11-29)

Gungraun cases `entries_register_validate`, `entries_register_stale` and
`entries_register_post_edit` (`crates/plumb-core/benches/instructions.rs`): the corpus of
`plumb_fixtures::onboarding(1, 2000)` with `entries = true` for `adr` (1,999 entry nodes in
`docs/decisions.md`), every policy's `scope` section requiring `register-decisions@ADR-12`, locked
with its snapshot, then row `ADR-12` edited. Instruction counts come from the CI gate (Linux).

Wall clock of the release binary on the same corpus written to disk (`plumb-fixtures generate
--seed 1 --files 2000 --onboarding`, schema and policies edited as above), reference machine as
above, mean of 5 runs: `validate` 102 ms (98 ms with `entries` off), `graph` 104 ms, `stale` after
the row edit 92 ms (133 dependents stale against the entry, with the row's texts), `impact
--changed docs/decisions.md` 136 ms, `impact register-decisions@ADR-12` 131 ms, `mentions --all`
128 ms (121 ms with `entries` off), `requirements` of a policy section 89 ms.

### T067 — Polish: bench gate, FR-063 and SC-009 (2026-11-29)

**Bench gate.** The CI gate failed on the US1–US4 merge (9ed7d5c) with, on the seed-1 2,000-file
corpus that uses no 006 feature: `status` +8.51 %, `mentions_full` +6.83 %,
`post_edit_with_mentions definition_2000` +3.56 % (instructions, gungraun, against main). Valgrind
is not available on the reference machine, so the work was measured with the hardware counter
`instructions retired` of `/usr/bin/time -l` (Apple M5 Pro): a release harness runs each bench
body N times after building the same input as the gungraun case, minus a run that only builds the
input, `RAYON_NUM_THREADS=1` (rayon's idle spinning otherwise adds ±2 % noise), N = 8, against
main (the merge base) built the same way. Per iteration:

| Case | main | US6 head before Polish | after Polish |
|------|------|------------------------|--------------|
| `status files_2000` | 2,070 M | 2,192 M (+5.9 %) | 2,019 M (−2.5 %) |
| `mentions_full files_2000` | 2,582 M | 2,722 M (+5.4 %) | 2,559 M (−0.9 %) |
| `post_edit_with_mentions definition_2000` | 1,997 M | 2,068 M (+3.5 %) | 1,969 M (−1.4 %) |

The same method put 9ed7d5c at +3.9 %, +4.8 % and +2.2 %, about half of what Callgrind counted
on Linux; the remaining 006 cost is below main's count on all three. The other gungraun cases
measured the same way (`validate`, `stale`, `check`, `lock_with_snapshot`, `view_2000`,
`ref_profile`, `post_edit_with_mentions rule_2000`) are 0.1–1.6 % below main; parse and graph
alone is +0.7 %. Where the cost was: `Address::doc_id` (a two-character split on every hot path),
the mention scanner building the mentioning item of every text block (now only at a block's first
candidate), name and key machinery run for corpora without names or numberings, `status`
rendering every mention only to count it, `fold_name` and allocations in the name index, and a
second managed-block scan per file for the plumb-owned test.

**New gungraun cases** (`crates/plumb-core/benches/instructions.rs`, SC-009), on
`plumb_fixtures::onboarding(1, 2000)` with lock and snapshot: `onboarding_validate`,
`onboarding_mentions_full` (paths and keys), `onboarding_post_edit` (row `ADR-12` of the register
edited: impact, texts, the mention block) and `onboarding_apply_1500` (`review::apply` of 1,500
accepted keys); with T066's `entries_register_*` they cover path mentions, numbering, apply and
entries. Their counts come from the CI gate.

**Wall clock** (reference machine as above, rustc 1.100.0, release profile, load average 1.5–3.6
on 18 cores). In memory, `cargo bench -p plumb-core --bench wallclock -- t006` (criterion,
10 samples, median): (v) full scan with paths and keys 27.7 ms; (w) post-edit after the row edit
49.0 ms; (w1) parse 15.2 ms; (w2) mention block alone 13.1 ms; (x) `review::apply` of 1,500
accepts (the real apply; the spike prototype is removed) 160.0 ms.

End to end, release binary, on `plumb-fixtures generate --seed 1 --files 2000 --onboarding`
written to disk (warm page cache), median of 11 runs (apply: 7 runs, each on a fresh copy; hook: 21
runs):

| Command | Median | Min | Max | Exit | FR-063 budget |
|---------|--------|-----|-----|------|---------------|
| `plumb validate` | 80.1 ms | 75.0 ms | 107.9 ms | 0 | 2 s |
| `plumb --format json graph` | 89.0 ms | 87.4 ms | 91.6 ms | 0 | 2 s |
| `plumb mentions` | 107.1 ms | 104.2 ms | 115.0 ms | 0 | 2 s |
| `plumb mentions --review` | 105.8 ms | 103.5 ms | 107.5 ms | 0 | — |
| `plumb status` | 127.5 ms | 124.9 ms | 131.4 ms | 0 | — |
| `plumb hook claude post-edit` (row `ADR-12` edited) | 105.4 ms | 102.3 ms | 163.3 ms | 0 | 200 ms |
| `plumb mentions --apply` (1,500 accepts, 730 files written) | 2,485 ms | 2,112 ms | 2,906 ms | 0 | 2 s |

Result: **pass** for validation and graph, `mentions` and the post-edit hook, and for
`mentions --apply` under FR-063 as decided below (2.5 s end to end on macOS including the
operating system's per-file flush). The apply's own work is 160 ms in memory; the rest is writing:
every temporary file is synced before the renames (`File::sync_all`, which is `F_FULLFSYNC` on
macOS, a full drive-cache flush per file: 730 files). Sequential syncs measured 3,410 ms; the
temporary files are now written and synced in parallel (results in target order, the first
failure and the cleanup as before), 2,485 ms. With the sync removed (measurement only, not
committed) the same apply takes 444 ms. Decision (spec 006 FR-063, 2026-11-29): the apply
budget covers plumb's own work, which is 444 ms and within budget; the per-file durable flush is
kept and excluded from the budget, so a bulk apply is as durable as `plumb link`.


## Register precision (007)

### T030 — Polish: new gungraun cases and wall clock (2026-11-30)

**New gungraun cases** (`crates/plumb-core/benches/instructions.rs`, spec 007 FR-034, SC-007),
both on `plumb_fixtures::onboarding(1, 2000)`:

- `register_precision_emphasis`: full validation and graph build with the register
  `docs/decisions.md` rewritten in the benchmark as an emphasis-line register (each row
  `| ADR-n | … | status |` becomes the paragraph `*ADR-n · status*` plus its text; the `## Block`
  headings become level-3 subsections of one anchored `## Log` section) and `adr` declaring
  `forms = ["emphasis-line"]`, `sections = ["register-decisions#log"]` and `entries = true`
  (1,999 emphasis-line entries, no finding).
- `register_precision_path_roots`: the full mentions scan (`mentions::all`) with two path roots,
  `policies` and `procedures`, each holding a nested instruction file; the mentions are the same
  as without roots (942 path mentions), so the case measures step 2 of path resolution for every
  candidate below a root.

Their counts and the 3% `ir` gate on every existing case come from the CI `bench-gate` job
(Linux, Valgrind); Valgrind is not available on the reference machine. For schemas without the
007 keys the added work is a state-machine step per markdown event (the leading emphasis of a
paragraph), a 12-byte field per text block, a form bit test per candidate block and an empty
root list in path resolution.

**Wall clock**, release binary, reference machine as above (Apple M5 Pro, rustc 1.100.0, load
average 3–8), on `plumb-fixtures generate --seed 1 --files 2000 --onboarding` written to disk and
edited as the cases describe (`base`: unchanged; `emphasis`: the emphasis-line register and
schema; `roots`: the two path roots), median of 11 runs (hook: 21):

| Command | base | emphasis | roots | Budget (006/FR-063) |
|---------|------|----------|-------|---------------------|
| `plumb validate` | 84.9 ms | 85.6 ms | — | 2 s |
| `plumb --format json graph` | 101.8 ms | 103.3 ms | — | 2 s |
| `plumb mentions --all` | 114.6 ms | 114.8 ms | 114.4 ms | — |
| `plumb hook claude post-edit` (entry `ADR-12`'s text edited, after `lock`) | — | 118.8 ms | — | 200 ms |

Result: **pass**; the emphasis-line register and the path roots cost no measurable wall-clock
time on this corpus.

## Agent-ready plumb (009)

### T040 — Polish: `plumb init` (2026-12-01)

**New gungraun case** (`crates/plumb-core/benches/instructions.rs`): `draft_build_2000`, the
draft `plumb.toml` of `plumb init` (`draft::build`: groups, fields, `draft` entries, rendering)
from the frontmatter facts of `plumb_fixtures::generate(1, 2000)`, read in the benchmark
argument so reading is not counted. Its count and the 3% `ir` gate come from the CI
`bench-gate` job (Linux, Valgrind); Valgrind is not available on the reference machine. No
existing command does new work: `init`, `adopt` and `skill` are new commands, and the other
commands gain only the `schema.draft` check, a test per `draft` key of `plumb.toml`.

**Wall clock**, release profile, reference machine as above (Apple M5 Pro, rustc 1.100.0, load
average 3–6), on the generated 2,000-file corpus (seed 1) without its `plumb.toml`, lock and
snapshot (5 document types, 9 `draft` entries, a 153 KB draft):

| Case | Median | Target (SC-005) |
|------|--------|-----------------|
| (y) `draft::build` in memory (`crates/plumb-core/benches/wallclock.rs`) | 0.38 ms | — |
| `plumb init`, the whole command: walk with `.gitignore` rules, 2,000 frontmatter reads, draft, write (`crates/plumb/benches/init.rs`) | 42.3 ms | 2 s |

Result: **pass**. The draft's size comes from the `[corpus]` entry that lists the files whose
frontmatter `type` differs from their folder's type (every generated file).

## Resolution fixes (008)

### T031 — Polish: new gungraun cases and wall clock (2026-12-07)

**New gungraun cases** (`crates/plumb-core/benches/instructions.rs`, spec 008 FR-044, research
R7), each the `plumb mentions --all` core work (`mentions::all_suggestions`: every mention,
undefined citation and unresolved path, one scan) on `plumb_fixtures::onboarding(1, 2000)`
changed in the benchmark argument:

- `resolution_paths`: two path roots (`policies`, `procedures`) and ten path-index documents
  (five below the `policies` root, five in `docs/`), each listing 100 paths written from the
  corpus root: 950 name corpus files, 50 (5%) name none. 1,892 path mentions (942 of the base
  corpus), 56 unresolved paths (6 of the base corpus).
- `resolution_binds`: `binds` on all three numberings (`adr` on `type:policy` and
  `procedures/**`, `b-policies` on `type:policy`, `b-procedures` on `procedures/**`), so every key
  token in a policy or procedure takes the region test; the outcome equals the base corpus's (563
  key mentions, 70 undefined citations).
- `resolution_titles_spans` (the US4 review scenario): 200 notes added, each with ten anchored
  sections under the same ten common titles and one anchored title of its own, writing common
  titles in prose and in code spans, a corpus path in a code span and the previous note's own
  title; `names = ["label", { headings = true, case = "ignore" }]` and `code_spans = true`.
  3,773 name mentions, 2,942 path mentions (2,000 from code spans), 523 ambiguous names.

Their counts and the 3% `ir` gate on every existing case come from the CI `bench-gate` job
(Linux, Valgrind); Valgrind is not available on the reference machine. The new cases have no
merge-base baseline, so the gate records them; for schemas without the 008 keys the added work
is an empty root list in path resolution, a `binds` test per numbering without bindings and no
heading names or code-span scan.

**Wall clock**, in memory (`Corpus::parse` + `mentions::all_suggestions`, release profile,
median of 21 runs; Apple M5 Pro, rustc 1.100.0; first run load average 10–15, second run after
the case-`ignore` fix below, load average 14–16):

| Case | First run | After the fix |
|------|-----------|---------------|
| base onboarding corpus | 48.9 ms | 58.0 ms |
| `resolution_paths` | 52.0 ms | 65.6 ms |
| `resolution_binds` | 50.6 ms | 66.6 ms |
| `resolution_titles_spans` | 778.4 ms | 164.9 ms |

The first run's breakdown of `resolution_titles_spans` (median of 7): the 200 notes with
`names = ["label"]`, with or without `code_spans`: 59.6 ms; `{ headings = true }` (exact case):
80.6 ms; `{ headings = true, case = "ignore" }` without the notes: 618 ms, with 100/200/400 notes:
688/730/925 ms. The cost was the case-`ignore` scan (`MentionIndex::best_at`, 006 FR-027): every
character whose lowercase is the first character of a folded name value tried every value with
that first character, also inside a word, and the onboarding corpus's 834 distinct anchored
heading titles fill those buckets.

**The fix** (`crates/plumb-core/src/mentions.rs`, the name boundary rule of docs/mentions.md: a
value whose first character is a letter, digit, `-` or `_` needs a token boundary before it, for
every name source and both cases): right after a token character only values starting with
another character are tried (`folded_inner`), and elsewhere a value starting with a token
character is tried only when its leading token is a prefix of the text's lowercased token
(`folded_tokens`, one ordered lookup per prefix length up to the longest such token); the
candidates are tried in the old bucket order, and `match_folded` no longer allocates. The exact
names already worked this way (looked up by their first token at token starts). The unit test
`folded_name_work_follows_word_starts` pins it: the same 400 words written with 2 or 30
characters cost 9,206 and 11,606 counted steps (before: 70,570 and 641,770). Equivalence: the
release binaries before and after give byte-identical stdout, stderr and exit codes for
`mentions --all` (JSON and text), `mentions`, `status`, `validate` and `impact` of three
documents on 198 corpora (every `tests/fixtures/**` corpus with its `variants/` and `errors/`
schemas, the three benchmark corpora written to disk, the two onboarding corpora below, the US4
review corpora at 250–4,000 files and a case-folding corpus with `K` (Kelvin sign), `İ`, final
`ς`, `ẞ`, `ǅ`, `§ 4`, `-` and `_` titles): 1,381 runs each, 0 differences.

**End to end**, release binary, `plumb-fixtures generate --seed 1 --files 2000 --onboarding` on
disk (`base`) and the same with `names = ["label", { headings = true, case = "ignore" }]` and
`code_spans = true` (`headings`); before and after the fix run alternately, median of 11 (hook:
21), load average 14:

| Command | base | headings before | headings after | Budget (006/FR-063) |
|---------|------|-----------------|----------------|---------------------|
| `plumb validate` | 171.0 ms | 205.6 ms | 214.5 ms | 2 s |
| `plumb status` | 218.5 ms | 997.0 ms | 269.5 ms | — |
| `plumb mentions --all` | 210.6 ms | 859.3 ms | 277.7 ms | — |
| `plumb hook claude post-edit` (a policy edited, after `lock`) | 185.2 ms | 188.5 ms | 169.6 ms | 200 ms |

At load average 8–9 the hook took 143.0 ms (`base`) and 144.9 ms (`headings`, after the fix);
before the fix, 139.3 ms and 219.5 ms at load average 9–15 (first run). The hook times at load
14 are the machine's load: `base` itself takes 185 ms there.

Result: **pass**. Paths and bindings cost no measurable time; with case-`ignore` heading names
the hook costs what `base` costs, and `status` and `mentions --all` cost about a quarter more
than `base` instead of about five times as much.

### Final review — the strict configuration (2026-12-07)

The same `--onboarding` corpus (seed 1, 2,000 files) with every 008 key on (`strict`):
`names = ["label", { headings = true, case = "ignore" }]`, `code_spans = true` and
`unresolved_paths = "finding"` (`validate` then reports 9 findings, among them the base corpus's
unresolved and ambiguous paths, exit 1). Release binary, `base` and `strict` run alternately,
median of 21 runs; Apple M5 Pro; `impact` of `reg-access-approval-0075` (a regulation with five
titled sections; its 56 changed items and dependents are the inbound targets).

**First measurement** (load average 8–10; hook 10–12):

| Command | base | strict | Budget (006/FR-063) |
|---------|------|--------|---------------------|
| `plumb validate` | 131.5 ms | 210.8 ms | 2 s |
| `plumb impact <id>` | 142.0 ms | 296.1 ms | 200 ms |
| `plumb status` | 179.4 ms | 314.0 ms | — |
| `plumb hook claude post-edit` (a policy edited) | 222.0 ms | 350.4 ms | 200 ms |

Per key (`impact`, median of 15): `base` 163.0 ms, heading names (case `ignore`) 257.7 ms, plus
`code_spans` 256.4 ms, plus `unresolved_paths = "finding"` 339.7 ms. Two costs:

1. **Strict validation** (`unresolved_paths = "finding"`, and likewise `undefined` and
   `ambiguous = "finding"` on numberings) built a mention index with every name source per check
   and scanned every document's text for names, to find paths (or keys); with each rule on, up
   to three indexes and three full scans. In process (`crate::validate::validate_parsed`):
   12.2 ms `base`, 27.5 ms `strict`.
2. **Impact's unlinked mentions** (`mentions::unlinked_of`) scan only documents that may name a
   target (research R5 prefilter). A case-`ignore` heading title was looked for by its first
   word only, so a title such as "Vendor change" let every document with "change" through, and
   a title carried by every regulation ("Article 1") was looked for although it never resolves
   to one item: 398 of 2,000 documents scanned, 159.6 ms against 22.3 ms in `base` (in process).

**The fix** (`crates/plumb-core/src/mentions.rs`):

1. `strict_findings`: validation's strict checks share one index and one scan per document, in
   the parts they read (`Parts`): the text part (addresses, keys, names, terms; whole code spans)
   only in documents where a strict numbering applies, the path part only under
   `unresolved_paths = "finding"`. The index carries name sources and terms only when a check
   reads them: a key check (names compete with keys at a position, 006 FR-033) or strict paths
   with `code_spans` (a code span matched as a whole is no unresolved path, FR-033). The unit test
   `strict_path_work_excludes_the_name_scan` pins it: 60 notes with labels and case-`ignore`
   heading titles named all over the text cost exactly the counted work of the same notes
   without name sources (113,760 steps; with the full index and text scan: 9,867,770).
2. `inbound_hits`: a name value counts for the prefilter only if it can name a target from
   another document (`NameCand::may_name`: a section-carried value only through a scope group
   whose single item lies in a target document; the own-section resolution is the mentioning
   document itself, never reported), and a case-`ignore` value is looked for whole, in the
   lowercased text with whitespace runs read as one space (`fold_ws`), as `match_folded`
   compares it. The unit test `inbound_prefilter_keeps_folded_titles` pins the tab, Kelvin sign,
   `İ` and final-sigma cases against the full scan. 88 documents scanned; `mentions_of` 48.9 ms.

**Equivalence**: the release binaries before and after give byte-identical stdout, stderr and
exit codes for `validate`, `lock --check`, `check`, `status`, `mentions` and `impact` of three
documents (JSON and text) and `mentions --all` (JSON) on 634 corpora: every `tests/fixtures/**`
corpus with its `variants/` and `errors/` schemas, each fixture corpus also with three injected
strict schemas (`unresolved_paths = "finding"`; plus `code_spans = true`; plus `undefined` and
`ambiguous = "finding"` on every numbering) and each variant with the last, the case-folding and
US4 review corpora and the four benchmark corpora (`base`, headings, headings with code spans,
`strict`): 9,164 runs each, 0 differences; 35 of the corpora have strict findings. And `impact`
(JSON and text) and `requirements` (JSON) of up to 60 graph nodes each (documents and sections)
on the 53 corpora with name sources or terms: 5,679 runs each, 0 differences.

**After the fix** (load average 7–8 falling from 25; same method):

| Command | base | strict | Budget (006/FR-063) |
|---------|------|--------|---------------------|
| `plumb validate` | 140.8 ms | 152.1 ms | 2 s |
| `plumb impact <id>` | 142.8 ms | 173.3 ms | 200 ms |
| `plumb status` | 180.1 ms | 244.6 ms | — |
| `plumb hook claude post-edit` (a policy edited) | 142.1 ms | 154.4 ms | 200 ms |

Per key (`impact`, median of 15): `base` 157.2 ms, heading names 176.1 ms, plus `code_spans`
184.0 ms, plus `unresolved_paths = "finding"` 187.1 ms. In process, `strict` `impact` costs
93 ms against 49 ms in `base`: the rest is the heading names' index (about 8 ms) and the scan
of the 88 documents that name a target, which is the result. `status` counts every mention of
the corpus, so it scans everything by design.

Result: **pass**. Strict validation costs what `base` costs; `impact` and the post-edit hook
under the strict configuration stay under the 200 ms budget under load, with a margin of about
13–46 ms at load 7–15 (the final review measured `impact` at 189 ms at load 7–11 before the fix).

## Semantic linking (010)

### T029 — Polish: gungraun cases and wall clock (2026-12-08)

**Corpus**: `plumb_fixtures::with_mentions(1, 2000)`, the generated 2,000-file corpus with
`code` fields and mention text (generator seed 1; on disk `plumb-fixtures generate --seed 1
--files 2000 --mentions --out <dir>`): 7,872 sections, all with a usable ID.

**New gungraun cases** (spec FR-063), each with the corpus built in the benchmark argument:

- `crates/plumb-related/benches/instructions.rs` (new; the `bench-gate` job runs it after
  plumb-core's, with the same 3% `ir` threshold):
  - `related_one`: `plumb related rule-access-access-0293` (the first rule in path order),
    default limit (20 entries of 29; 1 excluded as linked);
  - `related_all`: `plumb related --all`, default limit (50 pairs of 27,304);
  - `sections_all`: `plumb sections` of every document (7,872 segments).
- `crates/plumb-core/benches/instructions.rs`: `anchor_2000`, `plumb anchor
  rule-access-access-0293 'Retention window'` planning one marker line, with that unanchored
  heading appended to the rule in the benchmark argument.

Their counts come from the CI `bench-gate` job (Linux, Valgrind); Valgrind is not available on
the reference machine. The merge base has no plumb-related benchmarks and no `anchor_2000`, so
the first run records their baselines (the job's existing rule for a missing benchmark).

**Wall clock**, release binary on the corpus on disk, median of 21 runs (minimum in
parentheses); Apple M5 Pro, 18 cores, rustc 1.100.0, load average 10–11 from parallel builds
(`plumb validate` took 101–121 ms in the same minutes). `anchor` runs on a fresh copy of the rule
each time (the heading appended, unanchored):

| Command | Median | Budget (FR-063) |
|---------|--------|-----------------|
| `plumb anchor rule-access-access-0293 'Retention window'` | 112.0–136.7 ms | 200 ms |
| `plumb related rule-access-access-0293` | 183.3–220.7 ms (195.4 ms) | 200 ms |
| `plumb related --all` | 276.4–324.8 ms | 2 s |
| `plumb sections` | 193.4–233.5 ms | 2 s |
| `plumb --format json sections` | 184.8–222.4 ms | 2 s |

On the seed-7 corpus of docs/semantic-linking.md (`--seed 7 --files 2000 --mentions`), same
load: `related rule-access-asset-0469` 216.6 ms, `related --all` 325.9 ms, `sections` 254.0 ms,
`validate` 121.1 ms. The US3 and US5 reviews measured `related <id>` at 160–170 ms and
`related --all` at 250–270 ms on that corpus at a lower load.

Result: `anchor`, `related --all` and `sections` **pass** with a wide margin. `related <one
subject>` is at the 200 ms budget on this loaded machine: one subject still builds the corpus-wide
index, mention scan and signals (`rank::Context::build`) before ranking, which costs about as much
as `validate` again. Its instruction count is now gated, so it cannot grow unnoticed.

**Remeasured after the PR #10 review** (the `matched_ranges` walk given 008's d39ec92 scan
changes: each character classified once, the document's numberings read once; output
identical to before over the 142 fixture corpora and this corpus, 430 command runs, 0
differences). Same machine, load average 8–9, release binary, 25 interleaved runs each:

| Command | Before | After | Budget (FR-063) |
|---------|--------|-------|-----------------|
| `plumb related rule-access-access-0293` | 177.6 ms (min 171.5) | 177.4 ms (min 170.5) | 200 ms |

Result: `related <one subject>` **passes** (about 23 ms under the budget at this load). The
change saves instructions, not measurable wall-clock time: the walk is a small part of building
the context. The command scales with threads (`RAYON_NUM_THREADS=1`: 452 ms, 4: 205 ms, 18:
180 ms) and takes about twice `plumb validate` (86 ms), so a loaded machine or few cores can
push it over 200 ms. Speeding it up needs a different design (for example reusing the
corpus-wide index across calls), not a local change.

## Follow-ups (011)

### T027 — Polish: gungraun cases and wall clock (2026-12-08)

**New gungraun cases** (`crates/plumb-core/benches/instructions.rs`, spec 011 FR-006, FR-013,
research R8):

- `resolution_paths_hits`: the `resolution_paths` corpus with 25 of its 50 unresolved paths
  (every other one) replaced by suffix hits: the bare file name of a corpus file outside
  `policies/`, `procedures/` and `docs/` that is the only file with that name, which no reading
  from a path-index document reaches (the generated files are two components deep, so the bare
  name is their only proper trailing part). The benchmark argument asserts each is unresolved
  with that file as its `hint`. It counts the hint's trailing-component comparison, which
  `resolution_paths` (all 50 misses: one name lookup each) does not.
- `mentions_run_terms`: `plumb mentions` as a whole run (`mentions::mentions`: parse, index,
  scan, statuses and the common terms) on `plumb_fixtures::with_mentions(1, 2000)`, whose schema
  has `[mentions] terms` (1,832 open mentions; no term is common there, D² ≤ N).

**Instruction counts** (Callgrind `ir`), run as the CI `bench-gate` job runs them: the merge base
(main at ca017e0, 0.1.8) saved as the baseline, then this branch compared with
`--callgrind-limits=ir=3%`, in one Linux container (Debian bookworm, aarch64, rustc 1.100.0,
Valgrind, gungraun-runner 0.20.0) on the reference machine. Result: **0 regressed** of 33
plumb-core and 3 plumb-related cases.

| Case | main | 011 | Change |
|------|-----:|----:|-------:|
| `resolution_paths` (50 misses) | 783,502,646 | 788,996,820 | +0.70% |
| `resolution_paths_hits` (25 hits, 25 misses) | — | 785,257,477 | −0.47% against `resolution_paths` |
| `mentions_full` | 1,295,770,869 | 1,297,627,933 | +0.14% |
| `mentions_run_terms` | — | 1,344,870,789 | new |
| `post_edit_with_mentions` (rule) | 552,833,531 | 554,236,901 | +0.25% |
| `post_edit_with_mentions` (definition) | 788,097,539 | 788,865,368 | +0.10% |
| `onboarding_post_edit` | 772,175,172 | 773,641,138 | +0.19% |
| `related_one` | 509,828,542 | 510,229,090 | +0.08% |
| `related_all` | 560,690,848 | 557,439,685 | −0.58% |
| `sections_all` | 498,868,119 | 494,498,976 | −0.88% |

The largest increase of any case is +0.70% (`resolution_paths`, `resolution_binds`); the largest
decrease −1.08% (`cycle_detection` at 1,000 files). `resolution_paths_hits` costs 0.47% fewer
instructions than the all-miss case on the same build (a hit replaces a hint search by edit distance
with one sorted list walk), within the 3% R8 asks.

**Wall clock**, release binary on `plumb-fixtures generate --seed 1 --files 2000 --mentions` on
disk (locked), the five commands interleaved, median of 21 runs (one warm-up round dropped);
Apple M5 Pro, 18 cores, rustc 1.100.0, load average 3.6–4.2 (1 minute). The hook runs on a copy
with a paragraph appended to `rules/access-tax-0331.md` after the lock (stdin: the Edit's hook
JSON). The same method with the 0.1.8 binary (median of 15, load 3.6–4.9) for comparison:

| Command | 0.1.9 median (min–max) | 0.1.8 median | Budget |
|---------|------------------------|-------------:|--------|
| `plumb related rule-access-access-0293` | 167.0 ms (161.0–176.3) | 165.9 ms | 200 ms |
| `plumb hook claude post-edit` | 140.3 ms (138.0–145.9) | 143.5 ms | 200 ms |
| `plumb related --all` | 321.8 ms (316.6–334.3) | 321.0 ms | 2 s |
| `plumb mentions` | 144.6 ms (140.2–151.4) | 145.2 ms | 2 s |
| `plumb validate` | 80.2 ms (75.9–88.6) | 81.2 ms | 2 s |

Result: **pass**. Every command is within its budget and within run-to-run noise of 0.1.8.

## 0.1.10 gaps (012)

### T048 — Polish: gungraun cases and wall clock (2026-12-09)

**No new gungraun cases.** The cases planned for 012 (`anchor_2000_titles`, `anchor_2000_whole`,
`anchor_2000_hub`, `mentions_full_local_keys`, `paths_other_candidates`, `validate_superseded`)
were dropped with the slim merge gate of 2026-12-09 (below): the gate's `anchor` case runs the
012 anchor code, and the other paths are corpus-class commands with a wide margin, measured here
by wall clock.

**Wall clock.** Release binaries at 2,000 files on disk: 0.1.9 (main at c1d5710, `base`) and
this branch (`head`), alternated in every round (the order reversed every other round). There
were 15 rounds after a dropped warm-up. Each cell gives the median and the minimum in
parentheses. A command that writes runs on a fresh APFS clone each time, and the copy is not
timed. Apple M5 Pro, 18 cores, rustc 1.100.0, load average 7–10 from other work on the machine:
`plumb validate`, 80 ms at load 4 in 011's T027, took 168–171 ms here. Corpora:

- `wm`: `plumb-fixtures generate --seed 1 --files 2000 --mentions` (locked).
- The corpora built for the dropped gungraun cases, written to disk: `titles`, `whole`, `hub`,
  `local_keys`, `other_candidates` and `superseded`.

Arguments:

- `anchor`: `rule-access-access-0293 'Retention window'` on `wm` with the heading appended, and
  `rule-harbour-clearance-2000 'Harbour clearance window'` on the harbour corpora.
- `notlink` and `link`: the first line of `mentions --review`.
- `rename-id`: of that rule.
- `adopt rule 'rules/raw-*.md'`: 50 files without frontmatter.
- `init`: on a copy without `plumb.toml`.
- `notlink --prune`: after one record.
- `mentions --apply`: 200 accepts as `see-also`, including the per-file durable flush, which
  006 FR-063 excludes from the budget.
- The hooks: an edit of `rules/access-tax-0331.md` after the lock.

0.1.9 has no `--dry-run` and rejects `replaces`, so those rows have no `base`.

The four `anchor` cases, measured again on their own with the three variants alternated (15
rounds, load average 7–8):

| Command | \|A\| | base | head | head `--dry-run` | Budget |
|---------|-----:|------|------|------------------|--------|
| `anchor` (`anchor_2000`'s case) | 2 | 175.9 ms (153.5) | 180.6 ms (158.2) | 173.0 ms (157.1) | 200 ms |
| `anchor` (`anchor_2000_titles`'s case) | 200 | 176.7 ms (149.0) | 206.0 ms (189.0) | 193.0 ms (185.6) | 200 ms |
| `anchor` (`anchor_2000_whole`'s case) | 2,000 | 179.6 ms (145.6) | 343.0 ms (321.9) | 328.3 ms (304.1) | 2 s |
| `anchor` (`anchor_2000_hub`'s case) | 2,000 | 178.3 ms (155.3) | 503.0 ms (472.0) | 498.7 ms (453.1) | 2 s |

Every command of FR-062 (15 alternated rounds, load average 9–10):

| Command | Class | base | head | Budget |
|---------|-------|------|------|--------|
| `notlink <from> <to>` | single-file | 173.2 ms (104.4) | 173.1 ms (109.3) | 200 ms |
| `link` | single-file | 177.5 ms (156.1) | 184.7 ms (159.0) | 200 ms |
| `new rule --title …` | single-file | 118.9 ms (103.7) | 120.2 ms (102.8) | 200 ms |
| `impact rule-access-access-0293` | single-file | 169.0 ms (128.9) | 178.9 ms (142.6) | 200 ms |
| `requirements rule-access-access-0293` | single-file | 106.3 ms (98.3) | 106.5 ms (96.4) | 200 ms |
| `impact` of a superseded target (`superseded`, rerun) | single-file | — | 125.8 ms (116.2) | 200 ms |
| `requirements` of a source with `ref.superseded` (`superseded`, rerun) | single-file | — | 100.0 ms (96.0) | 200 ms |
| `related rule-access-access-0293` | single-file | 256.0 ms (210.4) | 311.8 ms (204.8) | 200 ms |
| `hook claude post-edit` | single-file | 205.3 ms (127.5) | 200.1 ms (144.1) | 200 ms |
| `rename-id` | corpus | 277.2 ms (217.7) | 260.1 ms (201.6) | 2 s |
| `adopt` (50 files) | corpus | 286.3 ms (256.4) | 287.8 ms (262.5) | 2 s |
| `plugin` | corpus | 37.2 ms (26.0) | 38.6 ms (26.5) | 2 s |
| `guide` | corpus | 11.1 ms (8.8) | 10.9 ms (9.7) | 2 s |
| `init` | corpus | 77.0 ms (61.9) | 75.6 ms (64.2) | 2 s |
| `notlink --prune` | corpus | 196.0 ms (175.4) | 189.4 ms (166.8) | 2 s |
| `mentions` | corpus | 238.7 ms (173.7) | 243.3 ms (173.8) | 2 s |
| `mentions --all` | corpus | 197.1 ms (170.9) | 194.2 ms (173.9) | 2 s |
| `mentions --review` | corpus | 190.4 ms (161.1) | 200.8 ms (161.8) | 2 s |
| `mentions --apply` (200 accepts, flush included) | corpus | 678.3 ms (620.4) | 703.0 ms (597.6) | 2 s |
| `mentions --all` (`local_keys` corpus) | corpus | 215.8 ms (159.3) | 214.8 ms (150.0) | 2 s |
| `mentions --all` (`other_candidates` corpus) | corpus | 205.6 ms (160.3) | 228.0 ms (156.5) | 2 s |
| `validate` | corpus | 168.0 ms (132.9) | 171.4 ms (142.5) | 2 s |
| `validate` (`superseded` corpus, 500 `replaces` references) | corpus | — | 191.9 ms (165.2) | 2 s |
| `check` | corpus | 215.6 ms (147.6) | 214.3 ms (154.6) | 2 s |
| `status` | corpus | 233.9 ms (188.4) | 241.5 ms (195.7) | 2 s |
| `lock` | corpus | 200.1 ms (156.1) | 222.2 ms (151.0) | 2 s |
| `--format json graph` | corpus | 173.6 ms (130.7) | 179.1 ms (137.3) | 2 s |
| `sections` | corpus | 253.0 ms (208.3) | 260.9 ms (219.2) | 2 s |
| `related --all` | corpus | 367.1 ms (321.2) | 361.7 ms (327.6) | 2 s |
| `hook claude stop` | corpus | 177.3 ms (143.1) | 178.2 ms (148.2) | 2 s |
| `view` | corpus | 711.2 ms (654.8) | 707.5 ms (626.4) | 2 s (004 FR-035) |

A second alternated run of the single-file commands at the same load gave `related <id>` 269.7
ms (190.7) base and 283.9 ms (186.7) head, and the post-edit hook 223.2 ms (126.9) base and 180.2
ms (135.4) head. In fixed order (one command after another, not alternated), `anchor --dry-run`
showed about 50 ms more than `anchor` on this machine; alternated, the two take the same time.
That difference was a position artifact.

Results:

- **Corpus class: pass.** Every corpus command is far within 2 s. The whole-corpus `anchor`
  cases take 343 ms and 503 ms: the report scans every document twice.
- **Single-file class at load 7–10.** Head equals base within noise for every command except
  `anchor` at the 10% bound, which costs the report:
  - `anchor` with |A| = 200: about +30 ms in the median and +40 ms in the minimum (189 ms;
    `--dry-run` 186 ms). The minimum is under 200 ms; the median is at the budget at this load
    (FR-009 estimated about +43 ms, about 180 ms at the bound).
  - `anchor` with a small A: base's time (+5 ms).
  - `related <id>` and the post-edit hook: base's times. They are near or over 200 ms at load
    9–10 in both releases (011 measured them at 167 ms and 140 ms at load 4).
- No new cost appears where the 012 features are not used.

**The gate's `anchor` case (instruction counts).** `anchor files_200` (the `--mentions` corpus at
200 files, |A| = 5: the anchored file and the four documents that mention it) now includes the
mention report. CI (x86-64) on the PR head 644fe04 measured 239,484,936 → 261,697,179 `ir`
(+9.28%), over the 3% limit; every other case was within 3%. The report scanned each document
that the inbound search found a second time. It now reuses those scans and reads the anchored
document's nodes from a range of the graph index (c2a92a5; results unchanged). Measured on arm64
(Docker, Valgrind 3.22, gungraun 0.20, bench builds without LTO and with 16 codegen units, as in
CI):

| `anchor files_200` | `ir` | vs main |
|--------------------|-----:|--------:|
| main c4c161f | 243,730,535 | |
| 012 at 644fe04 | 264,092,516 | +8.35% |
| 012 with c2a92a5 | 259,416,325 | +6.44% |

The remaining +15.7 M, measured by returning early at each step in a scratch build:

- 2.1 M (0.9%) outside the report: 012's other work in `anchor`, mainly validation (run twice)
  and reading `plumb.notlinks`. The other gate cases moved +0.1% to +0.8%.
- 5.4 M: two mention-index builds, before and after the write. The report compares the two
  states, and each needs its own index.
- 6.6 M: the inbound search on both sides. It runs the prefilter over the 200 documents and
  reads the anchored document's nodes (about 1.4 M). It also scans the four documents that
  pass the prefilter, once per side (about 5.2 M).
- 1.5 M: the anchored file scanned on both sides, plus classifying A's occurrences.
- 0.1 M: the diff.

What remains is work that research R2 defines: two index builds and one scan of each document
of A per side. The scanner costs about 400 instructions per byte of text here. So the case
stays above 3% unless the index build or the scanner itself gets faster.

**Accepted by the owner (2026-12-10).** On the CI runner (x86-64, run 48504288325) the case
measured 239,484,936 → 256,252,609 `ir` (+7.00%), over the 3% limit, with every other case
within +0.8%. The owner accepted the increase as the cost of the specified report (wall clock:
`anchor` with a small A about +5 ms, within the 200 ms budget). PR #15 was merged with this one
gate failure; the push to `main` stores the new baseline, against which later pull requests are
compared.

## The merge gate since 2026-12-09

Replaces the gate of T115–T117 and every later "new gungraun case" note above: the old gate
benchmarked the merge base and the pull request in one job (36 cases at 2,000 files, about two
hours) and did not count work on rayon threads (every file's parse, the mention scan, the
`related` index and ranking), because Callgrind counts only the thread whose stack holds the
benchmark function.

- **Cases** (`crates/plumb-core/benches/instructions.rs`, `crates/plumb-related/benches/instructions.rs`):
  the ten essential paths, on corpora of ~200 files (the view 500), seed 1. Instruction counts of
  linear code scale with the corpus, so a regression shows in the same proportion; a new
  super-linear term shows about 10x weaker than at 2,000 files. Only the advisory smoke job runs
  these paths at 2,000 files, and it warns above 4x the budget; this is an accepted risk.
- **Rayon counted**: each argument first makes the global rayon pool one thread, the current
  one (`use_current_thread`), so all work runs on the benchmark's thread.
- **`--cache-sim=no`**: the gate reads `ir` only.
- **Threshold: 3% of total instructions (`ir`) per benchmark.** The CI job `bench` stores the
  counts of every push to `main` (`--save-baseline=main`, cached under the commit) and compares a
  pull request with the counts of its base commit (`--baseline=main --callgrind-limits='ir=3%'`);
  without stored counts it benchmarks the base commit in the same job. The benches are built
  without LTO (`CARGO_PROFILE_BENCH_LTO=false`, 16 codegen units); counts are only compared with
  counts built the same way. A toolchain, Valgrind or runner-image change can move all counts
  once: re-run CI on `main` to store a new baseline (the tools cache is keyed by runner image). Changing the threshold is a change to this file and to `THRESHOLD` in
  `.github/workflows/ci.yml`.
- **Nightly** (`benches/nightly.rs` in both crates; `.github/workflows/nightly.yml`): cycle
  detection, `stale` with passed-on texts, coverage, the reference profile, the 1,500-decision
  apply, the emphasis-line register and `sections`, at 2,000 files, each compared with the
  previous night's counts (3% `ir`). The counts are saved even after a failure, so a regression
  fails one night and then becomes the reference; steps under 3% per night are not flagged.
- **Wall clock is never gated** (Principle VI): the CI job `smoke` runs `validate`, `view`,
  `status`, `impact --changed`, the post-edit hook, `mentions`, `related <id>` and one MCP
  round trip on generated 2,000-file corpora with a non-LTO release build and prints each time,
  with a warning above four times the budget; only an unexpected exit code fails it.

Counts and Valgrind wall time per case (wall: the case's process under Valgrind, setup included;
Docker, Valgrind 3.24.0, gungraun-runner 0.20.0, rustc 1.100.1, bench profile without LTO;
arm64 Linux on an Apple M5 Pro; amd64: the same image under QEMU emulation, so its wall times
say nothing about a CI runner):

| Case | Corpus | Ir (arm64) | Wall (arm64) | Ir (amd64) |
|------|--------|-----------:|-------------:|-----------:|
| `status` | scenario, 200 | 171,255,414 | 3.3 s | 170,344,741 |
| `post_edit_with_mentions` (definition) | `--mentions`, 200 | 169,944,520 | 3.4 s | 165,508,879 |
| `view` | generated, 500 | 1,223,506,523 | 6.4 s | 1,343,243,199 |
| `entries_register_post_edit` | onboarding, 200 (1,000-line register) | 317,554,514 | 4.4 s | 310,574,253 |
| `resolution_strict_scan` | onboarding, 200 + 2 path indexes | 179,225,988 | 3.5 s | 180,140,703 |
| `resolution_titles_spans` | onboarding, 200 + 20 notes | 339,865,147 | 3.3 s | 341,064,071 |
| `anchor` | `--mentions`, 200 | 243,730,535 | 3.3 s | 232,668,995 |
| `mentions_run_terms` | `--mentions`, 200 | 210,211,104 | 2.8 s | 210,183,357 |
| `related_one` | `--mentions`, 200 | 410,626,878 | 3.7 s | 417,571,364 |
| `related_all` | `--mentions`, 200 | 591,176,528 | 3.8 s | 608,299,191 |

All ten together: 38 s of Valgrind on arm64 (the old gate: about 60 minutes per side in CI).
Re-running the same build moved no case by more than 0.003%. For comparison, `related_one`
counted 0.50 G instructions at 2,000 files before (rayon work uncounted) and 0.41 G at 200 files
now. The nightly cases at 2,000 files, arm64: `cycle_detection` 1.06 G (22.5 s),
`stale_passed_on_and_texts` 1.14 G (29.2 s), `coverage_l3_covered` 1.16 G (20.6 s),
`ref_profile` 1.12 G (15.3 s), `onboarding_apply_1500` 4.79 G (46.0 s),
`register_precision_emphasis` 1.31 G (23.8 s), `sections_all` 4.08 G (38.6 s).
