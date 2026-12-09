//! Shared by the `instructions` (merge gate) and `nightly` benchmarks.

use plumb_core::Corpus;
use plumb_core::lockfile::read_lock;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;

/// Runs `setup` after making the global rayon pool one thread, the current one. Callgrind counts
/// only the thread whose stack holds the benchmark function, so work rayon hands to worker
/// threads (every file's parse, the mention scan) is counted only when it runs on this thread.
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

/// The in-memory corpus of `g` (nothing committed).
pub fn corpus(g: &plumb_fixtures::Generated) -> Corpus {
    let mut c = Corpus::new(parse_schema(&g.schema).expect("generated schema"));
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    c
}

/// Commits the lock and snapshot of `g` to `c`.
pub fn commit(mut c: Corpus, g: plumb_fixtures::Generated) -> Corpus {
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    c.snapshot = Some(g.snapshot);
    c
}
