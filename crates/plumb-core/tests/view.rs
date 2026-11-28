//! 004 US1 (T017): the view data of `view::build` against hand-written expectations
//! (data-model.md `ViewData`, research R7). The expectations are the fixture files written by
//! hand from the corpus files: `crates/plumb-core/tests/expected/view-invoicing.json` (T012) and
//! `tests/fixtures/view-edge/expected/view.json` (T010, format in its README); the counts of the
//! incomplete corpus below are derived by hand from `tests/fixtures/validate-broken/`.
//! Coordinates are checked by `view_layout.rs`.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::Corpus;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_core::view::{NotShown, View, ViewData, ViewInput, build};
use serde_json::{Value, json};

fn view(corpus: &Corpus) -> View {
    build(corpus, &ViewInput { text: true })
}

/// The view data in the expectation format of `tests/fixtures/view-edge/README.md`: groups with
/// member paths and top ID, documents with `[key, name]` group, links as
/// `[source id, target id, type, hard]`, group links as `[[key, name], [key, name], weight]`.
fn projected(d: &ViewData) -> Value {
    let group = |i: u32| {
        let g = &d.groups[i as usize];
        json!([g.key, g.name])
    };
    json!({
        "title": d.title,
        "grouping": d.grouping,
        "hidden": d.hidden,
        "not_shown": d.not_shown,
        "groups": d.groups.iter().map(|g| json!({
            "key": g.key,
            "name": g.name,
            "explicit": g.explicit,
            "members": g.members.iter().map(|&m| d.docs[m as usize].path.clone()).collect::<Vec<_>>(),
            "top": g.top.map(|t| d.docs[t as usize].id.clone()),
        })).collect::<Vec<_>>(),
        "docs": d.docs.iter().map(|x| json!({
            "path": x.path,
            "id": x.id,
            "label": x.label,
            "type": x.doc_type,
            "group": group(x.group),
            "incoming": x.incoming,
        })).collect::<Vec<_>>(),
        "links": d.links.iter().map(|l| json!([
            d.docs[l.s as usize].id, d.docs[l.t as usize].id, l.ref_type, l.hard
        ])).collect::<Vec<_>>(),
        "group_links": d.group_links.iter().map(|&[a, b, w]| json!([group(a), group(b), w])).collect::<Vec<_>>(),
    })
}

fn read_json(path: &std::path::Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Compare section by section so a failure names the part that differs.
fn assert_matches(got: &Value, want: &Value, what: &str) {
    for key in [
        "title",
        "grouping",
        "hidden",
        "not_shown",
        "groups",
        "docs",
        "links",
        "group_links",
    ] {
        assert_eq!(got[key], want[key], "{what}: `{key}` differs");
    }
}

/// SC-001: the invoicing fixture with no configuration: 20 documents, 4 folder groups, 38 links,
/// the incoming counts and group link weights counted by hand (T012).
#[test]
fn invoicing_matches_the_hand_written_view() {
    let v = view(&load_fixture("invoicing"));
    let want = read_json(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/expected/view-invoicing.json"),
    );
    assert_matches(&projected(&v.data), &want, "invoicing");
    assert_eq!(v.data.docs.len(), 20);
    assert_eq!(v.data.groups.len(), 4);
    assert_eq!(v.data.links.len(), 38);
    assert!(v.complete);
    assert!(v.errors.is_empty());
    assert_eq!(v.data.unread, 0);
    // The report counts are the data's.
    let r = &v.report;
    assert_eq!((r.documents, r.links, r.groups), (20, 38, 4));
    assert_eq!(r.grouping, vec!["dir".to_string()]);
    assert_eq!(r.title, "Knowledge graph");
    assert!(r.text && r.findings.is_empty());
    assert_eq!(r.not_shown, NotShown::default());
}

/// The default grouping of `view-edge` (T010): `(top level)`, the literal `(no family)` folder as
/// an ordinary folder group, label fallbacks (FR-009), one link per pair and type,
/// intra-document references dropped, section references counted for their documents, incoming
/// = distinct sources, top ties by ID and `None` when all are 0, byte order of non-ASCII names.
#[test]
fn view_edge_default_grouping_matches_the_hand_written_view() {
    let v = view(&load_fixture("view-edge"));
    let want = read_json(&fixture_dir("view-edge").join("expected/view.json"));
    assert_matches(&projected(&v.data), &want, "view-edge");
    // The untyped document's `type.missing` hides nothing: complete, nothing not shown, and the
    // finding is still reported (lead decision for US1; the CLI exits 1 as `plumb graph`).
    assert!(v.complete);
    assert_eq!(v.data.not_shown, NotShown::default());
    let rules: Vec<(&str, &str)> = v
        .report
        .findings
        .iter()
        .map(|f| (f.rule.as_str(), f.path.as_str()))
        .collect();
    assert_eq!(rules, vec![("type.missing", "untyped.md")]);
}

/// A corpus with findings (US1 scenario 5): `validate-broken` has 25 files, of which 7 are not
/// file nodes of the graph (by hand: `misc/malformed.md` frontmatter.malformed,
/// `misc/no-frontmatter.md` frontmatter.missing, `misc/no-id.md` id.missing,
/// `misc/unsupported.md` frontmatter.unsupported, `procedures/bad-id.md` id.format,
/// `procedures/dup-a.md` and `procedures/dup-b.md` id.duplicate), and 10 declared references of
/// shown documents are kept out by findings: 8 in `procedures/refs.md` (lines 14, 18, 22, 26,
/// 30, 34, 38, 42: unknown-target, unknown-anchor, unknown-type, malformed, self,
/// deleted-target and two ambiguous-target) and 2 in `rules/markers.md` (line 15, the misplaced
/// `see-also def-invoice` marker; line 22, `requires reg-act#a2` under the heading `C` without
/// an anchor, anchor.required). Not counted: line 12's `<!-- plumb:requires -->` declares no
/// reference, and the references of the 7 files that are not shown. The report carries the
/// export's findings (the fixture's hand-written `expected-errors.json`).
#[test]
fn corpus_with_findings_counts_what_is_not_shown() {
    let v = view(&load_fixture("validate-broken"));
    assert_eq!(
        v.data.not_shown,
        NotShown {
            documents: 7,
            references: 10
        }
    );
    assert_eq!(v.report.not_shown, v.data.not_shown);
    assert!(!v.complete);
    assert_eq!(v.data.docs.len(), 18);
    for gone in [
        "misc/malformed.md",
        "misc/no-frontmatter.md",
        "misc/no-id.md",
        "misc/unsupported.md",
        "procedures/bad-id.md",
        "procedures/dup-a.md",
        "procedures/dup-b.md",
    ] {
        assert!(v.data.docs.iter().all(|d| d.path != gone), "{gone}");
    }
    let want = read_json(&fixture_dir("validate-broken").join("expected-errors.json"));
    let key = |f: &Value| {
        (
            f["rule"].as_str().unwrap().to_string(),
            f["path"].as_str().unwrap().to_string(),
            f["line"].as_u64().unwrap(),
            f["value"].as_str().unwrap().to_string(),
        )
    };
    let mut want: Vec<_> = want.as_array().unwrap().iter().map(key).collect();
    let mut got: Vec<_> = v
        .report
        .findings
        .iter()
        .map(|f| key(&serde_json::to_value(f).unwrap()))
        .collect();
    want.sort();
    got.sort();
    assert_eq!(got, want);
    assert_eq!(v.report.findings.len(), 36);
}

/// Lead decision (US1): the root folder's group is identified by (`dir`, the empty folder), so a
/// real folder named `(top level)` is a second, different group with the same display name.
/// Groups with equal name and key are ordered by value: the root (empty) first.
#[test]
fn a_folder_named_top_level_is_not_the_root_group() {
    let schema = std::fs::read_to_string(fixture_dir("view-edge").join("plumb.toml")).unwrap();
    let mut corpus = Corpus::new(parse_schema(&schema).unwrap());
    let doc = |id: &str, title: &str, refs: &str| {
        format!("---\nid: {id}\ntype: note\ntitle: {title}\n{refs}---\n\nText.\n")
    };
    corpus.insert_file(
        RelPath::new("root.md").unwrap(),
        &doc(
            "note-root",
            "At the root",
            "refs:\n  see-also:\n    - note-inner\n",
        ),
    );
    corpus.insert_file(
        RelPath::new("(top level)/inner.md").unwrap(),
        &doc("note-inner", "In the folder", ""),
    );
    let v = view(&corpus);
    let groups: Vec<(&str, &str, Vec<&str>)> = v
        .data
        .groups
        .iter()
        .map(|g| {
            (
                g.key.as_str(),
                g.name.as_str(),
                g.members
                    .iter()
                    .map(|&m| v.data.docs[m as usize].path.as_str())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        groups,
        vec![
            ("dir", "(top level)", vec!["root.md"]),
            ("dir", "(top level)", vec!["(top level)/inner.md"]),
        ]
    );
    // Documents in path order: `(` (0x28) sorts before `r`.
    assert_eq!(v.data.docs[0].path, "(top level)/inner.md");
    assert_eq!(v.data.docs[0].group, 1);
    assert_eq!(v.data.docs[1].group, 0);
    // The link crosses the two groups, so it is a group link.
    assert_eq!(v.data.group_links, vec![[0, 1, 1]]);
}

/// An empty corpus: an empty view, complete.
#[test]
fn empty_corpus_is_an_empty_view() {
    let schema = std::fs::read_to_string(fixture_dir("view-edge").join("plumb.toml")).unwrap();
    let v = view(&Corpus::new(parse_schema(&schema).unwrap()));
    assert!(v.data.docs.is_empty() && v.data.groups.is_empty() && v.data.links.is_empty());
    assert!(v.complete);
    assert_eq!(v.report.documents, 0);
}

/// The configured title (`[view] title`) is the view's title (`view-nist`).
#[test]
fn configured_title_is_used() {
    let v = view(&load_fixture("view-nist"));
    assert_eq!(v.data.title, "Control catalogue");
    assert_eq!(v.report.title, "Control catalogue");
}

/// Lead ruling (review r1): references are counted only for shown documents; a document that
/// is not shown counts once as a document, its references not at all. A reference marker the
/// parser ignores (misplaced: not directly under a heading) counts.
#[test]
fn not_shown_counts_references_of_shown_documents_only() {
    let schema = std::fs::read_to_string(fixture_dir("view-edge").join("plumb.toml")).unwrap();
    let mut corpus = Corpus::new(parse_schema(&schema).unwrap());
    // No `id`: not shown; its frontmatter reference to a missing document is not counted.
    corpus.insert_file(
        RelPath::new("a.md").unwrap(),
        "---\ntype: note\ntitle: A\nrefs:\n  see-also:\n    - note-nowhere\n---\n\nText.\n",
    );
    // Shown, with one misplaced reference marker (after a paragraph).
    corpus.insert_file(
        RelPath::new("b.md").unwrap(),
        "---\nid: note-b\ntype: note\ntitle: B\n---\n\n## Part\n<!-- plumb:anchor part -->\n\nText.\n<!-- plumb:see-also note-c -->\n",
    );
    corpus.insert_file(
        RelPath::new("c.md").unwrap(),
        "---\nid: note-c\ntype: note\ntitle: C\n---\n\nText.\n",
    );
    let v = view(&corpus);
    assert_eq!(
        v.data.not_shown,
        NotShown {
            documents: 1,
            references: 1
        }
    );
    assert!(v.data.links.is_empty());
}
