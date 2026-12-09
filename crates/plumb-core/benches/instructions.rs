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
//! 006 (T066, SC-009): `entries_register_*`, validation, `stale` and the post-edit hook's core
//! work on the onboarding corpus whose 10,000-line register has `entries = true`.
//!
//! 006 (T067, FR-063, SC-009): `onboarding_*`, validation, the full scan with paths and keys,
//! the post-edit hook's core work after a register row edit, and `mentions --apply` of 1,500
//! decisions, on `plumb_fixtures::onboarding(1, 2000)`.
//!
//! 007 (T030, FR-034, SC-007): `register_precision_emphasis`, full validation and graph build of
//! `plumb_fixtures::onboarding(1, 2000)` with the register's rows rewritten as emphasis-line
//! paragraphs under one declared definition section (`forms = ["emphasis-line"]`, `sections`,
//! `entries = true`); `register_precision_path_roots`, the full mentions scan of the same corpus
//! (unchanged register) with two path roots.
//!
//! 009 (T040): `draft_build_2000`, the draft `plumb.toml` of `plumb init` (`draft::build`) from
//! the frontmatter facts of `plumb_fixtures::generate(1, 2000)`, read in the argument.
//!
//! 008 (T031, FR-044, research R7): `resolution_paths`, the full mentions scan of
//! `plumb_fixtures::onboarding(1, 2000)` with two path roots and ten path-index documents (1,000
//! paths, 5% unresolved); `resolution_binds`, the same scan with `binds` on its three numberings;
//! `resolution_titles_spans`, the same scan plus 200 notes of ten anchored common-title sections
//! each, with heading titles as names and `code_spans = true`.
//!
//! 010 (T029, FR-063): `anchor_2000`, `plumb anchor <id> <heading>` planning one marker line
//! (`edit::anchor::anchor`: parse, heading lookup, name derivation and the check that the new
//! anchor introduces no finding) on `plumb_fixtures::with_mentions(1, 2000)` with one
//! unanchored heading appended to a rule. The semantic commands (`related`, `related --all`,
//! `sections`) are benchmarked in `crates/plumb-related/benches/instructions.rs`.
//!
//! 011 (T027, FR-006, FR-013, research R8): `resolution_paths_hits`, the `resolution_paths`
//! scan with 25 of its 50 unresolved paths replaced by suffix hits (bare file names of corpus
//! files no reading reaches, each the one file with that name; asserted in the argument), so
//! the hint's trailing-component comparison is counted, not only the miss of one name lookup;
//! `mentions_run_terms`, `plumb mentions` as a whole run on `plumb_fixtures::with_mentions(1,
//! 2000)` (`[mentions] terms` on), the common terms included.
//!
//! 012 (T048, FR-009, FR-062, research R12): every bench names its budget class in its comment.
//! `anchor` is single-file (under 200 ms wall clock at 2,000 files) while its report's affected
//! set A holds at most 10% of the documents, and a corpus command (under 2 s) above that; the
//! `anchor_*` arguments assert their |A| once in setup (`AnchorRun::affected`). Single-file:
//! `anchor_2000` (a small A) and `anchor_2000_titles` (A = 200, the bound). Corpus:
//! `anchor_2000_whole` (a numbering's `binds` names the new address, A = the whole corpus),
//! `anchor_2000_hub` (every document mentions the anchored document, A = the whole corpus),
//! `mentions_full_local_keys`, `paths_other_candidates` and `validate_superseded`.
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

/// 006 T066 (SC-009, US6): the onboarding corpus (2,000 files, `docs/decisions.md` with 1,999
/// table rows on 10,000 lines) with `entries = true` for `adr`, every policy's `scope` section
/// requiring `register-decisions@ADR-12`, locked with its snapshot; then the row `ADR-12` edited.
/// Returns the corpus and the register's path.
fn entries_register(files: usize) -> (Corpus, String) {
    let o = plumb_fixtures::onboarding(1, files);
    let g = &o.generated;
    let schema = g.schema.replacen(
        "registers = [\"register-decisions\"]\n",
        "registers = [\"register-decisions\"]\nentries = true\n",
        1,
    );
    let mut c = Corpus::new(parse_schema(&schema).expect("onboarding schema with entries"));
    let marker = "<!-- plumb:anchor scope -->\n";
    for (p, t) in &g.files {
        let t = if p.starts_with("policies/") && t.contains(marker) {
            t.replacen(
                marker,
                &format!("{marker}<!-- plumb:requires register-decisions@ADR-12 -->\n"),
                1,
            )
        } else {
            t.clone()
        };
        c.insert_file(RelPath::new(p).expect("generated path"), &t);
    }
    let lock = plumb_core::lockfile::render(&c);
    let parsed = c.parse();
    c.snapshot = Some(plumb_core::snapshot::render(&plumb_core::snapshot::build(
        &c, &parsed,
    )));
    c.lock = Some(read_lock(&lock).0);
    c.lock_text = Some(lock);
    let path = "docs/decisions.md".to_string();
    let rel = RelPath::new(&path).expect("register path");
    let text = c.files()[&rel].clone();
    let at = text.find("| ADR-12 |").expect("row ADR-12");
    let end = at + text[at..].find('\n').expect("row end");
    let edited = format!(
        "{}| ADR-12 | Edited for the benchmark |{}",
        &text[..at],
        &text[end..]
    );
    c.insert_file(rel, &edited);
    (c, path)
}

// 006 T066: validation (parse, entry nodes and fingerprints, graph) of the corpus with the
// 10,000-line register as entries.
#[library_benchmark]
#[bench::files_2000(entries_register(2000).0)]
fn entries_register_validate(c: Corpus) -> usize {
    black_box(
        plumb_core::validate::validate(black_box(&c))
            .result
            .findings
            .len(),
    )
}

// 006 T066: `stale` after the row edit (every policy stale against the entry, with the row's
// old and new text).
#[library_benchmark]
#[bench::files_2000(entries_register(2000).0)]
fn entries_register_stale(c: Corpus) -> usize {
    black_box(plumb_core::stale::stale(black_box(&c)).result.entries.len())
}

// 006 T066: the post-edit hook's core work for the edited register (changed items against the
// lock, their requirements and the mention block).
#[library_benchmark]
#[bench::files_2000(entries_register(2000))]
fn entries_register_post_edit((c, path): (Corpus, String)) -> usize {
    let c = black_box(&c);
    let r = plumb_core::impact::impact_changed(
        c,
        &plumb_core::impact::ChangedRequest {
            target: &path,
            soft: false,
            fallback: false,
        },
    );
    let parsed = c.parse();
    let rel = RelPath::new(&path).expect("generated path");
    let items = plumb_core::mentions::innermost_items(&parsed, &r.result.changed);
    let (outbound, inbound) = plumb_core::mentions::post_edit(c, &parsed, &rel, &items);
    black_box(r.result.direct.len() + outbound.len() + inbound.len())
}

/// 006 T067 (FR-063, SC-009): the onboarding corpus (`plumb_fixtures::onboarding(1, 2000)`:
/// instruction files, 942 path mentions, the 10,000-line register `docs/decisions.md` and two `B`
/// registers under three numberings) with its lock and snapshot committed.
fn onboarding_locked() -> Corpus {
    let o = plumb_fixtures::onboarding(1, 2000);
    let g = o.generated;
    let mut c = corpus(&g);
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    c.snapshot = Some(g.snapshot);
    c
}

/// 006 T067: the onboarding corpus with row `ADR-12` of the register edited, and its path.
fn onboarding_edited() -> (Corpus, String) {
    let base = onboarding_locked();
    let path = "docs/decisions.md".to_string();
    let rel = RelPath::new(&path).expect("register path");
    let text =
        base.files()[&rel].replacen("| ADR-12 | ", "| ADR-12 | Edited for the benchmark. ", 1);
    let mut c = base.clone();
    c.insert_file(rel, &text);
    (c, path)
}

/// 006 T067: the onboarding corpus and a review file with its first 1,500 suggestion keys
/// accepted as `see-also` (the rest undecided).
fn onboarding_review() -> (Corpus, String) {
    let c = onboarding_locked();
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

// 006 T067: full validation and graph build of the onboarding corpus (numberings, registers).
#[library_benchmark]
#[bench::files_2000(onboarding_locked())]
fn onboarding_validate(c: Corpus) -> usize {
    black_box(
        plumb_core::validate::validate(black_box(&c))
            .result
            .findings
            .len(),
    )
}

// 006 T067: `plumb mentions --all` core work on the onboarding corpus (every address, name,
// path and key mention with its status, every undefined citation).
#[library_benchmark]
#[bench::files_2000(onboarding_locked())]
fn onboarding_mentions_full(c: Corpus) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    let (m, u) = plumb_core::mentions::all(c, &parsed);
    black_box(m.len() + u.len())
}

// 006 T067: the post-edit hook's core work after one register row changed (impact, old → new
// texts, the mention block with paths, keys and undefined citations).
#[library_benchmark]
#[bench::register_row_2000(onboarding_edited())]
fn onboarding_post_edit((c, path): (Corpus, String)) -> usize {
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
    let rel = RelPath::new(&path).expect("register path");
    let changes = plumb_core::text_change::changes_in_file(c, &parsed, &rel);
    let items = plumb_core::mentions::innermost_items(&parsed, &r.result.changed);
    let block = plumb_core::mentions::post_edit_block(c, &parsed, &rel, &items);
    black_box(r.result.direct.len() + changes.len() + block.outbound.len() + block.inbound.len())
}

// 006 T067: `plumb mentions --apply` in memory of 1,500 accepted suggestion keys (parse, the
// checks, the edits in key order, one validation).
#[library_benchmark]
#[bench::decisions_1500(onboarding_review())]
fn onboarding_apply_1500((c, text): (Corpus, String)) -> usize {
    black_box(
        plumb_core::review::apply(black_box(&c), &text)
            .result
            .accepted,
    )
}

/// 007 T030 (FR-034, SC-007): the onboarding corpus whose register `docs/decisions.md` is an
/// emphasis-line register: every table row `| ADR-n | decision | status |` becomes the paragraph
/// `*ADR-n · status*` plus the decision on the next line, the `## Block` headings become level-3
/// subsections of one anchored `## Log` section, and `adr` declares
/// `forms = ["emphasis-line"]`, `sections = ["register-decisions#log"]` and `entries = true`.
fn register_precision_emphasis_corpus() -> Corpus {
    let o = plumb_fixtures::onboarding(1, 2000);
    let g = &o.generated;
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

// 007 T030: full validation and graph build of the emphasis-line register corpus (definitions
// by form and section, emphasis-line entry ranges, entry nodes).
#[library_benchmark]
#[bench::files_2000(register_precision_emphasis_corpus())]
fn register_precision_emphasis(c: Corpus) -> usize {
    black_box(
        plumb_core::validate::validate(black_box(&c))
            .result
            .findings
            .len(),
    )
}

/// 007 T030: the onboarding corpus (lock and snapshot committed) with two path roots,
/// `policies` and `procedures` (both hold a nested instruction file that writes paths).
fn register_precision_path_roots_corpus() -> Corpus {
    let o = plumb_fixtures::onboarding(1, 2000);
    let g = o.generated;
    let schema = g.schema.replacen(
        "names = [\"label\"]\n",
        "names = [\"label\"]\npath_roots = [\n  { dir = \"policies\", description = \"Policies; paths relative to policies.\" },\n  { dir = \"procedures\", description = \"Procedures; paths relative to procedures.\" },\n]\n",
        1,
    );
    assert_ne!(schema, g.schema, "the onboarding schema declares names");
    let mut c = Corpus::new(parse_schema(&schema).expect("onboarding schema with path roots"));
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    c.snapshot = Some(g.snapshot);
    c
}

// 007 T030: `plumb mentions --all` core work with two path roots (path resolution in three
// steps for files below a root).
#[library_benchmark]
#[bench::files_2000(register_precision_path_roots_corpus())]
fn register_precision_path_roots(c: Corpus) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    let (m, u) = plumb_core::mentions::all(c, &parsed);
    black_box(m.len() + u.len())
}

/// 009 T040: the input of `draft::build` for the generated corpus (default `--depth` 2).
fn draft_input(files: usize) -> plumb_core::draft::Input {
    let g = plumb_fixtures::generate(1, files);
    plumb_core::draft::Input {
        files: g
            .files
            .iter()
            .map(|(p, t)| plumb_core::draft::read_facts(p, t).expect("generated frontmatter"))
            .collect(),
        depth: 2,
        ..plumb_core::draft::Input::default()
    }
}

// 009 T040: the draft of `plumb init` (groups, fields, `draft` entries, rendering).
#[library_benchmark]
#[bench::files_2000(draft_input(2000))]
fn draft_build_2000(input: plumb_core::draft::Input) -> usize {
    black_box(plumb_core::draft::build(black_box(&input)).0.len())
}

/// 008 T031 (FR-044, research R7): the onboarding corpus with two path roots, `policies` and
/// `procedures`, and ten path-index documents (five below the `policies` root, five in `docs/`),
/// each listing 100 paths written from the corpus root: 950 name corpus files, 50 (5%) name no
/// file. Each path below a root is tried against the writing file's folder, each root and the
/// corpus root.
fn resolution_paths_corpus() -> Corpus {
    resolution_paths_with(false)
}

/// The `resolution_paths` corpus; with `hits`, 25 of its 50 unresolved paths (every other one)
/// are suffix hits instead (011 T027, research R8): the bare file name of a corpus file outside
/// `policies/`, `procedures/` and `docs/`, which no reading from a path-index document reaches.
fn resolution_paths_with(hits: bool) -> Corpus {
    let o = plumb_fixtures::onboarding(1, 2000);
    let g = o.generated;
    let schema = g.schema.replacen(
        "names = [\"label\"]\n",
        "names = [\"label\"]\npath_roots = [\n  { dir = \"policies\", description = \"Policies; paths relative to policies.\" },\n  { dir = \"procedures\", description = \"Procedures; paths relative to procedures.\" },\n]\n",
        1,
    );
    assert_ne!(schema, g.schema, "the onboarding schema declares names");
    let mut c = Corpus::new(parse_schema(&schema).expect("onboarding schema with path roots"));
    let targets: Vec<&String> = g
        .files
        .keys()
        .filter(|p| p.contains('/') && p.ends_with(".md"))
        .collect();
    assert!(targets.len() >= 950, "enough corpus files to name");
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    // Hit candidates: files no reading from `policies/`, `docs/`, a root or the corpus root
    // reaches by their trailing components alone.
    let far: Vec<&String> = targets
        .iter()
        .copied()
        .filter(|p| {
            !["policies/", "procedures/", "docs/"]
                .iter()
                .any(|r| p.starts_with(r))
        })
        .collect();
    let mut next = 0usize;
    let mut retired = 0usize;
    let mut planted: Vec<(String, String)> = Vec::new();
    for i in 0..10 {
        let (path, id, ty) = if i < 5 {
            (
                format!("policies/path-index-{i}.md"),
                format!("policies-path-index-{i}"),
                "policy",
            )
        } else {
            (
                format!("docs/path-index-{i}.md"),
                format!("register-path-index-{i}"),
                "register",
            )
        };
        let mut text =
            format!("---\nid: {id}\ntype: {ty}\ntitle: Path index {i}\n---\n# Path index {i}\n\n");
        for j in 0..100 {
            if j % 20 == 19 {
                retired += 1;
                if hits && retired.is_multiple_of(2) {
                    let t = far[(retired * 37) % far.len()];
                    // Its bare name (the generated files are two components deep, so the
                    // bare name is the only proper trailing part).
                    let written = t.rsplit('/').next().expect("a file name").to_string();
                    text.push_str(&format!("- `{written}` moved.\n"));
                    planted.push((written, t.clone()));
                } else {
                    text.push_str(&format!("- `rules/retired-{i}-{j:03}.md` was retired.\n"));
                }
            } else {
                let t = targets[(next * 7) % targets.len()];
                next += 1;
                text.push_str(&format!("- `{t}` describes this area.\n"));
            }
        }
        c.insert_file(RelPath::new(&path).expect("index path"), &text);
    }
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    c.snapshot = Some(g.snapshot);
    if hits {
        // Each planted path is unresolved, and its hint is the one file it was taken from.
        assert_eq!(planted.len(), 25);
        let parsed = c.parse();
        let (_, _, unresolved) = plumb_core::mentions::all_suggestions(&c, &parsed);
        for (written, file) in &planted {
            assert!(
                unresolved
                    .iter()
                    .any(|u| &u.text == written && u.hint.as_deref() == Some(file.as_str())),
                "{written} is unresolved with the hint {file}"
            );
        }
    }
    c
}

// 008 T031: `plumb mentions --all` core work with path roots, 1,000 written paths and their 50
// unresolved paths (the review's suggestions, one scan).
#[library_benchmark]
#[bench::files_2000(resolution_paths_corpus())]
fn resolution_paths(c: Corpus) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    let (m, u, p) = plumb_core::mentions::all_suggestions(c, &parsed);
    black_box(m.len() + u.len() + p.len())
}

// 011 T027 (FR-013, research R8): the same work with 25 of the 50 unresolved paths suffix hits
// (one file each), so the hint's trailing-component comparison is counted; its `ir` stays
// within 3% of `resolution_paths`.
#[library_benchmark]
#[bench::files_2000(resolution_paths_with(true))]
fn resolution_paths_hits(c: Corpus) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    let (m, u, p) = plumb_core::mentions::all_suggestions(c, &parsed);
    black_box(m.len() + u.len() + p.len())
}

/// 008 T031: the onboarding corpus with `binds` on all three numberings: `adr` bound to the
/// policies and the procedures (`type:policy`, `procedures/**`), `b-policies` to `type:policy`
/// and `b-procedures` to `procedures/**`, so every key token in a policy or a procedure takes
/// the region test of each binding numbering whose pattern matches it.
fn resolution_binds_corpus() -> Corpus {
    let o = plumb_fixtures::onboarding(1, 2000);
    let g = o.generated;
    let mut schema = g.schema.clone();
    for (registers, binds) in [
        (
            "registers = [\"register-decisions\"]\n",
            "binds = [\"type:policy\", \"procedures/**\"]\n",
        ),
        (
            "registers = [\"register-policy-checks\"]\n",
            "binds = [\"type:policy\"]\n",
        ),
        (
            "registers = [\"register-procedure-checks\"]\n",
            "binds = [\"procedures/**\"]\n",
        ),
    ] {
        let with = schema.replacen(registers, &format!("{registers}{binds}"), 1);
        assert_ne!(with, schema, "the onboarding schema declares {registers}");
        schema = with;
    }
    let mut c = Corpus::new(parse_schema(&schema).expect("onboarding schema with binds"));
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    c.snapshot = Some(g.snapshot);
    c
}

// 008 T031: `plumb mentions --all` core work with key bindings (every key mention and undefined
// citation of the three bound numberings).
#[library_benchmark]
#[bench::files_2000(resolution_binds_corpus())]
fn resolution_binds(c: Corpus) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    let (m, u, p) = plumb_core::mentions::all_suggestions(c, &parsed);
    black_box(m.len() + u.len() + p.len())
}

/// The ten common section titles of every note of [`resolution_titles_spans_corpus`].
const COMMON_TITLES: [&str; 10] = [
    "Overview",
    "Background",
    "Scope",
    "Decision",
    "Status",
    "Consequences",
    "Risks",
    "Open questions",
    "References",
    "Next steps",
];

/// 008 T031 (the US4 review scenario): the onboarding corpus plus 200 notes, each with ten
/// anchored sections under the same common titles and one anchored section with a title of its
/// own; `names` adds `{ headings = true, case = "ignore" }` and `code_spans = true`. Each section
/// writes common titles in prose and in code spans (ambiguous names), a code span holding a
/// corpus path, and the previous note's own title (a name mention).
fn resolution_titles_spans_corpus() -> Corpus {
    let o = plumb_fixtures::onboarding(1, 2000);
    let g = o.generated;
    let schema = g.schema.replacen(
        "names = [\"label\"]\n",
        "names = [\"label\", { headings = true, case = \"ignore\" }]\ncode_spans = true\n",
        1,
    );
    assert_ne!(schema, g.schema, "the onboarding schema declares names");
    let schema = format!(
        "{schema}\n[doc_types.note]\ndescription = \"Working notes.\"\nid_prefix = \"note\"\ndir = \"notes\"\n[doc_types.note.fields.title]\ndescription = \"Short title.\"\nrequired = true\nkind = \"string\"\n"
    );
    let mut c = Corpus::new(parse_schema(&schema).expect("onboarding schema with headings"));
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    for n in 0..200usize {
        let mut text =
            format!("---\nid: note-{n:04}\ntype: note\ntitle: Note {n}\n---\n# Note {n}\n\n");
        for (k, title) in COMMON_TITLES.iter().enumerate() {
            let anchor = title.to_lowercase().replace(' ', "-");
            let other = COMMON_TITLES[(k + 3) % COMMON_TITLES.len()];
            text.push_str(&format!(
                "## {title}\n<!-- plumb:anchor {anchor} -->\n\nThe {other} part is kept short; see `{other}` and `docs/decisions.md` before the {title} review.\n"
            ));
            if n > 0 {
                text.push_str(&format!("The Ledger summary {} still applies.\n", n - 1));
            }
            text.push('\n');
        }
        text.push_str(&format!(
            "## Ledger summary {n}\n<!-- plumb:anchor ledger-summary -->\n\nNumbers of this note.\n"
        ));
        c.insert_file(
            RelPath::new(&format!("notes/note-{n:04}.md")).expect("note path"),
            &text,
        );
    }
    c
}

// 008 T031: `plumb mentions --all` core work with heading titles as names and code spans read
// (ambiguous common titles, name mentions, code spans matched whole).
#[library_benchmark]
#[bench::files_2200(resolution_titles_spans_corpus())]
fn resolution_titles_spans(c: Corpus) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    let (m, u, p) = plumb_core::mentions::all_suggestions(c, &parsed);
    black_box(m.len() + u.len() + p.len() + plumb_core::mentions::ambiguous_names(c, &parsed).len())
}

/// 010 T029: the `with_mentions` corpus with an unanchored `## Retention window` appended to
/// the first rule in path order, and that rule's ID.
fn anchor_input() -> (Corpus, String) {
    let mut c = with_mentions(2000);
    let path = c
        .files()
        .keys()
        .find(|p| p.as_str().starts_with("rules/"))
        .expect("a rule")
        .clone();
    let text = format!(
        "{}\n## Retention window\n\nKept for the benchmark.\n",
        c.files()[&path]
    );
    c.insert_file(path.clone(), &text);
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

// 011 T027 (FR-006, research R8): `plumb mentions` as a whole run (parse, index, the scan, and
// the common terms: each declared term's documents with open mentions counted against √N).
#[library_benchmark]
#[bench::files_2000(with_mentions(2000))]
fn mentions_run_terms(c: Corpus) -> usize {
    let run = plumb_core::mentions::mentions(
        black_box(&c),
        &plumb_core::mentions::MentionsRequest {
            targets: &[],
            touched: false,
            all: false,
        },
    );
    black_box(run.result.entries.len() + run.result.common_terms.len())
}

/// 012 T048: [`anchor_input`] with its affected set asserted (FR-009): |A| = 2, the anchored
/// rule and one other document (a small A).
fn anchor_input_small() -> (Corpus, String) {
    let (c, id) = anchor_input();
    assert_affected(&c, &id, "Retention window", 2);
    (c, id)
}

// 010 T029, 012 T048: single-file class (FR-009: |A| = 2 of 2,000 documents); the report adds
// the two mention-index builds, the inbound scans and the scans of A to the 010 work.
#[library_benchmark]
#[bench::files_2000(anchor_input_small())]
fn anchor_2000((c, id): (Corpus, String)) -> usize {
    let run = plumb_core::edit::anchor::anchor(
        black_box(&c),
        &plumb_core::edit::anchor::AnchorRequest {
            scope: &id,
            heading: "Retention window",
            line: None,
            anchor: None,
            dry_run: false,
        },
    );
    assert!(run.result.created, "{:?}", run.result.refused);
    black_box(run.plan.files.len())
}

/// 012 T048 (FR-009): the anchored document of the `anchor_2000_*` benches, a rule that no
/// generated document names (its ID, code and titles occur nowhere else), with an unanchored
/// `## Harbour clearance window`.
const HARBOUR_ID: &str = "rule-harbour-clearance-2000";
const HARBOUR_TITLE: &str = "Harbour clearance window";

/// `plumb_fixtures::with_mentions(1, 1999)` (lock and snapshot committed) under the schema
/// `schema` makes of it, plus the harbour rule: 2,000 documents. `line` is appended to the first
/// `count` generated files in path order.
fn harbour_corpus(schema: impl FnOnce(&str) -> String, line: &str, count: usize) -> Corpus {
    let g = plumb_fixtures::with_mentions(1, 1999);
    let mut c = Corpus::new(parse_schema(&schema(&g.schema)).expect("harbour schema"));
    assert!(
        g.files.len() >= count,
        "enough files to mention the harbour rule"
    );
    for (k, (p, t)) in g.files.iter().enumerate() {
        let t = if k < count {
            format!("{t}\n{line}\n")
        } else {
            t.clone()
        };
        c.insert_file(RelPath::new(p).expect("generated path"), &t);
    }
    c.insert_file(
        RelPath::new("rules/harbour-clearance-2000.md").expect("harbour path"),
        &format!(
            "---\nid: {HARBOUR_ID}\ntype: rule\ntitle: Harbour clearance 2000\ncode: HARBOUR-2000\n---\n# Harbour clearance 2000\n\nKept for the benchmark.\n\n## {HARBOUR_TITLE}\n\nKept for the benchmark.\n"
        ),
    );
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    c.snapshot = Some(g.snapshot);
    c
}

/// Asserts that anchoring `heading` of `id` plans the marker with |A| = `affected` (FR-009).
fn assert_affected(c: &Corpus, id: &str, heading: &str, affected: usize) {
    let run = plumb_core::edit::anchor::anchor(
        c,
        &plumb_core::edit::anchor::AnchorRequest {
            scope: id,
            heading,
            line: None,
            anchor: None,
            dry_run: true,
        },
    );
    assert!(run.result.refused.is_none(), "{:?}", run.result.refused);
    let documents = c.parse().documents.len();
    assert_eq!(documents, 2000, "2,000 documents");
    assert_eq!(run.affected, Some(affected), "|A|");
}

/// 012 T048: `{ headings = true }`; 199 generated documents write the harbour section's title,
/// so A holds 200 documents with the anchored file (FR-009's bound, 10% of 2,000).
fn anchor_titles_input() -> (Corpus, String) {
    let c = harbour_corpus(
        |s| {
            let with = s.replacen(
                "names = [\"code\"]\n",
                "names = [\"code\", { headings = true }]\n",
                1,
            );
            assert_ne!(with, s, "the mentions schema declares names");
            with
        },
        &format!("The {HARBOUR_TITLE} applies here."),
        199,
    );
    assert_affected(&c, HARBOUR_ID, HARBOUR_TITLE, 200);
    (c, HARBOUR_ID.to_string())
}

/// 012 T048: a numbering whose `binds` names the address being anchored, so every document's
/// bound regions can change and A is the whole corpus (FR-009 (a)).
fn anchor_whole_input() -> (Corpus, String) {
    let c = harbour_corpus(
        |s| {
            format!(
                "{s}\n[numberings.hc]\ndescription = \"Harbour clearance steps, cited in the clearance window.\"\npattern = \"HC-[1-9][0-9]*\"\nregisters = [\"{HARBOUR_ID}\"]\nbinds = [\"doc:{HARBOUR_ID}#harbour-clearance-window\"]\n"
            )
        },
        "",
        0,
    );
    assert_affected(&c, HARBOUR_ID, HARBOUR_TITLE, 2000);
    (c, HARBOUR_ID.to_string())
}

/// 012 T048: every generated document names the harbour rule by its ID, so the inbound scans
/// put the whole corpus in A (FR-009 (b), a hub).
fn anchor_hub_input() -> (Corpus, String) {
    let c = harbour_corpus(
        |s| s.to_string(),
        &format!("Coordinate with {HARBOUR_ID} before closing the request."),
        1999,
    );
    assert_affected(&c, HARBOUR_ID, HARBOUR_TITLE, 2000);
    (c, HARBOUR_ID.to_string())
}

fn anchor_harbour(c: &Corpus, id: &str) -> usize {
    let run = plumb_core::edit::anchor::anchor(
        black_box(c),
        &plumb_core::edit::anchor::AnchorRequest {
            scope: id,
            heading: HARBOUR_TITLE,
            line: None,
            anchor: None,
            dry_run: false,
        },
    );
    assert!(run.result.created, "{:?}", run.result.refused);
    black_box(run.plan.files.len())
}

// 012 T048: single-file class (FR-009: |A| = 200 of 2,000 documents, the bound).
#[library_benchmark]
#[bench::files_2000(anchor_titles_input())]
fn anchor_2000_titles((c, id): (Corpus, String)) -> usize {
    anchor_harbour(&c, &id)
}

// 012 T048: corpus class (FR-009 (a): |A| = 2,000, a numbering's `binds` names the address).
#[library_benchmark]
#[bench::files_2000(anchor_whole_input())]
fn anchor_2000_whole((c, id): (Corpus, String)) -> usize {
    anchor_harbour(&c, &id)
}

// 012 T048: corpus class (FR-009 (b): |A| = 2,000 through the inbound scans, a hub).
#[library_benchmark]
#[bench::files_2000(anchor_hub_input())]
fn anchor_2000_hub((c, id): (Corpus, String)) -> usize {
    anchor_harbour(&c, &id)
}

/// 012 T048 (FR-020–FR-023): the onboarding corpus with a table of local labels appended to 30%
/// of its documents that are no register (every file whose index in path order is 0, 1 or 2
/// mod 10): rows keyed `B1`, `B2` (the `b-*` numberings' pattern) and `ADR-1` (`adr`'s), then a
/// paragraph citing each, so every occurrence is a local label's, never a citation.
fn local_keys_corpus() -> Corpus {
    let o = plumb_fixtures::onboarding(1, 2000);
    let g = o.generated;
    let mut c = Corpus::new(parse_schema(&g.schema).expect("onboarding schema"));
    let registers = [
        "docs/decisions.md",
        "docs/policy-checks.md",
        "docs/procedure-checks.md",
    ];
    let mut labelled = 0usize;
    for (k, (p, t)) in g.files.iter().enumerate() {
        let t = if k % 10 < 3 && p.ends_with(".md") && !registers.contains(&p.as_str()) {
            labelled += 1;
            format!(
                "{t}\n## Local options\n\n| Option | Meaning |\n|---|---|\n| B1 | Keep the current flow. |\n| B2 | Hand the case to review. |\n| ADR-1 | A local draft label. |\n\nChoose B1 unless B2 applies; ADR-1 stays a draft here.\n"
            )
        } else {
            t.clone()
        };
        c.insert_file(RelPath::new(p).expect("generated path"), &t);
    }
    assert!(labelled >= 550, "30% of the files carry local labels");
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    c.snapshot = Some(g.snapshot);
    let run = mentions_run_all(&c);
    assert!(
        run.result.local_keys.len() >= 500,
        "local labels that change a result are listed"
    );
    c
}

fn mentions_run_all(c: &Corpus) -> plumb_core::mentions::MentionsRun {
    plumb_core::mentions::mentions(
        c,
        &plumb_core::mentions::MentionsRequest {
            targets: &[],
            touched: false,
            all: true,
        },
    )
}

// 012 T048 (FR-020–FR-023): corpus class; `plumb mentions --all` as a whole run with local
// labels in 30% of 2,000 files (the label pass, the shadowed occurrences and `local_keys`).
#[library_benchmark]
#[bench::files_2000(local_keys_corpus())]
fn mentions_full_local_keys(c: Corpus) -> usize {
    let run = mentions_run_all(black_box(&c));
    black_box(run.result.entries.len() + run.result.local_keys.len())
}

/// 012 T048 (FR-030): the `resolution_paths` corpus plus 25 files that share the path of a
/// written target under another reading: `policies/<t>` for the first 25 distinct targets `<t>`
/// the path indexes in `policies/` write from the corpus root (outside `policies/`), each a
/// policy with an ID of its own, so the written path reads as `policies/<t>` (the writing file's
/// folder) and as `<t>` (the corpus root); its mention names the nearest-ranked one and carries
/// the other in `other_candidates` (asserted).
fn paths_other_candidates_corpus() -> Corpus {
    let mut c = resolution_paths_corpus();
    let written: Vec<String> = c
        .files()
        .iter()
        .filter(|(p, _)| p.as_str().starts_with("policies/path-index-"))
        .flat_map(|(_, t)| {
            t.lines()
                .filter_map(|l| l.strip_prefix("- `"))
                .filter_map(|l| l.split_once("` describes"))
                .map(|(w, _)| w.to_string())
                .collect::<Vec<_>>()
        })
        .filter(|w| !w.starts_with("policies/"))
        .collect();
    let mut shared: Vec<String> = Vec::new();
    for w in written {
        if shared.len() == 25 {
            break;
        }
        if !shared.contains(&w) {
            shared.push(w);
        }
    }
    assert_eq!(shared.len(), 25);
    for (n, w) in shared.iter().enumerate() {
        c.insert_file(
            RelPath::new(&format!("policies/{w}")).expect("shared path"),
            &format!(
                "---\nid: policies-shared-name-{n:02}\ntype: policy\ntitle: Shared name {n}\n---\n# Shared name {n}\n\nA file whose path ends like another's.\n"
            ),
        );
    }
    let run = mentions_run_all(&c);
    let with_others = run
        .result
        .entries
        .iter()
        .filter(|m| !m.other_candidates.is_empty())
        .count();
    assert!(
        with_others >= 25,
        "{with_others} mentions with other_candidates"
    );
    c
}

// 012 T048 (FR-030, FR-031): corpus class; `plumb mentions --all` as a whole run on the
// `resolution_paths` corpus with 25 shared file names (other readings and `other_candidates`).
#[library_benchmark]
#[bench::files_2025(paths_other_candidates_corpus())]
fn paths_other_candidates(c: Corpus) -> usize {
    let run = mentions_run_all(black_box(&c));
    black_box(run.result.entries.len())
}

/// 012 T048 (FR-050–FR-052): the locked generated corpus with `[ref_types.supersedes]` (soft,
/// `replaces = true`) and 500 `supersedes` references: in path order, the first 500 files that
/// declare a `requires` marker each get a section superseding the target of the next such
/// file's first `requires` marker (so hard references point at superseded items and
/// `ref.superseded` findings, with their suggestion check, are counted).
fn superseded_corpus() -> Corpus {
    let g = plumb_fixtures::generate(1, 2000);
    let schema = format!(
        "{}\n[ref_types.supersedes]\ndescription = \"The source replaces the target.\"\nclass = \"soft\"\nreplaces = true\n",
        g.schema
    );
    let mut c = Corpus::new(parse_schema(&schema).expect("schema with replaces"));
    let targets: Vec<(String, String)> = g
        .files
        .iter()
        .filter_map(|(p, t)| {
            t.lines()
                .find_map(|l| l.strip_prefix("<!-- plumb:requires "))
                .and_then(|l| l.strip_suffix(" -->"))
                .map(|target| (p.clone(), target.to_string()))
        })
        .collect();
    assert!(targets.len() > 500, "enough files with requires markers");
    let mut files = g.files.clone();
    for k in 0..500 {
        let (path, _) = &targets[k];
        let (_, target) = &targets[k + 1];
        let text = files.get_mut(path).expect("generated file");
        text.push_str(&format!(
            "\n## Replacement\n<!-- plumb:anchor replacement -->\n<!-- plumb:supersedes {target} -->\n\nThis section replaces an earlier one.\n"
        ));
    }
    for (p, t) in &files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    c.lock = Some(read_lock(&g.lock).0);
    c.lock_text = Some(g.lock);
    let v = plumb_core::validate::validate(&c);
    assert!(
        v.result
            .findings
            .iter()
            .any(|f| f.rule.as_str() == "ref.superseded"),
        "hard references to superseded items"
    );
    c
}

// 012 T048 (FR-050–FR-052): corpus class; `validate` with 500 `replaces` references (the
// superseded map, `ref.superseded` and the suggestion check).
#[library_benchmark]
#[bench::files_2000(superseded_corpus())]
fn validate_superseded(c: Corpus) -> usize {
    black_box(
        plumb_core::validate::validate(black_box(&c))
            .result
            .findings
            .len(),
    )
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
        view_2000,
        entries_register_validate,
        entries_register_stale,
        entries_register_post_edit,
        onboarding_validate,
        onboarding_mentions_full,
        onboarding_post_edit,
        onboarding_apply_1500,
        register_precision_emphasis,
        register_precision_path_roots,
        draft_build_2000,
        resolution_paths,
        resolution_paths_hits,
        resolution_binds,
        resolution_titles_spans,
        anchor_2000,
        mentions_run_terms,
        anchor_2000_titles,
        anchor_2000_whole,
        anchor_2000_hub,
        mentions_full_local_keys,
        paths_other_candidates,
        validate_superseded
    ]
);

main!(library_benchmark_groups = plumb);
