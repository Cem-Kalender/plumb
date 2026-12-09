//! Instruction-count benchmark of `plumb sections` outside the merge gate (gungraun,
//! Valgrind/Callgrind): the segments are part of the gated `related` cases; the export itself
//! runs nightly at full size on `plumb_fixtures::with_mentions(1, 2000)` and is compared with
//! the previous night's run (3% `ir`; .github/workflows/nightly.yml).

mod common;

use std::hint::black_box;

use common::{corpus, serial};
use gungraun::prelude::*;
use plumb_core::Corpus;

#[library_benchmark]
#[bench::files_2000(serial(|| corpus(2000)))]
fn sections_all(c: Corpus) -> usize {
    black_box(
        plumb_related::sections::sections(black_box(&c), &[])
            .result
            .segments
            .len(),
    )
}

library_benchmark_group!(name = nightly, benchmarks = [sections_all]);

main!(
    config = LibraryBenchmarkConfig::default().tool(gungraun::Callgrind::with_args(["--cache-sim=no"]));
    library_benchmark_groups = nightly
);
