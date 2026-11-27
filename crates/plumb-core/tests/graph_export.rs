//! US9 (T110): `graph` export against hand-written expectations, golden envelopes and
//! determinism. `expected-graph.json` holds `complete`, `nodes`, `edges` and `cycles`, derived by
//! hand from the fixture files (impact-graph also from its README); findings of the incomplete
//! case are compared with the fixture's hand-written `expected-errors.json`.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::Corpus;
use plumb_core::export::export;
use plumb_core::output::Envelope;
use serde_json::{Value, json};

fn expected(name: &str) -> Value {
    let text = std::fs::read_to_string(fixture_dir(name).join("expected-graph.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// `complete`, `nodes`, `edges` and `cycles` of the export, as JSON.
fn exported(corpus: &Corpus) -> (Value, Value) {
    let e = export(corpus);
    let result = serde_json::to_value(&e.result).unwrap();
    let got = json!({
        "complete": e.complete,
        "nodes": result["nodes"],
        "edges": result["edges"],
        "cycles": result["cycles"],
    });
    (got, result)
}

/// Scenario 1: every file and anchored section is a node, every declared reference an edge with
/// type, class and source location; containment is in `parent`, not an edge.
#[test]
fn clean_corpus_exports_the_full_graph() {
    let (got, result) = exported(&load_fixture("impact-graph"));
    assert_eq!(got, expected("impact-graph"));
    assert_eq!(result["findings"], json!([]));
}

/// Scenario 2: with validation errors the export is marked incomplete and the errors are
/// reported (the findings, exactly as `validate` reports them).
#[test]
fn corpus_with_errors_is_incomplete_and_reports_them() {
    let (got, result) = exported(&load_fixture("validate-broken"));
    assert_eq!(got, expected("validate-broken"));
    let key = |f: &Value| {
        (
            f["rule"].as_str().unwrap().to_string(),
            f["path"].as_str().unwrap().to_string(),
            f["line"].as_u64().unwrap(),
            f["value"].as_str().unwrap().to_string(),
            f.get("suggestion")
                .and_then(Value::as_str)
                .map(str::to_string),
        )
    };
    let text = std::fs::read_to_string(fixture_dir("validate-broken").join("expected-errors.json"))
        .unwrap();
    let want: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut want: Vec<_> = want.iter().map(key).collect();
    let mut have: Vec<_> = result["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(key)
        .collect();
    want.sort();
    have.sort();
    assert_eq!(have, want);
}

/// A corpus whose only problem is a finding (no input error) is still incomplete.
#[test]
fn findings_alone_make_the_export_incomplete() {
    let mut c = Corpus::new(
        plumb_core::schema::parse_schema(
            &std::fs::read_to_string(fixture_dir("impact-graph").join("plumb.toml")).unwrap(),
        )
        .unwrap(),
    );
    c.insert_file(
        plumb_core::model::RelPath::new("rules/a.md").unwrap(),
        "---\nid: rule-a\ntype: rule\ntitle: A\nrefs:\n  requires:\n    - rule-b\n---\n# A\n",
    );
    let e = export(&c);
    assert!(!e.complete);
    assert!(e.errors.is_empty());
    assert_eq!(e.result.findings.len(), 1);
    assert_eq!(e.result.nodes.len(), 1);
    assert!(e.result.edges.is_empty());
}

#[test]
fn golden_graph_clean() {
    let e = export(&load_fixture("impact-graph"));
    let env = Envelope::new("graph", e.complete, &e.result, vec![]);
    insta::assert_snapshot!("graph_clean", env.to_json());
}

#[test]
fn golden_graph_incomplete() {
    let e = export(&load_fixture("validate-broken"));
    let env = Envelope::new("graph", e.complete, &e.result, vec![]);
    insta::assert_snapshot!("graph_incomplete", env.to_json());
}

/// The export does not depend on the order in which files were added.
#[test]
fn export_is_independent_of_input_order() {
    for name in ["impact-graph", "validate-broken"] {
        let c = load_fixture(name);
        let mut reversed = Corpus::new(c.schema.clone());
        reversed.lock = c.lock.clone();
        for (p, s) in c.files().iter().rev() {
            reversed.insert_file(p.clone(), s);
        }
        let a = serde_json::to_string(&export(&c).result).unwrap();
        let b = serde_json::to_string(&export(&reversed).result).unwrap();
        assert_eq!(a, b, "{name}");
    }
}

/// 003 T008 (data-model.md `ExportNode.fields`, research R10): file nodes carry their declared
/// fields and the terms field, as written, in field-name byte order (list fields as arrays);
/// section nodes have `null`; undeclared keys and values that are neither a scalar nor a list of
/// scalars are omitted. Expectations written by hand from the files below.
#[test]
fn file_nodes_carry_declared_fields() {
    let schema = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/schema/plumb.toml"),
    )
    .unwrap()
    .replace(
        "[doc_types.rule.fields.title]",
        "[doc_types.rule.fields.tags]\ndescription = \"Tags.\"\nkind = \"string-list\"\n[doc_types.rule.fields.owner]\ndescription = \"Owner.\"\nkind = \"string\"\n[doc_types.rule.fields.title]",
    );
    let mut c = Corpus::new(plumb_core::schema::parse_schema(&schema).unwrap());
    let files = [
        (
            "rules/a.md",
            "---\nid: rule-a\ntype: rule\ntitle: A\ntags:\n  - x\n  - y\nowner: finance\nextra: z\n---\n# A\n\n## S\n<!-- plumb:anchor s -->\n\nText.\n",
        ),
        (
            "rules/b.md",
            "---\nid: rule-b\ntype: rule\ntitle:\ntags: solo\nowner:\n  name: x\n---\n# B\n",
        ),
        (
            "definitions/d.md",
            "---\nid: def-d\ntype: definition\ntitle: D\ndefines:\n  - alpha\n---\n# D\n",
        ),
        (
            "misc/u.md",
            "---\nid: def-u\ntype: glossary\ntitle: U\ndefines:\n  - beta\n---\n# U\n",
        ),
    ];
    for (p, t) in files {
        c.insert_file(plumb_core::model::RelPath::new(p).unwrap(), t);
    }
    let e = export(&c);
    let got: Vec<(String, Value)> = e
        .result
        .nodes
        .iter()
        .map(|n| {
            (
                n.address.to_string(),
                serde_json::to_value(n).unwrap()["fields"].clone(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "def-d".to_string(),
                json!({"defines": ["alpha"], "title": "D"})
            ),
            ("def-u".to_string(), json!({"defines": ["beta"]})),
            (
                "rule-a".to_string(),
                json!({"owner": "finance", "tags": ["x", "y"], "title": "A"})
            ),
            ("rule-a#s".to_string(), Value::Null),
            ("rule-b".to_string(), json!({"tags": "solo"})),
        ]
    );
    // Key order in the serialized JSON is field-name byte order.
    let text = serde_json::to_string(&e.result.nodes).unwrap();
    assert!(
        text.contains(r#""fields":{"owner":"finance","tags":["x","y"],"title":"A"}"#),
        "{text}"
    );
}
