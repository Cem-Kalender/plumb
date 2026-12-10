//! Instruction-count benchmarks (gungraun, Valgrind/Callgrind): the merge gate. CI compares every
//! pull request with the baseline stored by the last run on `main` and fails on a regression
//! above the threshold in docs/benchmarks.md (3% `ir`). They need Valgrind and `gungraun-runner`
//! at the version pinned in Cargo.toml, so they run on Linux only.
//!
//! Only the essential paths, on small corpora (seed 1, ~200 files; the view 500): instruction
//! counts of linear code scale with the corpus, so a regression shows in the same proportion.
//! The cases that are not the merge gate run nightly at full size (`benches/nightly.rs`).
//! Each argument starts with [`common::serial`], so work on rayon threads is counted; corpora are
//! built in the argument, so building them is not.
//!
//! - `status`: the agent's most frequent call (validation, completion, stale pairs, lock and
//!   snapshot rendering, mention counts) on the 002 scenario (`plumb_fixtures::scenario`).
//! - `post_edit_with_mentions`: the post-edit hook's core work with the mention block after a
//!   definition edit (whose terms need the lowercase prefilter), on `with_mentions`.
//! - `view`: the `plumb view` build with layout, body trees and the data block.
//! - `entries_register_post_edit`: the hook after one row of a register with `entries = true`.
//! - `resolution_strict`: the full mentions scan with two path roots, path-index documents
//!   (unresolved paths and suffix hits) and `binds` on all three numberings.
//! - `resolution_titles_spans`: the same scan with heading titles as names and code spans.
//! - `anchor`: `plumb anchor <id> <heading>` planning one marker line, with its mention report.
//! - `mentions_run_terms`: `plumb mentions` as a whole run, common terms included.
//!
//! The advisory `related` commands are in `crates/plumb-related/benches/instructions.rs`.

mod common;

use std::hint::black_box;

use common::{commit, corpus, serial};
use gungraun::prelude::*;
use plumb_core::Corpus;
use plumb_core::lockfile::read_lock;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;

const FILES: usize = 200;

/// The `--mentions` corpus with its lock and snapshot committed.
fn with_mentions() -> Corpus {
    let g = plumb_fixtures::with_mentions(1, FILES);
    commit(corpus(&g), g)
}

/// The onboarding corpus at the gate's size: instruction files, path mentions, the register
/// `docs/decisions.md` (keys `ADR-1` … `ADR-199` on 1,000 lines) and two `B` registers.
fn onboarding() -> plumb_fixtures::Generated {
    plumb_fixtures::onboarding_sized(
        1,
        plumb_fixtures::OnboardingSize {
            files: FILES,
            register_keys: 199,
            register_lines: 1000,
        },
    )
    .generated
}

/// `schema` with `from` replaced by `to` once; `from` must be there.
fn edit_schema(schema: &str, from: &str, to: &str) -> String {
    let edited = schema.replacen(from, to, 1);
    assert_ne!(edited, schema, "the schema declares {from}");
    edited
}

#[library_benchmark]
#[bench::files_200(serial(|| plumb_fixtures::scenario(1, FILES).corpus()))]
fn status(c: Corpus) -> usize {
    black_box(
        plumb_core::status::status(black_box(&c))
            .result
            .review
            .len(),
    )
}

/// The `--mentions` corpus with a paragraph appended to the first section of its first
/// definition, and that file's path.
fn definition_edited() -> (Corpus, String) {
    let base = with_mentions();
    let parsed = base.parse();
    let doc = parsed
        .documents
        .iter()
        .find(|d| d.path.as_str().starts_with("definitions/"))
        .expect("a definition");
    let at = doc.sections[0].range.end;
    let path = doc.path.clone();
    let text = &base.files()[&path];
    let mut c = base.clone();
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

// The post-edit hook's core work (crates/plumb/src/hook.rs): parse, `impact --changed` with the
// no-lock fallback, the old → new texts, and the outbound and inbound unlinked mentions of the
// innermost changed items.
#[library_benchmark]
#[bench::definition_200(serial(definition_edited))]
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

// `plumb view`'s core work in memory: the view build (parse, graph, validation, export, view
// data with the body trees, layout) and the data block. 500 files: the layout may grow faster
// than linearly, so the gate keeps a larger corpus here.
#[library_benchmark]
#[bench::files_500(serial(|| corpus(&plumb_fixtures::generate(1, 500))))]
fn view(c: Corpus) -> usize {
    let v = plumb_core::view::build(black_box(&c), &plumb_core::view::ViewInput { text: true });
    black_box(plumb_core::view::data::data_block(&v.data).len())
}

/// The onboarding corpus with `entries = true` for `adr`, every policy's `scope` section
/// requiring `register-decisions@ADR-12`, locked with its snapshot; then the row `ADR-12`
/// edited. Returns the corpus and the register's path.
fn entries_register() -> (Corpus, String) {
    let g = onboarding();
    let schema = edit_schema(
        &g.schema,
        "registers = [\"register-decisions\"]\n",
        "registers = [\"register-decisions\"]\nentries = true\n",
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

// The post-edit hook's core work for the edited register (changed items against the lock,
// their requirements and the mention block).
#[library_benchmark]
#[bench::files_200(serial(entries_register))]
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

const PATH_ROOTS: &str = "names = [\"label\"]\npath_roots = [\n  { dir = \"policies\", description = \"Policies; paths relative to policies.\" },\n  { dir = \"procedures\", description = \"Procedures; paths relative to procedures.\" },\n]\n";

/// The onboarding corpus in the strictest resolution setup: two path roots (`policies`,
/// `procedures`); `binds` on all three numberings (`adr` on the policies and procedures,
/// `b-policies` on `type:policy`, `b-procedures` on `procedures/**`); and two path-index
/// documents (one below the `policies` root, one in `docs/`), each listing 100 paths written
/// from the corpus root: 190 name corpus files, 5 name no file, and 5 are suffix hits (the bare
/// file name of a corpus file outside `policies/`, `procedures/` and `docs/`, which no reading
/// from an index reaches; asserted below).
fn resolution_strict() -> Corpus {
    let g = onboarding();
    let mut schema = edit_schema(&g.schema, "names = [\"label\"]\n", PATH_ROOTS);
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
        schema = edit_schema(&schema, registers, &format!("{registers}{binds}"));
    }
    let mut c = Corpus::new(parse_schema(&schema).expect("onboarding schema, strict"));
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    let targets: Vec<&String> = g
        .files
        .keys()
        .filter(|p| p.contains('/') && p.ends_with(".md"))
        .collect();
    let far: Vec<&String> = targets
        .iter()
        .copied()
        .filter(|p| {
            !["policies/", "procedures/", "docs/"]
                .iter()
                .any(|r| p.starts_with(r))
        })
        .collect();
    let (mut next, mut retired) = (0usize, 0usize);
    let mut planted: Vec<(String, String)> = Vec::new();
    for (i, (path, id, ty)) in [
        (
            "policies/path-index-0.md",
            "policies-path-index-0",
            "policy",
        ),
        ("docs/path-index-1.md", "register-path-index-1", "register"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut text =
            format!("---\nid: {id}\ntype: {ty}\ntitle: Path index {i}\n---\n# Path index {i}\n\n");
        for j in 0..100 {
            if j % 20 == 19 {
                retired += 1;
                if retired.is_multiple_of(2) {
                    let t = far[(retired * 37) % far.len()];
                    // The generated files are two components deep: the bare name is the only
                    // proper trailing part.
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
        c.insert_file(RelPath::new(path).expect("index path"), &text);
    }
    let c = commit(c, g);
    assert_eq!(planted.len(), 5);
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
    c
}

// `plumb mentions --all` core work in the strict setup: path resolution in three steps below a
// root, unresolved paths and their hints, key mentions and undefined citations of the bound
// numberings (the review's suggestions, one scan).
#[library_benchmark]
#[bench::files_200(serial(resolution_strict))]
fn resolution_strict_scan(c: Corpus) -> usize {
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

/// The onboarding corpus plus 20 notes, each with ten anchored sections under the same common
/// titles and one anchored section with a title of its own; `names` adds
/// `{ headings = true, case = "ignore" }` and `code_spans = true`. Each section writes common
/// titles in prose and in code spans (ambiguous names), a code span holding a corpus path, and
/// the previous note's own title (a name mention).
fn resolution_titles_spans_corpus() -> Corpus {
    let g = onboarding();
    let schema = edit_schema(
        &g.schema,
        "names = [\"label\"]\n",
        "names = [\"label\", { headings = true, case = \"ignore\" }]\ncode_spans = true\n",
    );
    let schema = format!(
        "{schema}\n[doc_types.note]\ndescription = \"Working notes.\"\nid_prefix = \"note\"\ndir = \"notes\"\n[doc_types.note.fields.title]\ndescription = \"Short title.\"\nrequired = true\nkind = \"string\"\n"
    );
    let mut c = Corpus::new(parse_schema(&schema).expect("onboarding schema with headings"));
    for (p, t) in &g.files {
        c.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    for n in 0..20usize {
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

// `plumb mentions --all` core work with heading titles as names and code spans read (ambiguous
// common titles, name mentions, code spans matched whole).
#[library_benchmark]
#[bench::files_220(serial(resolution_titles_spans_corpus))]
fn resolution_titles_spans(c: Corpus) -> usize {
    let c = black_box(&c);
    let parsed = c.parse();
    let (m, u, p) = plumb_core::mentions::all_suggestions(c, &parsed);
    black_box(m.len() + u.len() + p.len() + plumb_core::mentions::ambiguous_names(c, &parsed).len())
}

/// The `--mentions` corpus with an unanchored `## Retention window` appended to the first rule
/// in path order, and that rule's ID.
fn anchor_input() -> (Corpus, String) {
    let mut c = with_mentions();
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

// `plumb anchor <id> <heading>` (`edit::anchor::anchor`: parse, heading lookup, name derivation,
// the check that the new anchor introduces no finding and, since 012, the mention report: two
// mention-index builds and the scans of the affected documents on both sides, |A| = 5 here).
#[library_benchmark]
#[bench::files_200(serial(anchor_input))]
fn anchor((c, id): (Corpus, String)) -> usize {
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

// `plumb mentions` as a whole run (parse, index, the scan, and the common terms: each declared
// term's documents with open mentions counted against √N).
#[library_benchmark]
#[bench::files_200(serial(with_mentions))]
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

library_benchmark_group!(
    name = plumb,
    benchmarks = [
        status,
        post_edit_with_mentions,
        view,
        entries_register_post_edit,
        resolution_strict_scan,
        resolution_titles_spans,
        anchor,
        mentions_run_terms
    ]
);

main!(
    config = LibraryBenchmarkConfig::default().tool(gungraun::Callgrind::with_args(["--cache-sim=no"]));
    library_benchmark_groups = plumb
);
