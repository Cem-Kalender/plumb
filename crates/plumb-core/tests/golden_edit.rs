//! US6 (T095): golden JSON envelopes and golden file contents for `new`, `link` and
//! `rename-id`. The hand-written expectations are in edit.rs; these snapshots pin the full
//! output (messages, fixes, key order) and every written byte, including the lock.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::Corpus;
use plumb_core::edit::{Edit, link, new_doc, rename_id};
use plumb_core::lockfile::{read_lock, render};
use plumb_core::output::Envelope;

/// The envelope, then every written path with its full new content.
fn golden(command: &str, corpus: &Corpus, e: &Edit) -> String {
    let mut s = Envelope::new(command, e.complete, e.output(), vec![]).to_json();
    for f in &e.plan.files {
        s.push_str(&format!("\n=== {} ({})\n{}", f.path, f.kind, f.after()));
    }
    for (name, text) in [("plumb.lock", &e.plan.lock), ("plumb.acks", &e.plan.acks)] {
        if let Some(t) = text {
            s.push_str(&format!("\n=== {name}\n{t}"));
        }
    }
    let _ = corpus;
    s
}

fn locked(name: &str) -> Corpus {
    let mut c = load_fixture(name);
    c.acks = std::fs::read_to_string(fixture_dir(name).join("plumb.acks")).ok();
    c.lock = Some(read_lock(&render(&c)).0);
    c
}

#[test]
fn golden_new() {
    let c = load_fixture("scaffold");
    insta::assert_snapshot!(
        "new_rule",
        golden("new", &c, &new_doc(&c, "rule", "Late fees", None))
    );
    insta::assert_snapshot!(
        "new_collision",
        golden("new", &c, &new_doc(&c, "rule", "Payment terms", None))
    );
}

#[test]
fn golden_link() {
    let c = load_fixture("scaffold");
    insta::assert_snapshot!(
        "link_file",
        golden(
            "link",
            &c,
            &link(&c, "rule-discounts", "requires", "reg-act#a1")
        )
    );
    insta::assert_snapshot!(
        "link_section",
        golden(
            "link",
            &c,
            &link(&c, "rule-payment-terms#limits", "requires", "reg-act#a1")
        )
    );
    insta::assert_snapshot!(
        "link_refused",
        golden(
            "link",
            &c,
            &link(&c, "def-invoice", "see-also", "rule-payment-term")
        )
    );
}

#[test]
fn golden_rename_id() {
    let c = locked("renames");
    insta::assert_snapshot!(
        "rename_id",
        golden(
            "rename-id",
            &c,
            &rename_id(&c, "rule-payment-terms", "rule-payment-conditions")
        )
    );
    insta::assert_snapshot!(
        "rename_refused",
        golden(
            "rename-id",
            &c,
            &rename_id(&c, "rule-payment-terms", "rule-late-fees")
        )
    );
}
