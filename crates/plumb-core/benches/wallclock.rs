//! Wall-clock benchmarks (criterion) for the local performance budgets (Principle VI,
//! research R10). Not a merge gate — instruction counts are (T115/T116).
//!
//! T027 (no cache), on the generated 2,000-file corpus (seed 1):
//! (a) parse + graph build of the in-memory corpus,
//! (b) reading a `plumb.lock` for that corpus,
//! (c) a single-target reverse lookup over hard edges + containment (stand-in for impact),
//!     on the regulation article with the most dependents.
//!
//! T057, same corpus: (d) the real single-target `impact` (parse, graph, validation for the
//! findings count, target resolution, 0-1 BFS, soft referrers, cycles) on that article, with
//! `--soft`; (e) a full `validate`.

use criterion::{Criterion, criterion_group, criterion_main};
use plumb_core::Corpus;
use plumb_core::lockfile::read_lock;
use plumb_core::model::{Address, RelPath};
use plumb_core::schema::parse_schema;

fn corpus_2000() -> (Corpus, String) {
    let g = plumb_fixtures::generate(1, 2000);
    let mut c = Corpus::new(parse_schema(&g.schema).unwrap());
    for (p, content) in &g.files {
        c.insert_file(RelPath::new(p).unwrap(), content);
    }
    (c, g.lock)
}

fn t027(c: &mut Criterion) {
    let (corpus, lock_text) = corpus_2000();
    let parsed = corpus.parse();
    let target: Address = parsed
        .graph
        .addresses()
        .filter(|a| a.doc_id().starts_with("reg-") && !a.is_file())
        .max_by_key(|a| {
            (
                parsed.graph.propagation_dependents(a).len(),
                std::cmp::Reverse((*a).clone()),
            )
        })
        .cloned()
        .unwrap();
    eprintln!(
        "T027 corpus: {} files, {} nodes, {} edges; lookup target {target} ({} dependents)",
        corpus.files().len(),
        parsed.graph.node_count(),
        parsed.graph.edge_count(),
        parsed.graph.propagation_dependents(&target).len()
    );

    let mut group = c.benchmark_group("t027");
    group.sample_size(20);
    group.bench_function("a_parse_and_graph_2000", |b| {
        b.iter(|| std::hint::black_box(corpus.parse()))
    });
    group.bench_function("b_lock_read_2000", |b| {
        b.iter(|| std::hint::black_box(read_lock(&lock_text)))
    });
    group.bench_function("c_reverse_lookup", |b| {
        b.iter(|| std::hint::black_box(parsed.graph.propagation_dependents(&target)))
    });
    group.finish();

    let target = target.to_string();
    let r = plumb_core::impact::impact(
        &corpus,
        &plumb_core::impact::ImpactRequest {
            target: &target,
            soft: true,
        },
    );
    eprintln!(
        "T057 impact {target}: {} changed, {} direct, {} transitive, {} soft, {} cycles; validate: {} findings",
        r.result.changed.len(),
        r.result.direct.len(),
        r.result.transitive.len(),
        r.result.soft.len(),
        r.result.cycles.len(),
        plumb_core::validate::validate(&corpus)
            .result
            .findings
            .len()
    );
    let mut group = c.benchmark_group("t057");
    group.sample_size(20);
    group.bench_function("d_impact_single_target_2000", |b| {
        b.iter(|| {
            std::hint::black_box(plumb_core::impact::impact(
                &corpus,
                &plumb_core::impact::ImpactRequest {
                    target: &target,
                    soft: true,
                },
            ))
        })
    });
    group.bench_function("e_validate_2000", |b| {
        b.iter(|| std::hint::black_box(plumb_core::validate::validate(&corpus)))
    });
    group.finish();
}

criterion_group!(benches, t027);
criterion_main!(benches);
