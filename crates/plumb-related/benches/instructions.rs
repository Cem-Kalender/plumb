//! Instruction-count benchmarks of the advisory semantic commands (gungraun, Valgrind/Callgrind;
//! 010 T029, spec FR-063). Like plumb-core's `instructions` bench they are the merge gate: CI
//! compares every pull request with the baseline stored by the last run on `main` and fails on
//! a regression above the threshold in docs/benchmarks.md (3% `ir`). Linux with Valgrind only.
//!
//! The corpus is `plumb_fixtures::with_mentions(1, 200)`, built in the argument after
//! [`common::serial`], so building it is not counted and the work on rayon threads is:
//!
//! - `related_one`: `plumb related <subject>` for the first rule in path order, default limit;
//! - `related_all`: `plumb related --all`, default limit.
//!
//! `sections_all` runs nightly at full size (`benches/nightly.rs`).

mod common;

use std::hint::black_box;

use common::{corpus, serial};
use gungraun::prelude::*;
use plumb_core::Corpus;

const FILES: usize = 200;

/// The corpus and the ID of its first rule in path order.
fn with_subject() -> (Corpus, String) {
    let c = corpus(FILES);
    let path = c
        .files()
        .keys()
        .find(|p| p.as_str().starts_with("rules/"))
        .expect("a rule")
        .clone();
    let id = c
        .parse()
        .documents
        .iter()
        .find(|d| d.path == path)
        .and_then(|d| d.id.as_ref())
        .expect("the rule's ID")
        .as_str()
        .to_string();
    (c, id)
}

#[library_benchmark]
#[bench::files_200(serial(with_subject))]
fn related_one((c, subject): (Corpus, String)) -> usize {
    let r = plumb_related::related(black_box(&c), &subject, None);
    assert!(r.result.refused.is_none(), "{:?}", r.result.refused);
    black_box(r.result.entries.len())
}

#[library_benchmark]
#[bench::files_200(serial(|| corpus(FILES)))]
fn related_all(c: Corpus) -> usize {
    black_box(
        plumb_related::related_all(black_box(&c), None)
            .result
            .pairs
            .len(),
    )
}

library_benchmark_group!(name = related, benchmarks = [related_one, related_all]);

main!(
    config = LibraryBenchmarkConfig::default().tool(gungraun::Callgrind::with_args(["--cache-sim=no"]));
    library_benchmark_groups = related
);
