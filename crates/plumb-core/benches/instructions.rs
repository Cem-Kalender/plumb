//! Instruction-count benchmarks (gungraun, Valgrind/Callgrind; T115, research R10). These are the
//! merge gate: CI runs them on Linux for the merge base and the pull request in one job and
//! fails on a regression above the threshold in docs/benchmarks.md. They need Valgrind and the
//! `gungraun-runner` binary at the version pinned in Cargo.toml, so they run on Linux only;
//! elsewhere `cargo bench --no-run` only checks that they build.
//!
//! Corpora are generated (seed 1) in the benchmark arguments, so building them is not counted.
//! The cycle-heavy corpus at 1,000 and 2,000 files checks that cycle detection grows linearly
//! (SC-015): the 2,000-file count should be about twice the 1,000-file count.
//!
//! 002 (T095, SC-016, research R13): the post-edit hook's core work with the snapshot, `status`,
//! `check`, `stale` with passed-on pairs and old → new texts, and `lock` writing the snapshot,
//! on the 2,000-file scenario of `plumb_fixtures::scenario` (lock, snapshot and one
//! acknowledgement committed; one regulation section edited).
//!
//! 003 (T067, SC-011): `mentions` over the whole corpus and the post-edit hook's core work with
//! the mention block, on `plumb_fixtures::with_mentions(1, 2000)` (a rule edit and a definition
//! edit, whose terms need the lowercase prefilter).
//!
//! 004 (T064, SC-006): `view_2000`, the view build with layout, body trees and the data block, on
//! `plumb_fixtures::generate(1, 2000)`.

use std::hint::black_box;

use gungraun::prelude::*;
use plumb_core::Corpus;
use plumb_core::lockfile::read_lock;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;

fn corpus(g: &plumb_fixtures::Generated) -> Corpus {
    let mut c = Corpus::new(parse_schema(&g.schema).expect("example schema"));
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    c
}

/// The generated corpus with its lock committed.
fn locked(files: usize) -> Corpus {
    let g = plumb_fixtures::generate(1, files);
    let mut c = corpus(&g);
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    c
}

/// The locked corpus with one regulation section edited, and that file's path.
fn edited(files: usize) -> (Corpus, String) {
    let base = locked(files);
    let parsed = base.parse();
    let doc = parsed
        .documents
        .iter()
        .find(|d| d.path.as_str().starts_with("regulations/") && !d.sections.is_empty())
        .expect("a regulation with a section");
    let at = doc.sections[0].range.end;
    let path = doc.path.clone();
    let mut c = base.clone();
    let text = &base.files()[&path];
    c.insert_file(
        path.clone(),
        &format!(
            "{}\nEdited for the benchmark.\n\n{}",
            &text[..at],
            &text[at..]
        ),
    );
    (c, path.to_string())
}

/// 002: the scenario corpus and its edited file.
fn scenario(files: usize) -> (Corpus, String) {
    let s = plumb_fixtures::scenario(1, files);
    (s.corpus(), s.edited)
}

/// 002: the unedited corpus with lock and snapshot committed (`lock` writes both).
fn locked_with_snapshot(files: usize) -> Corpus {
    let g = plumb_fixtures::generate(1, files);
    let mut c = corpus(&g);
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    c.snapshot = Some(g.snapshot);
    c
}

fn cyclic(files: usize) -> Corpus {
    corpus(&plumb_fixtures::cycle_heavy(1, files))
}

#[library_benchmark]
#[bench::files_2000(locked(2000))]
fn validate(c: Corpus) -> usize {
    black_box(
        plumb_core::validate::validate(black_box(&c))
            .result
            .findings
            .len(),
    )
}

#[library_benchmark]
#[bench::files_2000(locked(2000))]
fn parse_and_graph(c: Corpus) -> usize {
    black_box(black_box(&c).parse().graph.edge_count())
}

#[library_benchmark]
#[bench::files_2000(edited(2000))]
fn impact_changed_single_file((c, path): (Corpus, String)) -> usize {
    let r = plumb_core::impact::impact_changed(
        black_box(&c),
        &plumb_core::impact::ChangedRequest {
            target: &path,
            soft: false,
            fallback: false,
        },
    );
    black_box(r.result.direct.len())
}

#[library_benchmark]
#[bench::files_2000(edited(2000).0)]
fn stale(c: Corpus) -> usize {
    black_box(plumb_core::stale::stale(black_box(&c)).result.entries.len())
}

#[library_benchmark]
#[bench::files_1000(cyclic(1000))]
#[bench::files_2000(cyclic(2000))]
fn cycle_detection(c: Corpus) -> usize {
    let parsed = black_box(&c).parse();
    black_box(parsed.graph.cycle_components(&c.schema).len())
}

// The post-edit hook's core work (crates/plumb/src/hook.rs): parse, `impact --changed` with
// the no-lock fallback, and the old → new texts of the edited file from the snapshot.
#[library_benchmark]
#[bench::files_2000(scenario(2000))]
fn post_edit_with_snapshot((c, path): (Corpus, String)) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    let r = plumb_core::impact::impact_changed_parsed(
        c,
        &parsed,
        &plumb_core::impact::ChangedRequest {
            target: &path,
            soft: false,
            fallback: true,
        },
    );
    let changes = plumb_core::text_change::changes_in_file(
        c,
        &parsed,
        &RelPath::new(&path).expect("generated path"),
    );
    black_box(r.result.direct.len() + changes.len())
}

#[library_benchmark]
#[bench::files_2000(scenario(2000).0)]
fn status(c: Corpus) -> usize {
    black_box(
        plumb_core::status::status(black_box(&c))
            .result
            .review
            .len(),
    )
}

#[library_benchmark]
#[bench::files_2000(scenario(2000).0)]
fn check(c: Corpus) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    black_box(
        plumb_core::completion::completion_parsed(c, &parsed)
            .unresolved
            .len(),
    )
}

#[library_benchmark]
#[bench::files_2000(scenario(2000).0)]
fn stale_passed_on_and_texts(c: Corpus) -> usize {
    black_box(plumb_core::stale::stale(black_box(&c)).result.entries.len())
}

#[library_benchmark]
#[bench::files_2000(locked_with_snapshot(2000))]
fn lock_with_snapshot(c: Corpus) -> usize {
    let r = plumb_core::lockfile::lock(black_box(&c));
    black_box(r.snapshot.map_or(0, |s| s.len()))
}

/// 003 T051: the L3 coverage shape with `--covered` on the generated 2,000-file corpus (parse,
/// graph, the multi-source search and the covered list).
fn coverage_l3_request() -> plumb_core::coverage::CoverageRequest {
    use plumb_core::coverage::{CoverageRequest, Direction, NodeKind, Selector};
    CoverageRequest {
        from: Selector {
            doc_types: vec!["regulation".into()],
            kind: NodeKind::Section,
            where_: vec![],
        },
        to: Selector {
            doc_types: vec!["procedure".into()],
            ..Selector::default()
        },
        direction: Direction::Downstream,
        covered: true,
        ..CoverageRequest::default()
    }
}

#[library_benchmark]
#[bench::files_2000(corpus(&plumb_fixtures::generate(1, 2000)))]
fn coverage_l3_covered(c: Corpus) -> usize {
    let r = plumb_core::coverage::coverage(black_box(&c), &coverage_l3_request());
    black_box(r.result.uncovered_count)
}

// 003 US3 (T059, SC-011): the reference profile with suggestions over every reference type.
#[library_benchmark]
#[bench::files_2000(locked(2000))]
fn ref_profile(c: Corpus) -> usize {
    let p = plumb_core::profile::ref_profile(
        black_box(&c),
        &plumb_core::profile::ProfileRequest { ref_type: None },
    );
    black_box(p.result.suggestions.len())
}

/// 003 (T067, SC-011): the `--mentions` corpus (`plumb_fixtures::with_mentions(1, 2000)`) with
/// its lock and snapshot committed.
fn with_mentions(files: usize) -> Corpus {
    let g = plumb_fixtures::with_mentions(1, files);
    let mut c = corpus(&g);
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    c.snapshot = Some(g.snapshot);
    c
}

/// 003: the `--mentions` corpus with a paragraph appended to the first section of `path` (T003's
/// edit: the rule file with the most inbound mentions, or a definition file whose terms need the
/// lowercase prefilter).
fn mentions_edited(files: usize, path: &str) -> (Corpus, String) {
    let base = with_mentions(files);
    let rel = RelPath::new(path).expect("generated path");
    let parsed = base.parse();
    let doc = parsed
        .documents
        .iter()
        .find(|d| d.path == rel)
        .expect("the edited file is in the corpus");
    let at = doc.sections[0].range.end;
    let text = &base.files()[&rel];
    let mut c = base.clone();
    c.insert_file(
        rel.clone(),
        &format!(
            "{}\nEdited for the benchmark.\n\n{}",
            &text[..at],
            &text[at..]
        ),
    );
    (c, path.to_string())
}

// 003 T067: `plumb mentions --all` core work (parse, graph, index, full scan with statuses).
#[library_benchmark]
#[bench::files_2000(with_mentions(2000))]
fn mentions_full(c: Corpus) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    let (m, u) = plumb_core::mentions::all(c, &parsed);
    black_box(m.len() + u.len())
}

// 003 T067: the post-edit hook's core work with the mention block (crates/plumb/src/hook.rs):
// `impact --changed` with the no-lock fallback, the old → new texts, and the outbound and
// inbound unlinked mentions of the innermost changed items.
#[library_benchmark]
#[bench::rule_2000(mentions_edited(2000, "rules/access-tax-0331.md"))]
#[bench::definition_2000(mentions_edited(2000, "definitions/expense-safety-1759.md"))]
fn post_edit_with_mentions((c, path): (Corpus, String)) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    let r = plumb_core::impact::impact_changed_parsed(
        c,
        &parsed,
        &plumb_core::impact::ChangedRequest {
            target: &path,
            soft: false,
            fallback: true,
        },
    );
    let rel = RelPath::new(&path).expect("generated path");
    let changes = plumb_core::text_change::changes_in_file(c, &parsed, &rel);
    let items = plumb_core::mentions::innermost_items(&parsed, &r.result.changed);
    let (outbound, inbound) = plumb_core::mentions::post_edit(c, &parsed, &rel, &items);
    black_box(r.result.direct.len() + changes.len() + outbound.len() + inbound.len())
}

// 004 T064 (SC-006): `plumb view`'s core work on 2,000 files, in memory: the view build (parse,
// graph, validation, export, view data with the body trees, layout) and the data block's
// serialization. The page assembly around it is constant concatenation in the CLI, timed end to
// end with the release binary (docs/benchmarks.md "View (004)").
#[library_benchmark]
#[bench::files_2000(corpus(&plumb_fixtures::generate(1, 2000)))]
fn view_2000(c: Corpus) -> usize {
    let v = plumb_core::view::build(black_box(&c), &plumb_core::view::ViewInput { text: true });
    black_box(plumb_core::view::data::data_block(&v.data).len())
}

library_benchmark_group!(
    name = plumb,
    benchmarks = [
        validate,
        parse_and_graph,
        impact_changed_single_file,
        stale,
        cycle_detection,
        post_edit_with_snapshot,
        status,
        check,
        stale_passed_on_and_texts,
        lock_with_snapshot,
        coverage_l3_covered,
        ref_profile,
        mentions_full,
        post_edit_with_mentions,
        view_2000
    ]
);

main!(library_benchmark_groups = plumb);
