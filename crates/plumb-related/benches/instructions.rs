//! Instruction-count benchmarks of the advisory semantic commands (gungraun, Valgrind/Callgrind;
//! 010 T029, spec FR-063). Like plumb-core's `instructions` bench they are part of the merge
//! gate: CI runs them on Linux for the merge base and the pull request in one job and fails on a
//! regression above the threshold in docs/benchmarks.md (3% `ir`). They need Valgrind and the
//! `gungraun-runner` binary at the pinned version, so they run on Linux only; elsewhere
//! `cargo bench --no-run` only checks that they build.
//!
//! The corpus is `plumb_fixtures::with_mentions(1, 2000)` (seed 1; also `plumb-fixtures generate
//! --seed 1 --files 2000 --mentions`), built in the benchmark argument so building it is not
//! counted:
//!
//! - `related_one`: `plumb related <subject>` for one rule (`SUBJECT`), default limit;
//! - `related_all`: `plumb related --all`, default limit;
//! - `sections_all`: `plumb sections` of every document.

use std::hint::black_box;

use gungraun::prelude::*;
use plumb_core::Corpus;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;

/// The subject of `related_one`: the first rule of the seed-1 corpus in path order.
const SUBJECT: &str = "rule-access-access-0293";

fn corpus(files: usize) -> Corpus {
    let g = plumb_fixtures::with_mentions(1, files);
    let mut c = Corpus::new(parse_schema(&g.schema).expect("mentions schema"));
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    c
}

#[library_benchmark]
#[bench::files_2000(corpus(2000))]
fn related_one(c: Corpus) -> usize {
    let r = plumb_related::related(black_box(&c), SUBJECT, None);
    assert!(r.result.refused.is_none(), "{:?}", r.result.refused);
    black_box(r.result.entries.len())
}

#[library_benchmark]
#[bench::files_2000(corpus(2000))]
fn related_all(c: Corpus) -> usize {
    black_box(
        plumb_related::related_all(black_box(&c), None)
            .result
            .pairs
            .len(),
    )
}

#[library_benchmark]
#[bench::files_2000(corpus(2000))]
fn sections_all(c: Corpus) -> usize {
    black_box(
        plumb_related::sections::sections(black_box(&c), &[])
            .result
            .segments
            .len(),
    )
}

library_benchmark_group!(
    name = related,
    benchmarks = [related_one, related_all, sections_all]
);

main!(library_benchmark_groups = related);
