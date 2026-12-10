//! Instruction-count benchmarks outside the merge gate (gungraun, Valgrind/Callgrind): paths
//! with a large budget headroom or little traffic, at full size (seed 1, 2,000 files). The
//! nightly workflow (.github/workflows/nightly.yml) runs them and compares each run with the
//! previous night's (3% `ir`). Each argument starts with [`common::serial`], so work on rayon
//! threads is counted.
//!
//! - `cycle_detection`: cycle components of `plumb_fixtures::cycle_heavy` (rings of 10 rules
//!   linked in groups of three; SC-015).
//! - `stale_passed_on_and_texts`: `stale` with passed-on pairs and old → new texts on the 002
//!   scenario.
//! - `coverage_l3_covered`: the L3 coverage shape with `--covered` (003 T051).
//! - `ref_profile`: the reference profile with suggestions over every reference type.
//! - `onboarding_apply_1500`: `plumb mentions --apply` in memory of 1,500 accepted decisions on
//!   `plumb_fixtures::onboarding(1, 2000)` (006 T067).
//! - `register_precision_emphasis`: validation of the onboarding corpus with its register
//!   rewritten as an emphasis-line register (007 T030).

mod common;

use std::hint::black_box;

use common::{commit, corpus, serial};
use gungraun::prelude::*;
use plumb_core::Corpus;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;

const FILES: usize = 2000;

#[library_benchmark]
#[bench::files_2000(serial(|| corpus(&plumb_fixtures::cycle_heavy(1, FILES))))]
fn cycle_detection(c: Corpus) -> usize {
    let parsed = black_box(&c).parse();
    black_box(parsed.graph.cycle_components(&c.schema).len())
}

#[library_benchmark]
#[bench::files_2000(serial(|| plumb_fixtures::scenario(1, FILES).corpus()))]
fn stale_passed_on_and_texts(c: Corpus) -> usize {
    black_box(plumb_core::stale::stale(black_box(&c)).result.entries.len())
}

/// The L3 coverage shape with `--covered`: regulation sections downstream to procedures.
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
#[bench::files_2000(serial(|| corpus(&plumb_fixtures::generate(1, FILES))))]
fn coverage_l3_covered(c: Corpus) -> usize {
    let r = plumb_core::coverage::coverage(black_box(&c), &coverage_l3_request());
    black_box(r.result.uncovered_count)
}

/// The generated corpus with its lock and snapshot committed.
fn locked() -> Corpus {
    let g = plumb_fixtures::generate(1, FILES);
    commit(corpus(&g), g)
}

#[library_benchmark]
#[bench::files_2000(serial(locked))]
fn ref_profile(c: Corpus) -> usize {
    let p = plumb_core::profile::ref_profile(
        black_box(&c),
        &plumb_core::profile::ProfileRequest { ref_type: None },
    );
    black_box(p.result.suggestions.len())
}

/// The onboarding corpus with its lock and snapshot committed, and a review file with its first
/// 1,500 suggestion keys accepted as `see-also` (the rest undecided).
fn onboarding_review() -> (Corpus, String) {
    let g = plumb_fixtures::onboarding(1, FILES).generated;
    let c = commit(corpus(&g), g);
    let review = plumb_core::review::review(&c, &[], false);
    let mut text = String::from(plumb_core::review::REVIEW_HEADER);
    text.push('\n');
    for l in review
        .result
        .lines
        .iter()
        .filter(|l| l.kind != "undefined")
        .take(1500)
    {
        let mut v: serde_json::Value = serde_json::from_str(&l.to_line()).expect("review line");
        v["decision"] = "accept".into();
        v["type"] = "see-also".into();
        text.push_str(&v.to_string());
        text.push('\n');
    }
    (c, text)
}

#[library_benchmark]
#[bench::decisions_1500(serial(onboarding_review))]
fn onboarding_apply_1500((c, text): (Corpus, String)) -> usize {
    black_box(
        plumb_core::review::apply(black_box(&c), &text)
            .result
            .accepted,
    )
}

/// The onboarding corpus whose register `docs/decisions.md` is an emphasis-line register: every
/// table row `| ADR-n | decision | status |` becomes the paragraph `*ADR-n · status*` plus the
/// decision on the next line, the `## Block` headings become level-3 subsections of one anchored
/// `## Log` section, and `adr` declares `forms = ["emphasis-line"]`,
/// `sections = ["register-decisions#log"]` and `entries = true`.
fn register_precision_emphasis_corpus() -> Corpus {
    let g = plumb_fixtures::onboarding(1, FILES).generated;
    let schema = g.schema.replacen(
        "registers = [\"register-decisions\"]\n",
        "registers = [\"register-decisions\"]\nforms = [\"emphasis-line\"]\nsections = [\"register-decisions#log\"]\nentries = true\n",
        1,
    );
    assert_ne!(schema, g.schema, "the onboarding schema declares adr");
    let mut c = Corpus::new(parse_schema(&schema).expect("onboarding schema with forms"));
    for (p, t) in &g.files {
        if p != "docs/decisions.md" {
            c.insert_file(RelPath::new(p).expect("generated path"), t);
            continue;
        }
        let mut out = String::with_capacity(t.len());
        let mut first_block = true;
        for line in t.lines() {
            if let Some(rest) = line.strip_prefix("## Block ") {
                if first_block {
                    out.push_str("## Log\n<!-- plumb:anchor log -->\n\n");
                    first_block = false;
                }
                out.push_str("### Block ");
                out.push_str(rest);
                out.push('\n');
            } else if line.starts_with("| Key ") || line.starts_with("|-----") {
            } else if let Some(row) = line.strip_prefix("| ADR-") {
                let cells: Vec<&str> = row.trim_end_matches(" |").split(" | ").collect();
                out.push_str(&format!(
                    "*ADR-{} · {}*\n{}.\n\n",
                    cells[0], cells[2], cells[1]
                ));
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
        assert!(!first_block, "the register has blocks");
        c.insert_file(RelPath::new(p).expect("register path"), &out);
    }
    c
}

#[library_benchmark]
#[bench::files_2000(serial(register_precision_emphasis_corpus))]
fn register_precision_emphasis(c: Corpus) -> usize {
    black_box(
        plumb_core::validate::validate(black_box(&c))
            .result
            .findings
            .len(),
    )
}

library_benchmark_group!(
    name = nightly,
    benchmarks = [
        cycle_detection,
        stale_passed_on_and_texts,
        coverage_l3_covered,
        ref_profile,
        onboarding_apply_1500,
        register_precision_emphasis
    ]
);

main!(
    config = LibraryBenchmarkConfig::default().tool(gungraun::Callgrind::with_args(["--cache-sim=no"]));
    library_benchmark_groups = nightly
);
