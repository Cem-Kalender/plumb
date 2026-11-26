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
