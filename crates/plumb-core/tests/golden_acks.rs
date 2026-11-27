//! Golden JSON output of `ack`, `ack --prune`, `ack --normalize` and `stale` with acknowledged
//! entries, and the `plumb.acks` bytes (T076, Principle IV). Snapshots were checked by hand
//! against the fixtures' expectations and contracts/lock-format.md.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::fixture_dir;
use plumb_core::Corpus;
use plumb_core::acks::{self, AckRequest};
use plumb_core::lockfile::{self, read_lock};
use plumb_core::model::RelPath;
use plumb_core::output::Envelope;
use plumb_core::schema::parse_schema;

fn read_tree(dir: &Path, root: &Path, out: &mut BTreeMap<String, String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            read_tree(&p, root, out);
        } else {
            let rel: Vec<&str> = p
                .strip_prefix(root)
                .unwrap()
                .iter()
                .map(|c| c.to_str().unwrap())
                .collect();
            out.insert(rel.join("/"), std::fs::read_to_string(&p).unwrap());
        }
    }
}

fn corpus(fixture: &str, version: Option<&str>) -> Corpus {
    let root = fixture_dir(fixture);
    let mut f = BTreeMap::new();
    read_tree(&root.join("base"), &root.join("base"), &mut f);
    if let Some(v) = version {
        read_tree(&root.join(v), &root.join(v), &mut f);
    }
    let mut c = Corpus::new(parse_schema(&f["plumb.toml"]).unwrap());
    for (p, t) in f.iter().filter(|(p, _)| p.ends_with(".md")) {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    c
}

/// ack-expiry at v2 against the base lock, with step-1 acknowledged.
fn acknowledged() -> (Corpus, String) {
    let lock = lockfile::render(&corpus("ack-expiry", None));
    let mut c = corpus("ack-expiry", Some("v2"));
    c.lock = Some(read_lock(&lock).0);
    c.lock_text = Some(lock);
    let run = acks::ack(
        &c,
        &AckRequest {
            dependent: "proc-approval#step-1",
            dependency: "rule-payment-terms#limits",
            origin: None,
            reason: "Step 1 checks \"the payment limit\" without a number.",
            caveat: None,
        },
    );
    let text = run.text.clone().unwrap();
    insta::assert_snapshot!(
        "ack_added",
        Envelope::new("ack", run.complete, &run.result, vec![]).to_json()
    );
    c.set_acks(&text);
    (c, text)
}

#[test]
fn golden_ack_and_acks_bytes() {
    let (_, text) = acknowledged();
    insta::assert_snapshot!("acks_bytes", text);
}

#[test]
fn golden_stale_acknowledged() {
    let (c, _) = acknowledged();
    let s = plumb_core::stale::stale(&c);
    insta::assert_snapshot!(
        "stale_acknowledged",
        Envelope::new("stale", s.complete, &s.result, vec![]).to_json()
    );
}

#[test]
fn golden_ack_refused() {
    let (c, _) = acknowledged();
    let run = acks::ack(
        &c,
        &AckRequest {
            dependent: "proc-approval#step-2",
            dependency: "rule-payment-terms#scope",
            origin: None,
            reason: "x",
            caveat: None,
        },
    );
    insta::assert_snapshot!(
        "ack_refused_not_stale",
        Envelope::new("ack", run.complete, &run.result, vec![]).to_json()
    );
}

#[test]
fn golden_prune() {
    // Lock v2 with the v2 acknowledgement plus one inert entry against the base version.
    let (mut c, text) = acknowledged();
    let lock = lockfile::render(&c);
    c.lock = Some(read_lock(&lock).0);
    c.lock_text = Some(lock);
    let inert = "{\"dependent\":\"proc-approval#step-1\",\"dependency\":\"rule-payment-terms#limits\",\"fp\":\"00000000000000000000000000000000\",\"reason\":\"Against an older version.\"}\n";
    c.set_acks(&format!("{text}{inert}"));
    let run = acks::prune(&c);
    insta::assert_snapshot!(
        "ack_prune",
        Envelope::new("ack", run.complete, &run.result, vec![]).to_json()
    );
}

#[test]
fn golden_normalize() {
    let dir = fixture_dir("acks-union-merge/unsorted");
    let mut c = Corpus::new(
        parse_schema(&std::fs::read_to_string(dir.join("plumb.toml")).unwrap()).unwrap(),
    );
    c.set_acks(&std::fs::read_to_string(dir.join("plumb.acks")).unwrap());
    let run = acks::normalize(&c);
    insta::assert_snapshot!(
        "ack_normalize",
        Envelope::new("ack", run.complete, &run.result, vec![]).to_json()
    );
}

/// `validate` on union-merged `plumb.acks` files: pins every acks finding's message, fix and
/// suggestion (the fix of `acks.not-canonical` does not repeat its suggestion).
#[test]
fn golden_validate_union_merge() {
    for name in ["unsorted", "conflict", "malformed"] {
        let dir = fixture_dir("acks-union-merge").join(name);
        let mut c = Corpus::new(
            parse_schema(&std::fs::read_to_string(dir.join("plumb.toml")).unwrap()).unwrap(),
        );
        let a = std::fs::read_to_string(dir.join("rules/a.md")).unwrap();
        c.insert_file(RelPath::new("rules/a.md").unwrap(), &a);
        c.set_acks(&std::fs::read_to_string(dir.join("plumb.acks")).unwrap());
        let v = plumb_core::validate::validate(&c);
        insta::assert_snapshot!(
            format!("validate_acks_{name}"),
            Envelope::new("validate", v.complete, &v.result, vec![]).to_json()
        );
    }
}
