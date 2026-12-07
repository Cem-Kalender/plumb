//! 010 research R3, review 010-us1-1 item 4: `mentions::matched_ranges` walks the text blocks
//! and code spans as the mention scan does (a second walk, kept apart from the scan's hot path),
//! so this property test ties the two on every fixture corpus and on generated corpora:
//!
//! 1. every address, key or path occurrence the scan reports in a text block or code span (a
//!    mention of any status, an undefined citation, an ambiguous or unresolved path; with
//!    `--all`) lies at a matched range of the same kind;
//! 2. every matched range the scan does not report is one the scan consumes silently by its
//!    rules: an address of the mentioning document itself (FR-004), a key the document defines
//!    itself, an ambiguous key or a key defined only in a document without a usable ID, a path
//!    naming the document's own file or a file without a usable ID.
//!
//! Positions are compared as (path, line, column): a text range at its first byte, a code-span
//! range (its `\u{0}` boundary) at the span's content.

mod common;

use std::collections::BTreeSet;

use common::{fixture_dir, walk};
use plumb_core::Corpus;
use plumb_core::mentions::{MentionsRequest, matched_ranges, mentions};
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_core::scope::CorpusPatterns;

type Pos = (String, u32, u32, String);

/// Every fixture directory with a valid `plumb.toml`, loaded with its corpus patterns (a nested
/// corpus is left to its own load).
fn fixture_corpora() -> Vec<(String, Corpus)> {
    let root = fixture_dir("");
    let mut all = Vec::new();
    walk(&root, &root, &mut all);
    let roots: BTreeSet<String> = all
        .iter()
        .filter_map(|p| p.strip_suffix("plumb.toml"))
        .map(str::to_string)
        .collect();
    let mut out = Vec::new();
    for dir in &roots {
        let base = root.join(dir);
        let Ok(text) = std::fs::read_to_string(base.join("plumb.toml")) else {
            continue;
        };
        let Ok(schema) = parse_schema(&text) else {
            continue;
        };
        let Ok(patterns) = CorpusPatterns::compile(&schema.corpus) else {
            continue;
        };
        let mut corpus = Corpus::new(schema);
        for p in all.iter().filter_map(|p| p.strip_prefix(dir.as_str())) {
            let nested = roots
                .iter()
                .any(|r| r.len() > dir.len() && format!("{dir}{p}").starts_with(r.as_str()));
            if nested || !p.ends_with(".md") || !patterns.contains(p) {
                continue;
            }
            let Ok(content) = std::fs::read_to_string(base.join(p)) else {
                continue;
            };
            corpus.insert_file(RelPath::new(p).unwrap(), &content);
        }
        out.push((dir.clone(), corpus));
    }
    assert!(out.len() > 50, "fixture corpora found: {}", out.len());
    out
}

fn generated() -> Vec<(String, Corpus)> {
    [(1, 40), (3, 60)]
        .into_iter()
        .map(|(seed, n)| {
            let g = plumb_fixtures::with_mentions(seed, n);
            let mut c = Corpus::new(parse_schema(&g.schema).unwrap());
            for (p, content) in &g.files {
                c.insert_file(RelPath::new(p).unwrap(), content);
            }
            (format!("with_mentions({seed}, {n})"), c)
        })
        .collect()
}

/// 1-based line and column (Unicode scalar values) of byte `at` of `text`.
fn line_col(text: &str, at: usize) -> (u32, u32) {
    let before = &text[..at];
    let line = before.matches('\n').count() as u32 + 1;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[start..].chars().count() as u32 + 1)
}

fn kind(k: impl serde::Serialize) -> String {
    serde_json::to_value(k)
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}

/// A matched range: its position and the text it covers (a code span's content).
struct Range {
    pos: Pos,
    text: String,
    span: bool,
}

fn check(name: &str, corpus: &Corpus) -> usize {
    let parsed = corpus.parse();
    let files = corpus.files();
    let doc_of = |p: &RelPath| parsed.documents.iter().find(|d| d.path == *p).unwrap();
    // The code spans of each file by position.
    let spans: BTreeSet<(String, u32, u32)> = parsed
        .documents
        .iter()
        .flat_map(|d| {
            d.code_spans
                .iter()
                .map(|s| (d.path.to_string(), s.line, s.column))
        })
        .collect();

    let mut ranges: Vec<Range> = Vec::new();
    for r in matched_ranges(corpus, &parsed) {
        let doc = doc_of(&r.path);
        let content = &files[&r.path];
        let block = &doc.text_blocks[r.block];
        let covered = &block.text[r.range.start as usize..r.range.end as usize];
        let path = r.path.to_string();
        if covered == "\u{0}" {
            // The boundary of a code span: its opening backticks, then the content.
            let open = block.source_offset(r.range.start as usize);
            let at = open
                + content[open..]
                    .bytes()
                    .take_while(|b| *b == b'`' || *b == b' ')
                    .count();
            let s = doc
                .code_spans
                .iter()
                .find(|s| s.block == r.block && s.at == at)
                .unwrap_or_else(|| panic!("{name}: {path}: no code span at {at} for {r:?}"));
            ranges.push(Range {
                pos: (path, s.line, s.column, kind(r.kind)),
                text: s.text.clone(),
                span: true,
            });
        } else {
            let (line, column) = line_col(content, block.source_offset(r.range.start as usize));
            ranges.push(Range {
                pos: (path, line, column, kind(r.kind)),
                text: covered.to_string(),
                span: false,
            });
        }
    }

    let result = mentions(
        corpus,
        &MentionsRequest {
            targets: &[],
            touched: false,
            all: true,
        },
    )
    .result;
    let in_span =
        |p: &RelPath, line: u32, column: u32| spans.contains(&(p.to_string(), line, column));
    let mut reported: BTreeSet<Pos> = BTreeSet::new();
    for m in &result.entries {
        let k = kind(m.kind);
        if k == "address" || k == "key" || (k == "path" && in_span(&m.path, m.line, m.column)) {
            reported.insert((m.path.to_string(), m.line, m.column, k));
        }
    }
    for u in &result.undefined {
        reported.insert((u.path.to_string(), u.line, u.column, "key".into()));
    }
    for u in &result.unresolved_paths {
        if in_span(&u.path, u.line, u.column) {
            reported.insert((u.path.to_string(), u.line, u.column, "path".into()));
        }
    }
    for a in &result.ambiguous_paths {
        if in_span(&a.path, a.line, a.column) {
            reported.insert((a.path.to_string(), a.line, a.column, "path".into()));
        }
    }

    // 1. Every reported occurrence is a matched range of its kind.
    let matched: BTreeSet<&Pos> = ranges.iter().map(|r| &r.pos).collect();
    for p in &reported {
        assert!(
            matched.contains(p),
            "{name}: reported but not matched: {p:?}"
        );
    }

    // 2. Every other matched range is consumed silently by the scan's rules.
    let usable = |d: &plumb_core::parse::Document| {
        d.file_address()
            .is_some_and(|a| parsed.graph.node(&a).is_some())
    };
    let ambiguous: BTreeSet<String> = result
        .ambiguous_keys
        .iter()
        .map(|k| k.key.to_lowercase())
        .collect();
    // The texts that may define keys in a document (a numbering defines a key at the start of
    // a block of one of its forms: heading, list item, table row, emphasis line; entries carry
    // theirs), lowercased, without leading spaces and emphasis.
    let defining = |d: &plumb_core::parse::Document| -> Vec<String> {
        d.entries
            .iter()
            .map(|e| e.key.to_lowercase())
            .chain(
                d.text_blocks
                    .iter()
                    .map(|b| b.text.trim_start_matches([' ', '*', '_']).to_lowercase()),
            )
            .collect()
    };
    let idless_defining: Vec<String> = parsed
        .documents
        .iter()
        .filter(|d| !usable(d))
        .flat_map(defining)
        .collect();
    let idless_files: Vec<&RelPath> = parsed
        .documents
        .iter()
        .filter(|d| !usable(d))
        .map(|d| &d.path)
        .collect();
    let file_name = |p: &str| {
        let p = p.split(['#', '?']).next().unwrap_or_default();
        p.rsplit('/').next().unwrap_or_default().to_string()
    };
    for r in ranges.iter().filter(|r| !reported.contains(&r.pos)) {
        let path = RelPath::new(&r.pos.0).unwrap();
        let doc = doc_of(&path);
        let text = r.text.to_lowercase();
        let explained = match r.pos.3.as_str() {
            "address" => doc.id.as_ref().is_some_and(|id| {
                text.split('#').next() == Some(id.as_str().to_lowercase().as_str())
            }),
            "key" => {
                let defines = |t: &String| t.starts_with(text.as_str());
                defining(doc).iter().any(defines)
                    || ambiguous.iter().any(|k| text.contains(k.as_str()))
                    || idless_defining.iter().any(defines)
            }
            "path" => {
                let name = file_name(&r.text);
                r.span
                    && std::iter::once(&path)
                        .chain(idless_files.iter().copied())
                        .any(|f| file_name(f.as_str()) == name)
            }
            other => panic!("{name}: matched range of kind {other}"),
        };
        assert!(
            explained,
            "{name}: matched but neither reported nor silent by rule: {:?} {:?}",
            r.pos, r.text
        );
    }
    ranges.len()
}

#[test]
fn matched_ranges_tie_to_the_mention_scan_on_every_fixture() {
    let mut total = 0;
    let mut with_ranges = 0;
    for (name, corpus) in fixture_corpora().iter().chain(generated().iter()) {
        let n = check(name, corpus);
        total += n;
        with_ranges += usize::from(n > 0);
    }
    // The tie is not vacuous: many corpora have matched ranges.
    assert!(
        with_ranges > 10 && total > 100,
        "{with_ranges} corpora, {total} ranges"
    );
}

/// Review 010-us1-1 item 4, as the scan: a code span naming a corpus file without a usable ID
/// is consumed as a path (008 FR-033: it resolves, so it is neither matched as a whole nor
/// unresolved, and nothing is reported), so it is a matched range; so is one naming the
/// document's own file (a self mention). A span naming a path outside the corpus root is
/// not.
#[test]
fn code_spans_naming_id_less_and_own_files_are_matched_paths() {
    let mut c = common::load_fixture("semantic-anchor");
    let p = RelPath::new("policies/spans.md").unwrap();
    c.insert_file(
        p.clone(),
        "---\nid: policy-spans\ntype: policy\ntitle: Spans\n---\n\n# Spans\n\n\
         See `notes/scratch.md`, `policies/spans.md` and `../../outside.md`.\n",
    );
    let parsed = c.parse();
    let doc = parsed.documents.iter().find(|d| d.path == p).unwrap();
    let got: Vec<(String, String)> = matched_ranges(&c, &parsed)
        .into_iter()
        .filter(|r| r.path == p)
        .map(|r| {
            let block = &doc.text_blocks[r.block];
            let open = block.source_offset(r.range.start as usize);
            let s = doc.code_spans.iter().find(|s| s.at == open + 1).unwrap();
            (s.text.clone(), kind(r.kind))
        })
        .collect();
    assert_eq!(
        got,
        vec![
            ("notes/scratch.md".to_string(), "path".to_string()),
            ("policies/spans.md".to_string(), "path".to_string()),
        ]
    );
}
