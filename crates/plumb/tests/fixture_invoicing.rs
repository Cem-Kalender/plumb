//! The invoicing fixture (002 T006) is the eval's knowledge base, locked: it validates clean,
//! its committed lock is current, and nothing is stale. Expectations written by hand.

mod common;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;

fn plumb(args: &[&str]) -> common::Output {
    let root = fixture_dir("invoicing");
    let mut full = vec!["--root", root.to_str().unwrap()];
    full.extend_from_slice(args);
    run_cli(&full, &root, &WalkdirLister, None)
}

#[test]
fn invoicing_is_clean_locked_and_not_stale() {
    let v = plumb(&["validate"]);
    assert_eq!(v.code, 0, "{}{}", v.stdout, v.stderr);
    // 5 definitions, 6 procedures, 3 regulations, 6 rules; the README is excluded.
    assert_eq!(v.stdout, "plumb validate: no findings in 20 files\n");
    let c = plumb(&["lock", "--check"]);
    assert_eq!(c.code, 0, "{}{}", c.stdout, c.stderr);
    let s = plumb(&["--format", "json", "stale"]);
    assert_eq!(s.code, 0, "{}{}", s.stdout, s.stderr);
    let j: serde_json::Value = serde_json::from_str(&s.stdout).unwrap();
    assert_eq!(j["result"]["baseline"], "committed");
    assert_eq!(j["result"]["entries"], serde_json::json!([]));
}
