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
//!
//! T088, same corpus: (f) the real `impact --changed` path — reading the committed lock, then
//! parsing the corpus (every file is fingerprinted while parsing), comparing the edited file's
//! fingerprints with the lock, and computing impact — after one section of the regulation file
//! with the most dependents was edited.
//!
//! 002 T095, on the scenario of `plumb_fixtures::scenario` (seed 1, 2,000 files; lock, snapshot
//! and one acknowledgement committed; one regulation section edited): (g) the post-edit hook's
//! core work with the snapshot (budget < 200 ms), (h) `status`, (i) `check`, (j) `stale` with
//! passed-on pairs and old → new texts, (k) `lock` writing lock and snapshot (each < 2 s). The
//! sizes of the committed snapshot are printed (FR-019, research R2).
//!
//! 003 T002/T003 (research R13), on `plumb_fixtures::with_mentions(1, 2000)` (the generated
//! corpus with `code` fields, `[mentions] names = ["code"]`, `terms = "uses-term"` and text naming
//! other items): (m) parse + graph build including text-block extraction, (n) mention index
//! build, (o) full mention scan, (p) inbound scan with prefilter for the items of one rule file
//! (the rule file with the most inbound mentions; (p2) the same for the definition file with the
//! most, whose terms need the lowercase prefilter), and (q) the post-edit core work of (g) plus
//! index, outbound scan of the edited file and inbound scan of its changed items, after one
//! paragraph was appended to that rule file's first section.
//!
//! 006 T003 (research R13), on `plumb_fixtures::onboarding(1, 2000)` (instruction files,
//! backticked paths and links, a 10,000-line register with 1,999 keys, two `B` registers, the
//! numberings `adr`, `b-policies`, `b-procedures`): (v) the full mention scan with paths and keys
//! (`mentions::all`: every address, name, path and key mention and every undefined citation;
//! the real scan since T056), (w) the post-edit path after one register row was edited (the 003
//! post-edit work of (q) with `mentions::post_edit_block`: the register's outbound mentions and
//! undefined citations, and the inbound mentions of its changed items, keys included, through
//! the prefilter), (x) `plumb mentions --apply` in memory (`review::apply`, T045) of a review
//! file with 1,500 accepted suggestion keys (one parse, the checks, 1,500 reference markers, one
//! validation).
//! Stop-and-report thresholds: 300 ms, 150 ms, 1.5 s.
//!
//! 009 T040: (y) `draft::build`, the draft `plumb.toml` of `plumb init` from the frontmatter
//! facts of the generated 2,000-file corpus (seed 1; the facts are read before measuring). The
//! whole command, walk and file reads included, is `crates/plumb/benches/init.rs` (SC-005).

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

fn t088(c: &mut Criterion) {
    let (base, lock_text) = corpus_2000();
    let parsed = base.parse();
    // The regulation file whose sections have the most hard dependents.
    let file = parsed
        .documents
        .iter()
        .filter(|d| {
            d.id.as_ref()
                .is_some_and(|i| i.as_str().starts_with("reg-"))
        })
        .max_by_key(|d| {
            let id = d.id.as_ref().unwrap();
            let n: usize = d
                .sections
                .iter()
                .map(|s| {
                    parsed
                        .graph
                        .propagation_dependents(&Address::section(id, &s.anchor))
                        .len()
                })
                .sum();
            (n, std::cmp::Reverse(d.path.clone()))
        })
        .unwrap();
    let path = file.path.clone();
    // Append a paragraph to the end of its section with the most dependents.
    let id = file.id.as_ref().unwrap();
    let section = file
        .sections
        .iter()
        .max_by_key(|s| {
            parsed
                .graph
                .propagation_dependents(&Address::section(id, &s.anchor))
                .len()
        })
        .unwrap();
    let at = section.range.end;
    let mut edited = Corpus::new(base.schema.clone());
    for (p, text) in base.files() {
        let text = if *p == path {
            format!(
                "{}\nEdited for the benchmark.\n\n{}",
                &text[..at],
                &text[at..]
            )
        } else {
            text.clone()
        };
        edited.insert_file(p.clone(), &text);
    }
    let run = |c: &Corpus| {
        let mut c = c.clone();
        c.lock = Some(read_lock(&lock_text).0);
        plumb_core::impact::impact_changed(
            &c,
            &plumb_core::impact::ChangedRequest {
                target: path.as_str(),
                soft: false,
                fallback: false,
            },
        )
    };
    let r = run(&edited);
    eprintln!(
        "T088 impact --changed {}: {} changed, {} direct, {} transitive",
        path,
        r.result.changed.len(),
        r.result.direct.len(),
        r.result.transitive.len()
    );
    assert!(!r.result.changed.is_empty());
    let mut group = c.benchmark_group("t088");
    group.sample_size(20);
    group.bench_function("f_impact_changed_2000", |b| {
        b.iter(|| std::hint::black_box(run(&edited)))
    });
    group.finish();
}

fn t095(c: &mut Criterion) {
    let s = plumb_fixtures::scenario(1, 2000);
    let corpus = s.corpus();
    let path = s.edited.clone();
    let snapshot = plumb_core::snapshot::read(&s.snapshot).expect("generated snapshot");
    eprintln!(
        "T097 snapshot (seed 1, 2,000 files): {} bytes, {} entries",
        s.snapshot.len(),
        snapshot.entries.len()
    );
    let post_edit = |c: &Corpus| {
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
        let changes =
            plumb_core::text_change::changes_in_file(c, &parsed, &RelPath::new(&path).unwrap());
        (r, changes)
    };
    let (r, changes) = post_edit(&corpus);
    let st = plumb_core::stale::stale(&corpus);
    let passed_on = st
        .result
        .entries
        .iter()
        .filter(|e| e.passed_on.is_some())
        .count();
    eprintln!(
        "T095 post-edit {path}: {} changed, {} direct, {} transitive, {} text changes; stale: {} pairs ({passed_on} passed on)",
        r.result.changed.len(),
        r.result.direct.len(),
        r.result.transitive.len(),
        changes.len(),
        st.result.entries.len()
    );
    assert!(!changes.is_empty() && passed_on > 0);
    let g = plumb_fixtures::generate(1, 2000);
    let mut unedited = Corpus::new(parse_schema(&g.schema).unwrap());
    for (p, content) in &g.files {
        unedited.insert_file(RelPath::new(p).unwrap(), content);
    }
    unedited.lock = Some(read_lock(&g.lock).0);
    unedited.lock_text = Some(g.lock.clone());
    unedited.snapshot = Some(g.snapshot.clone());
    let l = plumb_core::lockfile::lock(&unedited);
    assert_eq!(l.snapshot.as_deref(), Some(g.snapshot.as_str()));

    let mut group = c.benchmark_group("t095");
    group.sample_size(20);
    group.bench_function("g_post_edit_with_snapshot_2000", |b| {
        b.iter(|| std::hint::black_box(post_edit(&corpus)))
    });
    group.bench_function("h_status_2000", |b| {
        b.iter(|| std::hint::black_box(plumb_core::status::status(&corpus)))
    });
    group.bench_function("i_check_2000", |b| {
        b.iter(|| {
            let parsed = corpus.parse();
            std::hint::black_box(plumb_core::completion::completion_parsed(&corpus, &parsed))
        })
    });
    group.bench_function("j_stale_passed_on_texts_2000", |b| {
        b.iter(|| std::hint::black_box(plumb_core::stale::stale(&corpus)))
    });
    group.bench_function("k_lock_with_snapshot_2000", |b| {
        b.iter(|| std::hint::black_box(plumb_core::lockfile::lock(&unedited)))
    });
    group.finish();
}

fn t003(c: &mut Criterion) {
    use std::collections::BTreeSet;

    use plumb_core::mentions::{MentionIndex, all as scan_all, inbound_positions as inbound};

    let g = plumb_fixtures::with_mentions(1, 2000);
    let mut corpus = Corpus::new(parse_schema(&g.schema).unwrap());
    for (p, content) in &g.files {
        corpus.insert_file(RelPath::new(p).unwrap(), content);
    }
    let parsed = corpus.parse();
    let (all, _) = scan_all(&corpus, &parsed);
    let blocks: usize = parsed.documents.iter().map(|d| d.text_blocks.len()).sum();
    // The rule file with the most inbound mentions (ties: smallest ID).
    let mut per_doc: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for m in &all {
        if m.target.doc_id().starts_with("rule-") {
            *per_doc.entry(m.target.doc_id()).or_default() += 1;
        }
    }
    let (rule, n_in) = per_doc
        .iter()
        .max_by_key(|(id, n)| (**n, std::cmp::Reverse(**id)))
        .map(|(id, n)| (id.to_string(), *n))
        .unwrap();
    let doc = parsed
        .documents
        .iter()
        .find(|d| d.id.as_ref().is_some_and(|i| i.as_str() == rule))
        .unwrap();
    let path = doc.path.clone();
    let targets: BTreeSet<Address> = std::iter::once(doc.file_address().unwrap())
        .chain(
            doc.sections
                .iter()
                .map(|s| Address::section(doc.id.as_ref().unwrap(), &s.anchor)),
        )
        .collect();
    let inb = inbound(&corpus, &parsed, &targets);
    // A definition file too: its terms need the lowercase prefilter (the worst case).
    let def = parsed
        .documents
        .iter()
        .filter(|d| !d.terms.is_empty())
        .max_by_key(|d| {
            let id = d.id.as_ref().unwrap().as_str();
            (
                all.iter().filter(|m| m.target.doc_id() == id).count(),
                std::cmp::Reverse(id),
            )
        })
        .unwrap();
    let def_targets: BTreeSet<Address> = std::iter::once(def.file_address().unwrap())
        .chain(
            def.sections
                .iter()
                .map(|s| Address::section(def.id.as_ref().unwrap(), &s.anchor)),
        )
        .collect();
    let def_in = all
        .iter()
        .filter(|m| m.target.doc_id() == def.id.as_ref().unwrap().as_str())
        .count();
    assert_eq!(inbound(&corpus, &parsed, &def_targets).len(), def_in);
    eprintln!("T003 inbound of {}: {def_in} mentions", def.path);
    let by_kind = |k: &str| all.iter().filter(|m| m.kind.as_str() == k).count();
    eprintln!(
        "T003 corpus: {} files, {} text blocks, {} mentions ({} address, {} name, {} term); edited {path}: {} inbound ({n_in} in the full scan)",
        corpus.files().len(),
        blocks,
        all.len(),
        by_kind("address"),
        by_kind("name"),
        by_kind("term"),
        inb.len()
    );
    assert_eq!(inb.len(), n_in);

    // The edit: a paragraph appended to the first section of the rule file.
    let at = doc.sections[0].range.end;
    let mut edited = Corpus::new(corpus.schema.clone());
    for (p, text) in corpus.files() {
        let text = if *p == path {
            format!(
                "{}\nEdited for the benchmark.\n\n{}",
                &text[..at],
                &text[at..]
            )
        } else {
            text.clone()
        };
        edited.insert_file(p.clone(), &text);
    }
    edited.lock = Some(read_lock(&g.lock).0);
    edited.snapshot = Some(g.snapshot.clone());
    let post_edit = |c: &Corpus| {
        let parsed = c.parse();
        let r = plumb_core::impact::impact_changed_parsed(
            c,
            &parsed,
            &plumb_core::impact::ChangedRequest {
                target: path.as_str(),
                soft: false,
                fallback: true,
            },
        );
        let changes = plumb_core::text_change::changes_in_file(c, &parsed, &path);
        let changed: BTreeSet<Address> = r.result.changed.iter().cloned().collect();
        let (outbound, inb) = plumb_core::mentions::post_edit(c, &parsed, &path, &changed);
        (
            r.result.changed.len(),
            changes.len(),
            outbound.len(),
            inb.len(),
        )
    };
    let (n_changed, n_changes, n_out, n_inb) = post_edit(&edited);
    eprintln!(
        "T003 post-edit {path}: {n_changed} changed items, {n_changes} text changes, {n_out} outbound and {n_inb} inbound mentions"
    );

    let mut group = c.benchmark_group("t003");
    group.sample_size(20);
    group.bench_function("m_parse_graph_with_blocks_2000", |b| {
        b.iter(|| std::hint::black_box(corpus.parse()))
    });
    group.bench_function("n_mention_index_2000", |b| {
        b.iter(|| std::hint::black_box(MentionIndex::new(&corpus, &parsed)))
    });
    group.bench_function("o_full_scan_2000", |b| {
        b.iter(|| std::hint::black_box(scan_all(&corpus, &parsed)))
    });
    group.bench_function("p_inbound_one_file_2000", |b| {
        b.iter(|| std::hint::black_box(inbound(&corpus, &parsed, &targets)))
    });
    group.bench_function("p2_inbound_one_definition_2000", |b| {
        b.iter(|| std::hint::black_box(inbound(&corpus, &parsed, &def_targets)))
    });
    group.bench_function("q_post_edit_with_mentions_2000", |b| {
        b.iter(|| std::hint::black_box(post_edit(&edited)))
    });
    group.finish();
}

/// 003 T051 (FR-018: < 2 s): the L3 coverage shape (regulation sections not reached downstream
/// from any procedure node over hard references) with `--covered`, on the generated 2,000-file
/// corpus (seed 1): (r) the whole query (parse, graph, findings count, search, lists), and (s)
/// the same over every node to every node in both directions with `class:hard` and
/// `class:soft` (the largest X and Y sets).
fn t051(c: &mut Criterion) {
    use plumb_core::coverage::{CoverageRequest, Direction, NodeKind, Selector, coverage};
    let (corpus, _) = corpus_2000();
    let l3 = CoverageRequest {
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
    };
    let r = coverage(&corpus, &l3).result;
    eprintln!(
        "T051: L3 shape: {} regulation sections, {} uncovered, {} procedure nodes",
        r.from_count, r.uncovered_count, r.to_count
    );
    let mut group = c.benchmark_group("t051");
    group.sample_size(10);
    group.bench_function("r_coverage_l3_covered_2000", |b| {
        b.iter(|| std::hint::black_box(coverage(&corpus, &l3)))
    });
    for direction in [Direction::Upstream, Direction::Downstream] {
        let all = CoverageRequest {
            via: vec!["class:hard".into(), "class:soft".into()],
            direction,
            covered: true,
            ..CoverageRequest::default()
        };
        group.bench_function(format!("s_coverage_all_nodes_{direction:?}_2000"), |b| {
            b.iter(|| std::hint::black_box(coverage(&corpus, &all)))
        });
    }
    group.finish();
}

/// 004 T003 (research R2, R13; stop-and-report: layout > 600 ms or view build > 1.5 s), on
/// the generated corpora `plumb_fixtures::generate(1, 2000)` and `(1, 1000)`:
/// (t) `view_layout`: the layout alone, on the folder-grouping input of the export;
/// (u) `view_build`: the view build without the page, from the in-memory corpus: parse, graph,
/// validation and export, the view data, and the layout (`view::build`; the body trees are added
/// with US2). The page assembly is constant concatenation in the CLI and is timed end
/// to end with the release binary (`plumb view` on the generated corpus written to disk with
/// `plumb-fixtures generate --seed 1 --files 2000`, median of repeated runs; docs/benchmarks.md
/// "View (004)").
fn t004(c: &mut Criterion) {
    use plumb_core::view::{ViewInput, build, layout, layout_input};
    let mut group = c.benchmark_group("t004");
    group.sample_size(10);
    for files in [1000, 2000] {
        let g = plumb_fixtures::generate(1, files);
        let mut corpus = Corpus::new(parse_schema(&g.schema).unwrap());
        for (p, content) in &g.files {
            corpus.insert_file(RelPath::new(p).unwrap(), content);
        }
        let input = layout_input(&build(&corpus, &ViewInput { text: true }).data);
        eprintln!(
            "T004 corpus ({files} files): {} documents, {} groups, {} links, {} group links",
            input.docs.len(),
            input.groups,
            input.links.len(),
            input.group_links.len()
        );
        group.bench_function(format!("t_view_layout_{files}"), |b| {
            b.iter(|| std::hint::black_box(layout(&input)))
        });
        group.bench_function(format!("u_view_build_{files}"), |b| {
            b.iter(|| std::hint::black_box(build(&corpus, &ViewInput { text: true })))
        });
    }
    group.finish();
}

fn t006(c: &mut Criterion) {
    let o = plumb_fixtures::onboarding(1, 2000);
    let g = &o.generated;
    let mut corpus = Corpus::new(parse_schema(&g.schema).unwrap());
    for (p, content) in &g.files {
        corpus.insert_file(RelPath::new(p).unwrap(), content);
    }
    let parsed = corpus.parse();
    let scan = plumb_core::mentions::mentions(
        &corpus,
        &plumb_core::mentions::MentionsRequest {
            targets: &[],
            touched: false,
            all: true,
        },
    )
    .result;
    let count =
        |k: plumb_core::mentions::MentionKind| scan.entries.iter().filter(|m| m.kind == k).count();
    let (mentions, paths, keys) = (
        scan.entries.len(),
        count(plumb_core::mentions::MentionKind::Path),
        count(plumb_core::mentions::MentionKind::Key),
    );
    let undefined = scan.undefined.len();
    // (x): the review file of the corpus with its first 1,500 suggestion keys accepted as
    // `see-also` (the rest undecided), applied in memory (`plumb mentions --apply`).
    let review = plumb_core::review::review(&corpus, &[], false);
    let mut decisions = String::from(plumb_core::review::REVIEW_HEADER);
    decisions.push('\n');
    for l in review
        .result
        .lines
        .iter()
        .filter(|l| l.kind != "undefined")
        .take(1500)
    {
        let mut v: serde_json::Value = serde_json::from_str(&l.to_line()).unwrap();
        v["decision"] = "accept".into();
        v["type"] = "see-also".into();
        decisions.push_str(&v.to_string());
        decisions.push('\n');
    }
    let apply = plumb_core::review::apply(&corpus, &decisions);
    let applied = apply.result.accepted;
    eprintln!(
        "T006 corpus: {} files, {} register lines; {mentions} mentions ({paths} path, {keys} key mentions), {undefined} undefined citations; apply: {applied} accepted, refused: {}",
        corpus.files().len(),
        g.files["docs/decisions.md"].lines().count(),
        apply.result.refused.is_some()
    );
    assert_eq!(applied, 1500);
    assert!(apply.result.refused.is_none());

    // The post-edit case: row ADR-12 of the register edited.
    let path = RelPath::new("docs/decisions.md").unwrap();
    let mut edited = Corpus::new(corpus.schema.clone());
    for (p, text) in corpus.files() {
        let text = if *p == path {
            text.replacen("| ADR-12 | ", "| ADR-12 | Edited for the benchmark. ", 1)
        } else {
            text.clone()
        };
        edited.insert_file(p.clone(), &text);
    }
    edited.lock = Some(read_lock(&g.lock).0);
    edited.snapshot = Some(g.snapshot.clone());
    let post_edit = |c: &Corpus| {
        let parsed = c.parse();
        let r = plumb_core::impact::impact_changed_parsed(
            c,
            &parsed,
            &plumb_core::impact::ChangedRequest {
                target: path.as_str(),
                soft: false,
                fallback: true,
            },
        );
        let changes = plumb_core::text_change::changes_in_file(c, &parsed, &path);
        let items = plumb_core::mentions::innermost_items(&parsed, &r.result.changed);
        let block = plumb_core::mentions::post_edit_block(c, &parsed, &path, &items);
        (
            r.result.changed.len(),
            changes.len(),
            block.outbound.len() + block.inbound.len(),
            block.undefined.len(),
        )
    };
    let (n_changed, n_changes, n_mentions, n_undefined) = post_edit(&edited);
    eprintln!(
        "T006 post-edit {path}: {n_changed} changed items, {n_changes} text changes, {n_mentions} mentions (outbound and inbound), {n_undefined} undefined citations in the file"
    );

    let mut group = c.benchmark_group("t006");
    group.sample_size(10);
    group.bench_function("v_full_scan_paths_keys_2000", |b| {
        b.iter(|| std::hint::black_box(plumb_core::mentions::all(&corpus, &parsed)))
    });
    group.bench_function("w_post_edit_register_2000", |b| {
        b.iter(|| std::hint::black_box(post_edit(&edited)))
    });
    // Breakdown of (w): parse alone, and the mention block alone on a parsed corpus.
    let edited_parsed = edited.parse();
    let edited_items = plumb_core::mentions::innermost_items(
        &edited_parsed,
        &plumb_core::impact::impact_changed_parsed(
            &edited,
            &edited_parsed,
            &plumb_core::impact::ChangedRequest {
                target: path.as_str(),
                soft: false,
                fallback: true,
            },
        )
        .result
        .changed,
    );
    group.bench_function("w1_parse_edited_2000", |b| {
        b.iter(|| std::hint::black_box(edited.parse()))
    });
    group.bench_function("w2_post_edit_mention_block_only_2000", |b| {
        b.iter(|| {
            std::hint::black_box(plumb_core::mentions::post_edit_block(
                &edited,
                &edited_parsed,
                &path,
                &edited_items,
            ))
        })
    });
    group.bench_function("x_apply_1500_2000", |b| {
        b.iter(|| std::hint::black_box(plumb_core::review::apply(&corpus, &decisions)))
    });
    group.finish();
}

/// 009 T040: the input of `draft::build` for the generated corpus, as `plumb init` reads it
/// (default `--depth` 2).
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

fn t009(c: &mut Criterion) {
    let input = draft_input(2000);
    let (text, result) = plumb_core::draft::build(&input);
    eprintln!(
        "T040 draft: {} bytes, {} groups, {} draft entries",
        text.len(),
        result.groups.len(),
        result.drafts
    );
    let mut group = c.benchmark_group("t009");
    group.bench_function("y_draft_build_2000", |b| {
        b.iter(|| std::hint::black_box(plumb_core::draft::build(&input)))
    });
    group.finish();
}

criterion_group!(benches, t027, t088, t095, t003, t051, t004, t006, t009);
criterion_main!(benches);
