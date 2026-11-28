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

// ---------------------------------------------------------------------------------------------
// US5 (T050): `[view]` grouping, exclusion and hidden reference types
// ---------------------------------------------------------------------------------------------

/// `view-edge` with `variants/<name>.toml` as its `plumb.toml` (README "Variants").
fn edge_variant(name: &str) -> Corpus {
    let mut files = common::layered_files("view-edge", None);
    let variant = files[&format!("variants/{name}.toml")].clone();
    files.insert("plumb.toml".to_string(), variant);
    common::corpus_from_files(&files)
}

/// The report's `[view]` parts, as JSON: `excluded`, `hidden_ref_types`, `ungrouped`.
fn report_view_parts(v: &View) -> Value {
    json!({
        "excluded": v.report.excluded,
        "hidden_ref_types": v.report.hidden_ref_types,
        "ungrouped": v.report.ungrouped,
    })
}

/// The data's own consistency rules (data-model.md "Validation rules"): every document in
/// exactly one group, no empty group, links between shown documents only, incoming = distinct
/// sources, group link weights = the links between different groups, and the layout input is
/// exactly the shown documents and links.
fn assert_consistent(d: &ViewData, what: &str) {
    let mut seen = vec![0; d.docs.len()];
    for (gi, g) in d.groups.iter().enumerate() {
        assert!(!g.members.is_empty(), "{what}: empty group {}", g.name);
        for &m in &g.members {
            seen[m as usize] += 1;
            assert_eq!(d.docs[m as usize].group, gi as u32, "{what}");
        }
    }
    assert!(seen.iter().all(|&n| n == 1), "{what}: membership {seen:?}");
    for (i, doc) in d.docs.iter().enumerate() {
        let sources: std::collections::BTreeSet<u32> = d
            .links
            .iter()
            .filter(|l| l.t == i as u32)
            .map(|l| l.s)
            .collect();
        assert_eq!(doc.incoming as usize, sources.len(), "{what}: {}", doc.id);
    }
    let crossing = d
        .links
        .iter()
        .filter(|l| d.docs[l.s as usize].group != d.docs[l.t as usize].group)
        .count() as u32;
    assert_eq!(
        d.group_links.iter().map(|g| g[2]).sum::<u32>(),
        crossing,
        "{what}"
    );
    let input = plumb_core::view::layout_input(d);
    assert_eq!(input.docs.len(), d.docs.len(), "{what}");
    assert_eq!(input.links.len(), d.links.len(), "{what}");
    assert_eq!(input.groups, d.groups.len(), "{what}");
    assert_eq!(input.group_links, d.group_links, "{what}");
}

/// SC-005 (US5 scenario 1): `view-nist` with `group_by = ["family", "dir"]` and
/// `exclude = [{ field = "status", eq = "withdrawn" }]`: groups `QX` (10) and `WK` (9), 5
/// withdrawn documents hidden with their links, 23 links, group link weight 3, the title
/// (hand-written `tests/fixtures/view-nist/expected/view.json`, T009).
#[test]
fn view_nist_matches_the_hand_written_view() {
    let v = view(&load_fixture("view-nist"));
    let want = read_json(&fixture_dir("view-nist").join("expected/view.json"));
    assert_matches(&projected(&v.data), &want, "view-nist");
    assert_consistent(&v.data, "view-nist");
    let r = &v.report;
    assert_eq!((r.documents, r.links, r.groups), (19, 23, 2));
    assert_eq!(r.grouping, vec!["family".to_string(), "dir".to_string()]);
    assert_eq!(r.title, "Control catalogue");
    assert_eq!(
        report_view_parts(&v),
        json!({
            "excluded": { "documents": 5, "by": [
                { "field": "status", "op": "=", "value": "withdrawn", "documents": 5 }
            ] },
            "hidden_ref_types": [],
            "ungrouped": [],
        })
    );
    assert!(v.complete);
    assert_eq!(v.data.not_shown, NotShown::default());
    // The withdrawn documents are nowhere in the data.
    for gone in [
        "enh-qx-19-2",
        "enh-qx-21-1",
        "ctl-qx-21",
        "enh-wk-40-9",
        "enh-wk-70-1",
    ] {
        assert!(v.data.docs.iter().all(|d| d.id != gone), "{gone}");
    }
}

/// Every `view-edge` variant against its hand-written expectation (README "Variants"), with
/// the report's `excluded`, `hidden_ref_types` and `ungrouped` written by hand from the same
/// tables.
#[test]
fn view_edge_variants_match_the_hand_written_views() {
    let none = json!({ "documents": 0, "by": [] });
    let cases = [
        // `(no type)` holds the untyped document.
        (
            "type",
            json!({ "excluded": none, "hidden_ref_types": [],
                    "ungrouped": [{ "key": "type", "group": "(no type)", "documents": 1 }] }),
        ),
        // The explicit `(no family)` group (47) is not the folder `(no family)/`.
        (
            "family",
            json!({ "excluded": none, "hidden_ref_types": [],
                    "ungrouped": [{ "key": "family", "group": "(no family)", "documents": 47 }] }),
        ),
        // Fallback to `dir`: nothing ungrouped.
        (
            "family-dir",
            json!({ "excluded": none, "hidden_ref_types": [], "ungrouped": [] }),
        ),
        // `ne` holds when the field is missing.
        (
            "exclude-ne",
            json!({ "excluded": { "documents": 49, "by": [
                        { "field": "status", "op": "!=", "value": "active", "documents": 49 }] },
                    "hidden_ref_types": [], "ungrouped": [] }),
        ),
        // A list field containing the value; `Ärger/target` matches both selectors: once in
        // `documents`, once in each `by` entry.
        (
            "list-field",
            json!({ "excluded": { "documents": 3, "by": [
                        { "field": "tags", "op": "=", "value": "core", "documents": 3 },
                        { "field": "status", "op": "=", "value": "retired", "documents": 1 }] },
                    "hidden_ref_types": [], "ungrouped": [] }),
        ),
        // `see-also` links removed from links, incoming counts, tops and group weights.
        (
            "hide-ref-types",
            json!({ "excluded": none, "hidden_ref_types": ["see-also"], "ungrouped": [] }),
        ),
        // Every document excluded: the empty view.
        (
            "all-excluded",
            json!({ "excluded": { "documents": 52, "by": [
                        { "field": "status", "op": "!=", "value": "archived", "documents": 52 }] },
                    "hidden_ref_types": [], "ungrouped": [] }),
        ),
    ];
    for (name, report) in cases {
        let v = view(&edge_variant(name));
        let want = read_json(&fixture_dir("view-edge").join(format!("expected/{name}.json")));
        assert_matches(&projected(&v.data), &want, name);
        assert_consistent(&v.data, name);
        assert_eq!(report_view_parts(&v), report, "{name}: report");
        let r = &v.report;
        assert_eq!(
            (r.documents, r.links, r.groups),
            (
                v.data.docs.len() as u32,
                v.data.links.len() as u32,
                v.data.groups.len() as u32
            ),
            "{name}"
        );
        assert_eq!(r.grouping, v.data.grouping, "{name}");
        // The excluded counts are the data's `hidden` ones.
        assert_eq!(json!(r.excluded.by), json!(v.data.hidden.by), "{name}");
        assert_eq!(r.excluded.documents, v.data.hidden.documents, "{name}");
        assert_eq!(r.hidden_ref_types, v.data.hidden.ref_types, "{name}");
        // Hiding never makes the view incomplete: the one finding hides nothing.
        assert!(v.complete, "{name}");
        assert_eq!(v.data.not_shown, NotShown::default(), "{name}");
    }
}

/// Hidden reference types are gone from the layout input too (clarification Q3): the same
/// corpus without `see-also` lays out from 9 links, not 16, and its incoming counts give the
/// dot radii (`r = 2 + 1.4 · sqrt(incoming)`).
#[test]
fn hidden_reference_types_are_not_in_the_layout_input() {
    let v = view(&edge_variant("hide-ref-types"));
    let input = plumb_core::view::layout_input(&v.data);
    assert_eq!(input.links.len(), 9);
    assert!(v.data.links.iter().all(|l| l.ref_type != "see-also"));
    let keeper = v
        .data
        .docs
        .iter()
        .find(|d| d.id == "guide-zoo-keeper")
        .unwrap();
    assert_eq!((keeper.incoming, keeper.r), (0, 2.0));
    let index = v.data.docs.iter().find(|d| d.id == "guide-index").unwrap();
    // 2 + 1.4 · sqrt(2) = 3.979…, rounded to 0.1.
    assert_eq!((index.incoming, index.r), (2, 4.0));
}

/// A document matching an `exclude` selector is gone together with its references, also the
/// ones from shown documents to it; a shown document's reference to an excluded one is not a
/// "not shown" reference (it is hidden by configuration, not kept out by a finding).
#[test]
fn excluded_documents_take_their_links_but_are_not_not_shown() {
    let v = view(&edge_variant("list-field"));
    let ids: Vec<&str> = v.data.docs.iter().map(|d| d.id.as_str()).collect();
    for gone in ["guide-zeta-source", "guide-aerger-target", "note-end"] {
        assert!(!ids.contains(&gone), "{gone}");
    }
    // `guide-zoo-keeper` → `note-end` (uses-term) was a link; it is gone, and keeper is shown.
    assert!(ids.contains(&"guide-zoo-keeper"));
    assert_eq!(v.data.not_shown, NotShown::default());
    assert!(v.complete);
}

/// Group identity is (key, value): a field value equal to a folder's name is another group,
/// and a field value literally `(no family)` is not the explicit `(no family)` group. Groups
/// with equal name and key are ordered by value, the explicit group first.
#[test]
fn group_identity_is_key_and_value() {
    let schema = std::fs::read_to_string(fixture_dir("view-edge").join("plumb.toml")).unwrap()
        + "\n[view]\ngroup_by = \"family\"\n";
    let mut corpus = Corpus::new(parse_schema(&schema).unwrap());
    let doc = |id: &str, family: Option<&str>| {
        let f = family.map_or(String::new(), |f| format!("family: \"{f}\"\n"));
        format!("---\nid: {id}\ntype: guide\ntitle: {id}\n{f}---\n\nText.\n")
    };
    corpus.insert_file(RelPath::new("a.md").unwrap(), &doc("guide-a", None));
    corpus.insert_file(
        RelPath::new("b.md").unwrap(),
        &doc("guide-b", Some("(no family)")),
    );
    // An empty family does not apply (only a non-empty string does).
    corpus.insert_file(RelPath::new("c.md").unwrap(), &doc("guide-c", Some("")));
    let v = view(&corpus);
    let groups: Vec<(&str, &str, bool, Vec<&str>)> = v
        .data
        .groups
        .iter()
        .map(|g| {
            (
                g.key.as_str(),
                g.name.as_str(),
                g.explicit,
                g.members
                    .iter()
                    .map(|&m| v.data.docs[m as usize].id.as_str())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        groups,
        vec![
            ("family", "(no family)", true, vec!["guide-a", "guide-c"]),
            ("family", "(no family)", false, vec!["guide-b"]),
        ]
    );
    assert_eq!(
        json!(v.report.ungrouped),
        json!([{ "key": "family", "group": "(no family)", "documents": 2 }])
    );
}

/// The not-shown count is about findings (FR-031), exclusion about configuration (FR-013): a
/// broken reference of an excluded document is not counted as a reference not shown (the
/// document is not shown, by configuration), while the same reference in a shown document is.
#[test]
fn broken_references_of_excluded_documents_are_not_counted() {
    let base = std::fs::read_to_string(fixture_dir("view-edge").join("plumb.toml")).unwrap();
    let doc = |id: &str, status: &str| {
        format!(
            "---\nid: {id}\ntype: guide\ntitle: {id}\nstatus: {status}\nrefs:\n  see-also:\n    - note-nowhere\n---\n\nText.\n"
        )
    };
    let run = |view_table: &str| {
        let mut corpus =
            Corpus::new(parse_schema(&format!("{base}\n[view]\n{view_table}\n")).unwrap());
        corpus.insert_file(RelPath::new("a.md").unwrap(), &doc("guide-a", "retired"));
        corpus.insert_file(RelPath::new("b.md").unwrap(), &doc("guide-b", "active"));
        view(&corpus)
    };
    let v = run("exclude = [{ field = \"status\", eq = \"retired\" }]");
    assert_eq!(
        v.data.not_shown,
        NotShown {
            documents: 0,
            references: 1
        }
    );
    assert_eq!(v.data.hidden.documents, 1);
    let v = run("title = \"All\"");
    assert_eq!(
        v.data.not_shown,
        NotShown {
            documents: 0,
            references: 2
        }
    );
}

/// Lead ruling (US5): a field value that is empty or whitespace-only after trimming does not
/// apply, so the next key groups the document (here `dir`), or the `(no …)` group when none is
/// left; any other value names its group as written, untrimmed.
#[test]
fn blank_field_values_fall_through_to_the_next_key() {
    let base = std::fs::read_to_string(fixture_dir("view-edge").join("plumb.toml")).unwrap();
    let doc = |id: &str, family: &str| {
        format!("---\nid: {id}\ntype: guide\ntitle: {id}\nfamily: \"{family}\"\n---\n\nText.\n")
    };
    let run = |group_by: &str| {
        let mut corpus =
            Corpus::new(parse_schema(&format!("{base}\n[view]\ngroup_by = {group_by}\n")).unwrap());
        corpus.insert_file(
            RelPath::new("x/blank.md").unwrap(),
            &doc("guide-blank", "   "),
        );
        corpus.insert_file(RelPath::new("x/tab.md").unwrap(), &doc("guide-tab", "\\t"));
        corpus.insert_file(
            RelPath::new("y/spaced.md").unwrap(),
            &doc("guide-spaced", " Basis "),
        );
        let v = view(&corpus);
        v.data
            .groups
            .iter()
            .map(|g| {
                (
                    g.key.clone(),
                    g.name.clone(),
                    g.explicit,
                    g.members
                        .iter()
                        .map(|&m| v.data.docs[m as usize].id.clone())
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>()
    };
    let s = |x: &str| x.to_string();
    assert_eq!(
        run("[\"family\", \"dir\"]"),
        vec![
            (s("family"), s(" Basis "), false, vec![s("guide-spaced")]),
            (
                s("dir"),
                s("x"),
                false,
                vec![s("guide-blank"), s("guide-tab")]
            ),
        ]
    );
    assert_eq!(
        run("\"family\""),
        vec![
            (s("family"), s(" Basis "), false, vec![s("guide-spaced")]),
            (
                s("family"),
                s("(no family)"),
                true,
                vec![s("guide-blank"), s("guide-tab")]
            ),
        ]
    );
}

// ---------------------------------------------------------------------------------------------
// US4 (T045): untrusted text stays data (FR-032, FR-033, SC-008; contracts/html.md "Safety")
// ---------------------------------------------------------------------------------------------

/// The data block of `d` parsed back as JSON, after the checks that it cannot end the
/// `<script>` element it is embedded in: no `<` at all (so no `</script` and no `<!--`).
fn data_block_round_trip(d: &ViewData, what: &str) -> Value {
    let block = plumb_core::view::data::data_block(d);
    assert!(!block.contains('<'), "{what}: `<` in the data block");
    assert!(!block.contains('>'), "{what}: `>` in the data block");
    assert!(!block.contains('&'), "{what}: `&` in the data block");
    assert!(
        !block.to_ascii_lowercase().contains("</script"),
        "{what}: `</script` in the data block"
    );
    serde_json::from_str(&block).unwrap()
}

/// Every string of a JSON value, depth first.
fn strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
        Value::Object(o) => o.values().for_each(|x| strings(x, out)),
        _ => {}
    }
}

/// T045 on `tests/fixtures/view-hostile/` (its README, written by hand): the view data matches
/// `expected/view.json`; the data block holds no `<`, `>` or `&` and parses back to the hostile
/// strings exactly as written; every body is the block tree of the README's "Displayed" column
/// (raw HTML as literal text, links as their text, images as their alt text, no destination or
/// source, every HTML comment and so every plumb marker removed, the marker inside the fence
/// kept as code).
#[test]
fn hostile_text_stays_data() {
    let v = view(&load_fixture("view-hostile"));
    let want = read_json(&fixture_dir("view-hostile").join("expected/view.json"));
    assert_matches(&projected(&v.data), &want, "view-hostile");
    assert!(v.complete);

    let back = data_block_round_trip(&v.data, "view-hostile");
    let doc = |id: &str| {
        back["docs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["id"] == id)
            .unwrap_or_else(|| panic!("{id}"))
            .clone()
    };
    // Titles and field values, verbatim (README "Hostile strings in titles and field values").
    let fields = |id: &str| doc(id)["fields"].clone();
    let breakout = doc("rule-script-breakout");
    assert_eq!(
        breakout["label"],
        "</script><script>window.__pwned=1</script>"
    );
    assert_eq!(
        breakout["path"],
        "Rules & 'Notes' #1 %ü/Café & 'Plan' #2 %ß.md"
    );
    assert_eq!(
        fields("rule-script-breakout"),
        json!([
            ["owner", "<img src=x onerror=\"window.__pwned=1\">"],
            ["status", "R&D <b>beta</b> 'x' #1"],
            ["title", "</script><script>window.__pwned=1</script>"]
        ])
    );
    assert_eq!(
        doc("rule-script-tag")["label"],
        "<script>window.__pwned=1</script>"
    );
    assert_eq!(
        fields("rule-script-tag"),
        json!([
            ["owner", "\"Bob\" & 'Alice' <b>"],
            ["status", "active"],
            ["title", "<script>window.__pwned=1</script>"]
        ])
    );
    assert_eq!(
        fields("src-img"),
        json!([
            ["owner", "</script><script>window.__pwned=1</script>"],
            ["tags", ["<svg onload=window.__pwned=1>", "&amp; &lt;"]],
            ["title", "<img src=x onerror=\"window.__pwned=1\">"]
        ])
    );
    assert_eq!(
        fields("src-svg"),
        json!([["title", "<svg onload=window.__pwned=1>"]])
    );
    assert_eq!(
        doc("src-entities")["label"],
        "Tom &amp; Jerry &lt;b&gt; \"double\" 'single'"
    );
    assert_eq!(
        doc("src-entities")["path"],
        "sources/Ünïcödé & 'Quote' #3 %.md"
    );
    assert_eq!(
        fields("src-entities"),
        json!([
            ["owner", "Ünïcödé & 'Quote' #3 %"],
            ["title", "Tom &amp; Jerry &lt;b&gt; \"double\" 'single'"]
        ])
    );
    assert_eq!(back["groups"][0]["name"], "Rules & 'Notes' #1 %ü");

    // Bodies (README "Hostile strings in headings and bodies"), in the serialized form of
    // data-model.md `Block`/`Inline`. The level-1 heading is omitted.
    let t = |s: &str| json!(["t", s]);
    let p = |s: &str| json!(["p", [t(s)]]);
    let h2 = |s: &str| json!(["h", 2, [t(s)]]);
    let item = |s: &str| json!([p(s)]);
    let bodies = [
        (
            "rule-script-breakout",
            json!([
                p("Paragraph with <script>window.__pwned=1</script> inline and click as a link."),
                h2("<img src=x onerror=\"window.__pwned=1\">"),
                [
                    "ul",
                    [
                        item("list item <svg onload=window.__pwned=1>"),
                        item("autolink javascript:window.__pwned=1"),
                        item("image x")
                    ]
                ],
                p("<div onclick=\"window.__pwned=1\"><b>raw div block</b></div>"),
                p("<script>window.__pwned=1</script>"),
                [
                    "pre",
                    "<script>window.__pwned=1</script>\n<img src=x onerror=\"window.__pwned=1\">\n<!-- plumb:requires src-svg -->"
                ]
            ]),
        ),
        (
            "rule-script-tag",
            json!([
                h2("</script><script>window.__pwned=1</script>"),
                p("Entities in text: Tom & Jerry <b> and \"double\" 'single' quotes."),
                [
                    "p",
                    [
                        t("Inline code: "),
                        ["code", "<script>window.__pwned=1</script>"],
                        t(" and "),
                        ["code", "&amp; &lt;"],
                        t(".")
                    ]
                ],
                [
                    "ol",
                    [
                        item("first <img src=x onerror=\"window.__pwned=1\">"),
                        item("second click")
                    ]
                ]
            ]),
        ),
        (
            "src-img",
            json!([
                h2("x"),
                [
                    "p",
                    [
                        ["em", [t("Emphasis <script>window.__pwned=1</script>")]],
                        t(" and "),
                        ["strong", [t("strong <svg onload=window.__pwned=1>")]],
                        t(".")
                    ]
                ],
                [
                    "pre",
                    "<script>window.__pwned=1</script> in an indented code block"
                ]
            ]),
        ),
        (
            "src-svg",
            json!([
                h2("click"),
                p("<svg onload=window.__pwned=1> <circle r=\"1\"/> </svg>"),
                p("Autolink javascript:window.__pwned=1 in a paragraph.")
            ]),
        ),
        (
            "src-entities",
            json!([
                h2("Tom & Jerry <b> \"double\" 'single'"),
                p("Body text with an image x and a link click.")
            ]),
        ),
    ];
    for (id, want) in &bodies {
        assert_eq!(&doc(id)["body"], want, "{id}: body");
    }

    // No link destination or image source anywhere in the data: the only `javascript:` text is
    // the two autolinks' own text; no plumb marker in any body (the one in the fence is code).
    let mut all = Vec::new();
    strings(&back, &mut all);
    let js: Vec<&String> = all.iter().filter(|s| s.contains("javascript:")).collect();
    assert_eq!(
        js,
        vec![
            "autolink javascript:window.__pwned=1",
            "Autolink javascript:window.__pwned=1 in a paragraph."
        ],
        "javascript: only as autolink text"
    );
    for d in back["docs"].as_array().unwrap() {
        let mut texts = Vec::new();
        strings(&d["body"], &mut texts);
        let markers: Vec<&String> = texts.iter().filter(|s| s.contains("plumb:")).collect();
        let fenced = "<script>window.__pwned=1</script>\n<img src=x onerror=\"window.__pwned=1\">\n<!-- plumb:requires src-svg -->";
        assert!(
            markers.iter().all(|s| s.as_str() == fenced),
            "{}: plumb marker in the body: {markers:?}",
            d["id"]
        );
    }
}

/// T045: folder and file names with `<script>`-like text and quotes (which cannot be committed
/// on every CI platform, so they exist here only in memory): the data block still holds no `<`
/// and gives the names back exactly; the group is the folder, named as written.
#[test]
fn hostile_path_names_stay_data() {
    let schema = std::fs::read_to_string(fixture_dir("view-edge").join("plumb.toml")).unwrap();
    let mut corpus = Corpus::new(parse_schema(&schema).unwrap());
    // `/` separates folders, so the names hold no closing tag.
    let folder = "<script>window.__pwned=1<b onclick=\"window.__pwned=1\"> \"a\" 'b'";
    let file = format!("{folder}/<img src=x onerror=\"window.__pwned=1\"> 'q'.md");
    corpus.insert_file(
        RelPath::new(&file).unwrap(),
        "---\nid: note-path\ntype: note\ntitle: Path\n---\n\nText.\n",
    );
    let v = view(&corpus);
    let back = data_block_round_trip(&v.data, "hostile path names");
    assert_eq!(back["docs"][0]["path"], file.as_str());
    assert_eq!(back["groups"][0]["key"], "dir");
    assert_eq!(back["groups"][0]["name"], folder);
}

/// US7 (T061, FR-034, data-model.md): with `text: false` every `ViewDoc.body` is `None` and
/// `ViewData.text` / `ViewReport.text` are false; with `text: true` every document of the
/// invoicing fixture has a body (each file has text below its frontmatter). Nothing else of the
/// view changes.
#[test]
fn no_text_leaves_every_body_out() {
    for name in ["invoicing", "view-edge", "view-nist"] {
        let corpus = load_fixture(name);
        let with = build(&corpus, &ViewInput { text: true });
        let without = build(&corpus, &ViewInput { text: false });
        assert!(with.data.text && with.report.text, "{name}");
        assert!(!without.data.text && !without.report.text, "{name}");
        assert!(!without.data.docs.is_empty(), "{name}");
        assert!(
            without.data.docs.iter().all(|d| d.body.is_none()),
            "{name}: a body was kept"
        );
        // Apart from the bodies and the flag, the same view.
        let mut stripped = with.data.clone();
        stripped.text = false;
        for d in &mut stripped.docs {
            d.body = None;
        }
        assert_eq!(stripped, without.data, "{name}");
    }
    let with = build(&load_fixture("invoicing"), &ViewInput { text: true });
    assert!(with.data.docs.iter().all(|d| d.body.is_some()));
}

/// Review fix (polish): a hidden reference type is removed entirely (FR-014, as an excluded
/// document is for FR-013), so its references are not counted as not shown even when a
/// finding would have kept them out: neither a broken frontmatter reference nor one under a
/// heading without an anchor. A broken reference of a type that is not hidden still counts.
#[test]
fn references_of_hidden_types_are_not_counted_as_not_shown() {
    let base = std::fs::read_to_string(fixture_dir("view-edge").join("plumb.toml")).unwrap();
    let run = |view_table: &str| {
        let mut corpus =
            Corpus::new(parse_schema(&format!("{base}\n[view]\n{view_table}\n")).unwrap());
        corpus.insert_file(
            RelPath::new("notes/a.md").unwrap(),
            "---\nid: note-a\ntype: note\ntitle: A\nrefs:\n  see-also:\n    - note-nowhere\n  requires:\n    - note-gone\n---\n\nText.\n\n## Loose\n<!-- plumb:see-also note-b -->\n\nMore.\n",
        );
        corpus.insert_file(
            RelPath::new("notes/b.md").unwrap(),
            "---\nid: note-b\ntype: note\ntitle: B\n---\n\nText.\n",
        );
        view(&corpus)
    };
    // Not hidden: the two broken references and the one under the heading without an anchor.
    let v = run("title = \"All\"");
    assert_eq!(
        v.data.not_shown,
        NotShown {
            documents: 0,
            references: 3
        }
    );
    assert!(!v.complete);
    // `see-also` hidden: only the broken `requires` reference is left.
    let v = run("hide_ref_types = [\"see-also\"]");
    assert_eq!(
        v.data.not_shown,
        NotShown {
            documents: 0,
            references: 1
        }
    );
    assert_eq!(v.report.not_shown, v.data.not_shown);
    // Both hidden: nothing is missing from the view.
    let v = run("hide_ref_types = [\"see-also\", \"requires\"]");
    assert_eq!(v.data.not_shown, NotShown::default());
    assert!(v.complete);
}
