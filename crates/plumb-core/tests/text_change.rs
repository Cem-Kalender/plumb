//! Old and new text of stale pairs (002 T034; FR-016–FR-018, SC-012). Expected texts are
//! written by hand from the fixture files; every unavailable case keeps the staleness result.

mod snapshot_common;

use plumb_core::output::{NewText, OldText, Unavailable};
use plumb_core::stale::{StaleStatus, stale};
use plumb_core::text_change::{SnapshotSource, SuppliedSnapshot, fix};
use snapshot_common::{files, fixture_dir, load};

const OLD_RATE: &str = "## Rate\n<!-- plumb:anchor rate -->\n\nOverdue amounts bear interest at 8% per year.\nInterest is calculated daily.\n\n";
const NEW_RATE: &str = "## Rate\n<!-- plumb:anchor rate -->\n\nOverdue amounts bear interest at 10% per year.\nInterest is calculated daily.\n\n";

/// (dependent, dependency, status, baseline fp, current fp) of every entry: what must not
/// depend on the snapshot.
fn result(c: &plumb_core::Corpus) -> Vec<(String, String, StaleStatus, String, String)> {
    stale(c)
        .result
        .entries
        .iter()
        .map(|e| {
            (
                e.dependent.to_string(),
                e.dependency.to_string(),
                e.status,
                e.baseline_fp.clone(),
                e.current_fp.clone(),
            )
        })
        .collect()
}

#[test]
fn old_and_new_text_per_pair() {
    let c = load("snapshot-basic", Some("rate-10"));
    let s = stale(&c);
    assert!(s.errors.is_empty());
    assert_eq!(s.result.snapshot, SnapshotSource::Committed);
    assert_eq!(s.result.entries.len(), 1);
    let e = &s.result.entries[0];
    assert_eq!(
        (e.dependent.as_str(), e.dependency.as_str(), e.status),
        (
            "proc-dunning#step-2",
            "rule-late-interest#rate",
            StaleStatus::Unresolved
        )
    );
    assert_eq!(e.change.address.as_str(), "rule-late-interest#rate");
    assert_eq!(
        e.change.old,
        OldText::Text {
            text: OLD_RATE.into()
        }
    );
    assert_eq!(
        e.change.new,
        NewText::Text {
            text: NEW_RATE.into()
        }
    );
    let json = serde_json::to_value(&e.change).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "address": "rule-late-interest#rate",
            "old": {"text": OLD_RATE},
            "new": {"text": NEW_RATE},
        })
    );
}

fn unavailable(c: &plumb_core::Corpus) -> (Unavailable, String) {
    let s = stale(c);
    match &s.result.entries[0].change.old {
        OldText::Unavailable { unavailable, fix } => (*unavailable, fix.clone()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn no_snapshot() {
    let c = load("snapshot-missing", Some("rate-10"));
    assert_eq!(
        unavailable(&c),
        (
            Unavailable::NoSnapshot,
            "no plumb.snapshot exists; run `plumb lock` once the current changes are resolved (it writes plumb.snapshot with plumb.lock)".into()
        )
    );
    let s = stale(&c);
    assert!(s.errors.is_empty(), "a missing snapshot is not an error");
    assert_eq!(s.result.snapshot, SnapshotSource::None);
    assert_eq!(result(&c), result(&load("snapshot-basic", Some("rate-10"))));
    assert_eq!(
        s.result.entries[0].change.new,
        NewText::Text {
            text: NEW_RATE.into()
        }
    );
}

/// A hard reference added after the lock: its target had no entry.
#[test]
fn no_entry() {
    let c = load("snapshot-basic", Some("new-ref"));
    let s = stale(&c);
    let e = s
        .result
        .entries
        .iter()
        .find(|e| e.dependency.as_str() == "rule-late-interest#waivers")
        .unwrap();
    assert_eq!(e.dependent.as_str(), "proc-dunning#step-3");
    assert_eq!(e.status, StaleStatus::Updated, "the dependent is new");
    assert_eq!(
        e.change.old,
        OldText::Unavailable {
            unavailable: Unavailable::NoEntry,
            fix: "the snapshot has no entry for this address (it had no hard dependents when the snapshot was written); run `plumb lock` once the current changes are resolved (it writes plumb.snapshot with plumb.lock)".into()
        }
    );
    assert_eq!(
        e.change.new,
        NewText::Text {
            text: "## Waivers\n<!-- plumb:anchor waivers -->\n\nThe finance lead may waive interest below 50 EUR.\n".into()
        }
    );
}

/// An entry of another lock is never shown (FR-018).
#[test]
fn fingerprint_mismatch() {
    let c = load("snapshot-mismatch", Some("rate-10"));
    assert_eq!(
        unavailable(&c),
        (
            Unavailable::FingerprintMismatch,
            "the snapshot entry does not belong to the baseline lock (its fingerprint differs); run `plumb lock` once the current changes are resolved (it writes plumb.snapshot with plumb.lock)".into()
        )
    );
    let json = serde_json::to_string(&stale(&c).result).unwrap();
    assert!(!json.contains("7%"), "{json}");
    assert_eq!(result(&c), result(&load("snapshot-basic", Some("rate-10"))));
}

#[test]
fn malformed() {
    for (name, line) in [("no-prefix", 6), ("duplicate", 9)] {
        let mut c = load("snapshot-malformed", Some("rate-10"));
        c.snapshot = Some(
            std::fs::read_to_string(
                fixture_dir("snapshot-malformed/snapshots").join(format!("{name}.snapshot")),
            )
            .unwrap(),
        );
        assert_eq!(
            unavailable(&c),
            (
                Unavailable::Malformed,
                "plumb.snapshot is malformed (`plumb stale` reports where); after a merge conflict take either side, then run `plumb lock` once the current changes are resolved (it writes plumb.snapshot with plumb.lock)".into()
            )
        );
        let s = stale(&c);
        assert_eq!(s.errors.len(), 1, "{name}");
        assert_eq!(
            (s.errors[0].path.as_str(), s.errors[0].line),
            ("plumb.snapshot", Some(line))
        );
        assert!(!s.complete);
        assert_eq!(result(&c), result(&load("snapshot-basic", Some("rate-10"))));
    }
}

#[test]
fn deleted_dependency() {
    let c = load("snapshot-deleted-dependency", Some("delete-rate"));
    let s = stale(&c);
    let e = &s.result.entries[0];
    assert_eq!(e.current_fp, "deleted");
    assert_eq!(
        e.change.old,
        OldText::Text {
            text: OLD_RATE.into()
        }
    );
    assert_eq!(e.change.new, NewText::Deleted { deleted: true });
    assert_eq!(
        serde_json::to_value(&e.change.new).unwrap(),
        serde_json::json!({"deleted": true})
    );
}

/// A file-level target: the whole file, old and new.
#[test]
fn file_target() {
    let c = load("snapshot-file-target", Some("waivers-50"));
    let s = stale(&c);
    let e = &s.result.entries[0];
    assert_eq!(e.dependency.as_str(), "rule-late-interest");
    let file = std::fs::read_to_string(fixture_dir(
        "snapshot-file-target/base/rules/late-interest.md",
    ))
    .unwrap();
    assert_eq!(e.change.old, OldText::Text { text: file.clone() });
    assert_eq!(
        e.change.new,
        NewText::Text {
            text: file.replace("below 25 EUR", "below 50 EUR")
        }
    );
}

fn read(path: &str) -> String {
    std::fs::read_to_string(fixture_dir("snapshot-baseline").join(path)).unwrap()
}

/// CI (FR-017): the old text comes from the snapshot supplied with the explicit baseline, never
/// from the PR's committed snapshot (which says 10%).
#[test]
fn explicit_baseline_snapshot() {
    let dir = fixture_dir("snapshot-baseline");
    let mut c = snapshot_common::corpus(&files(&dir.join("pr"), None));
    assert!(
        stale(&c).result.entries.is_empty(),
        "the PR's own lock hides the change"
    );
    c.baseline = Some(plumb_core::lockfile::read_lock(&read("baseline/plumb.lock")).0);
    c.baseline_snapshot = Some(SuppliedSnapshot {
        shown: "../baseline/plumb.snapshot".into(),
        text: read("baseline/plumb.snapshot"),
    });
    let s = stale(&c);
    assert_eq!(s.result.snapshot, SnapshotSource::Explicit);
    assert_eq!(s.result.entries.len(), 1);
    let e = &s.result.entries[0];
    assert_eq!(e.status, StaleStatus::Unresolved);
    assert_eq!(
        e.change.old,
        OldText::Text {
            text: OLD_RATE.into()
        }
    );
    assert_eq!(
        e.change.new,
        NewText::Text {
            text: NEW_RATE.into()
        }
    );
    // Without a supplied snapshot the committed one is consulted; its entry belongs to the PR's
    // lock, so the old text is unavailable, with the fix for an explicit baseline.
    c.baseline_snapshot = None;
    let s = stale(&c);
    assert_eq!(s.result.snapshot, SnapshotSource::Committed);
    assert_eq!(
        s.result.entries[0].change.old,
        OldText::Unavailable {
            unavailable: Unavailable::FingerprintMismatch,
            fix: fix(Unavailable::FingerprintMismatch, true),
        }
    );
    assert!(fix(Unavailable::FingerprintMismatch, true).contains("target branch's"));
}

/// The stop hook and `lock` refusals use the completion check: its unresolved entries carry
/// the same texts.
#[test]
fn completion_entries_carry_texts() {
    let c = load("snapshot-basic", Some("rate-10"));
    let done = plumb_core::completion::completion(&c);
    assert_eq!(done.unresolved.len(), 1);
    assert_eq!(
        done.unresolved[0].change.old,
        OldText::Text {
            text: OLD_RATE.into()
        }
    );
}
