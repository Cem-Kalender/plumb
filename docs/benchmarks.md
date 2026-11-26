# Benchmarks

Principle VI: the absolute budgets are targets verified on reference hardware and recorded
here; the merge gate uses instruction counts (gungraun, Linux; added in T115/T116 together with
the regression threshold, proposed at 3%).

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
