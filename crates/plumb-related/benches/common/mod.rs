//! Shared by the `instructions` (merge gate) and `nightly` benchmarks.

use plumb_core::Corpus;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;

/// Runs `setup` after making the global rayon pool one thread, the current one. Callgrind counts
/// only the thread whose stack holds the benchmark function, so work rayon hands to worker
/// threads (the index, the segments, the ranking) is counted only when it runs on this thread.
/// Every benchmark argument starts with it, before anything touches rayon.
pub fn serial<T>(setup: impl FnOnce() -> T) -> T {
    rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .use_current_thread()
        .build_global()
        .expect("rayon is not used before the benchmark argument");
    assert_eq!(rayon::current_thread_index(), Some(0));
    setup()
}

/// `plumb_fixtures::with_mentions(1, files)` in memory (also `plumb-fixtures generate --seed 1
/// --files <files> --mentions`).
pub fn corpus(files: usize) -> Corpus {
    let g = plumb_fixtures::with_mentions(1, files);
    let mut c = Corpus::new(parse_schema(&g.schema).expect("mentions schema"));
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    c
}
