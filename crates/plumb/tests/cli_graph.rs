//! `plumb graph` through the CLI layer (US9, T112): JSON envelope, text summary and exit codes
//! (0 complete; 1 when findings make the export incomplete; 5 on input errors; 3 on schema
//! errors). Counts are hand-derived from the fixtures' expected-graph.json.

mod common;

use common::{assert_deterministic, fixture_dir, run_cli};
use plumb::fs::WalkdirLister;

#[test]
fn clean_corpus_exits_0_with_complete_export() {
    let out = run_cli(
        &["--format", "json", "graph"],
        &fixture_dir("impact-graph"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["command"], "graph");
    assert_eq!(v["complete"], true);
    assert_eq!(v["result"]["nodes"].as_array().unwrap().len(), 18);
    assert_eq!(v["result"]["edges"].as_array().unwrap().len(), 13);
    assert_eq!(v["errors"], serde_json::json!([]));
}

#[test]
fn findings_make_the_export_incomplete_and_exit_1() {
    let out = run_cli(
        &["--format", "json", "graph"],
        &fixture_dir("validate-broken"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 1, "{}", out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    assert_eq!(v["result"]["nodes"].as_array().unwrap().len(), 38);
    assert_eq!(v["result"]["edges"].as_array().unwrap().len(), 12);
    assert_eq!(v["result"]["findings"].as_array().unwrap().len(), 36);
}

#[test]
fn text_prints_a_summary() {
    let out = run_cli(
        &["graph"],
        &fixture_dir("impact-graph"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        "plumb graph: 18 nodes (8 files, 10 sections), 13 edges (7 hard, 6 soft), 0 cycle components\n"
    );
    let out = run_cli(
        &["graph"],
        &fixture_dir("validate-broken"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 1);
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(
        lines[0],
        "plumb graph: 38 nodes (18 files, 20 sections), 12 edges (11 hard, 1 soft), 1 cycle component"
    );
    assert_eq!(
        *lines.last().unwrap(),
        "plumb graph: incomplete: 36 findings; references and documents with findings are missing from the graph"
    );
    // Every finding is reported, one line each, between the two summary lines.
    assert_eq!(lines.len(), 38);
    assert!(
        lines.iter().any(
            |l| l.starts_with("procedures/refs.md:14: ref.unknown-target: ")
                && l.contains("(did you mean `rule-base`?)")
        ),
        "{}",
        out.stdout
    );
}

#[test]
fn input_error_exits_5() {
    let dir = tempfile::tempdir().unwrap();
    for entry in std::fs::read_dir(fixture_dir("impact-graph")).unwrap() {
        let p = entry.unwrap().path();
        if p.is_file() {
            std::fs::copy(&p, dir.path().join(p.file_name().unwrap())).unwrap();
        }
    }
    std::fs::create_dir(dir.path().join("rules")).unwrap();
    std::fs::write(
        dir.path().join("rules/latin1.md"),
        b"---\nid: rule-x\n\xe9\n---\n",
    )
    .unwrap();
    let out = run_cli(
        &["--format", "json", "graph"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 5, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
}

#[test]
fn schema_error_exits_3() {
    let out = run_cli(
        &["graph"],
        &fixture_dir("schema-errors/invalid-toml"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 3, "{}{}", out.stdout, out.stderr);
}

/// Determinism through the CLI layer: shuffled listing, 1 and 8 threads, both formats.
#[test]
fn graph_is_deterministic() {
    for name in ["impact-graph", "validate-broken"] {
        for fmt in ["json", "text"] {
            assert_deterministic(&["--format", fmt, "graph"], &fixture_dir(name));
        }
    }
}

/// 003 T008: on the invoicing fixture, file nodes carry their declared fields and the terms
/// field (`title`; `defines` as an array for definitions), in field-name order; sections carry
/// `null`. Hand-written from the fixture's frontmatter.
#[test]
fn invoicing_file_nodes_carry_fields() {
    let out = run_cli(
        &["--format", "json", "graph"],
        &fixture_dir("invoicing"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let mut files = serde_json::Map::new();
    for n in v["result"]["nodes"].as_array().unwrap() {
        if n["kind"] == "file" {
            files.insert(
                n["address"].as_str().unwrap().to_string(),
                n["fields"].clone(),
            );
        } else {
            assert_eq!(n["fields"], serde_json::Value::Null, "{n}");
        }
    }
    let want = serde_json::json!({
        "def-credit-note": {"defines": ["credit note"], "title": "Credit note"},
        "def-due-date": {"defines": ["due date"], "title": "Due date"},
        "def-grace-period": {"defines": ["grace period"], "title": "Grace period"},
        "def-invoice": {"defines": ["invoice", "invoice date"], "title": "Invoice"},
        "def-reminder": {"defines": ["payment reminder"], "title": "Payment reminder"},
        "proc-archiving": {"title": "Archive invoice records"},
        "proc-credit-note": {"title": "Issue a credit note"},
        "proc-customer-onboarding": {"title": "Onboard a new business customer"},
        "proc-dunning": {"title": "Chase unpaid invoices"},
        "proc-invoice-approval": {"title": "Approve an invoice before sending"},
        "proc-invoice-issuing": {"title": "Issue an invoice"},
        "reg-late-payment-act": {"title": "Late Payment in Commercial Transactions Act"},
        "reg-record-retention": {"title": "Bookkeeping Records Retention Decree"},
        "reg-vat-invoicing": {"title": "VAT Invoicing Regulation"},
        "rule-credit-notes": {"title": "Correct invoices with credit notes"},
        "rule-invoice-content": {"title": "Include the required invoice content"},
        "rule-late-interest": {"title": "Charge interest on late payments"},
        "rule-payment-terms": {"title": "Apply our standard payment terms"},
        "rule-reminders": {"title": "Send payment reminders"},
        "rule-retention": {"title": "Keep invoice records"},
    });
    assert_eq!(serde_json::Value::Object(files), want);
    // Field-name byte order in the output: `defines` before `title`.
    let at = out.stdout.find("\"address\": \"def-invoice\"").unwrap();
    let node = &out.stdout[at..at + out.stdout[at..].find('}').unwrap()];
    let (d, t) = (
        node.find("\"defines\"").unwrap(),
        node.find("\"title\"").unwrap(),
    );
    assert!(d < t, "{node}");
    // The text output is unchanged by the new field.
    let text = run_cli(&["graph"], &fixture_dir("invoicing"), &WalkdirLister, None);
    assert!(!text.stdout.contains("fields"), "{}", text.stdout);
}
