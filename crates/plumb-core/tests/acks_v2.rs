//! `plumb.acks` format version 2 (002 T007; data-model.md `Acknowledgement.origin`,
//! `Acknowledgement.origin_fp`, `Acknowledgement.caveat`; contracts/files.md; research R4).
//! Fixture files are hand-written in `tests/fixtures/acks-v2/`; every expected line number,
//! message and byte string below is written by hand.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::acks::{self, Ack, check_acks, read_acks, render_acks};
use plumb_core::lockfile::{self, read_lock};
use plumb_core::model::{Address, RelPath};
use plumb_core::stale::{StaleStatus, stale};

fn file(name: &str) -> String {
    std::fs::read_to_string(fixture_dir("acks-v2").join(name)).unwrap()
}

fn entries(text: &str) -> Vec<Ack> {
    let (entries, malformed) = read_acks(text);
    assert!(malformed.is_empty(), "{malformed:?}");
    entries.into_iter().map(|(_, a)| a).collect()
}

fn addr(s: &str) -> Address {
    Address::parse(s).unwrap()
}

const A: &str = "0123456789abcdef0123456789abcdef";
const Z1: &str = "11111111111111111111111111111111";
const Z2: &str = "22222222222222222222222222222222";

#[test]
fn v1_file_is_read_and_written_unchanged() {
    let text = file("v1.acks");
    let e = entries(&text);
    assert_eq!(e.len(), 2);
    assert!(
        e.iter()
            .all(|a| a.origin.is_none() && a.origin_fp.is_none() && a.caveat.is_none())
    );
    assert_eq!(render_acks(&e), text);
    let c = check_acks(&text);
    assert_eq!(c.not_canonical, None);
    assert!(c.conflicts.is_empty() && c.malformed.is_empty());
}

#[test]
fn v2_file_fields_order_and_round_trip() {
    let text = file("v2.acks");
    let e = entries(&text);
    assert_eq!(e.len(), 4);
    assert_eq!(e[0].origin, None);
    assert_eq!(
        e[0].caveat.as_deref(),
        Some("The 7-day reminder is shorter than reg-x#article-5 suggests; worth a review.")
    );
    assert_eq!(e[1].origin, Some(addr("rule-z#t")));
    assert_eq!(e[1].origin_fp.as_deref(), Some(Z1));
    assert_eq!(e[1].reason, "Says \"as the rule defines\"; no number.");
    assert_eq!(e[1].caveat, None);
    assert_eq!(e[2].origin_fp.as_deref(), Some(Z2));
    assert_eq!(e[2].caveat.as_deref(), Some("Fee of 40 € not covered."));
    // e[1] and e[2] differ only in origin_fp: different keys.
    assert_ne!(e[1].key(), e[2].key());
    assert_eq!(render_acks(&e), text);
    let c = check_acks(&text);
    assert_eq!(c.not_canonical, None);
    assert!(c.conflicts.is_empty() && c.malformed.is_empty());
    // The entry line: absent keys omitted, present keys in the fixed order.
    assert_eq!(
        e[2].line(),
        format!(
            "{{\"dependent\":\"proc-a#step-1\",\"dependency\":\"rule-a#s\",\"fp\":\"{A}\",\"origin\":\"rule-z#t\",\"origin_fp\":\"{Z2}\",\"reason\":\"Still relative to the due date.\",\"caveat\":\"Fee of 40 € not covered.\"}}"
        )
    );
}

#[test]
fn output_json_of_an_ack_omits_absent_keys() {
    let e = entries(&file("v2.acks"));
    assert_eq!(
        serde_json::to_string(&e[3]).unwrap(),
        "{\"dependent\":\"proc-b\",\"dependency\":\"rule-a\",\"fp\":\"fedcba9876543210fedcba9876543210\",\"reason\":\"Unaffected.\"}"
    );
    assert_eq!(
        serde_json::to_string(&e[1]).unwrap(),
        format!(
            "{{\"dependent\":\"proc-a#step-1\",\"dependency\":\"rule-a#s\",\"fp\":\"{A}\",\"origin\":\"rule-z#t\",\"origin_fp\":\"{Z1}\",\"reason\":\"Says \\\"as the rule defines\\\"; no number.\"}}"
        )
    );
}

#[test]
fn shuffled_v2_is_not_canonical_and_normalizes_to_v2() {
    let text = file("v2-shuffled.acks");
    let c = check_acks(&text);
    assert_eq!(c.not_canonical, Some(2));
    assert!(c.conflicts.is_empty() && c.malformed.is_empty());
    assert_eq!(render_acks(&entries(&text)), file("v2.acks"));
}

#[test]
fn header_is_2_exactly_when_a_new_key_is_used() {
    // Header 2 without new keys: not canonical at the header; written back as version 1.
    let text = file("header2-without-new-keys.acks");
    assert_eq!(check_acks(&text).not_canonical, Some(1));
    assert_eq!(render_acks(&entries(&text)), file("v1.acks"));
    // A caveat on a version 1 file's entry makes the header 2.
    let mut e = entries(&file("v1.acks"));
    e[1].caveat = Some("Recheck in Q3.".into());
    assert_eq!(render_acks(&e), file("v1-plus-caveat.expected.acks"));
    // Removing it again gives version 1.
    e[1].caveat = None;
    assert_eq!(render_acks(&e), file("v1.acks"));
    // An empty file is written as the version 1 header.
    assert_eq!(render_acks(&[]), "{\"plumb_acks\":1}\n");
}

fn malformed_lines(text: &str) -> Vec<(u32, String)> {
    read_acks(text)
        .1
        .into_iter()
        .map(|m| (m.line, m.message))
        .collect()
}

const NEED_V2: &str = "`origin`, `origin_fp` and `caveat` need the header {\"plumb_acks\":2}; this file's header is {\"plumb_acks\":1}";

#[test]
fn version_1_header_with_a_new_key_is_malformed() {
    let text = file("v1-header-new-key.acks");
    assert_eq!(
        malformed_lines(&text),
        vec![(2, NEED_V2.to_string()), (4, NEED_V2.to_string())]
    );
    let (ok, _) = read_acks(&text);
    assert_eq!(ok.iter().map(|(l, _)| *l).collect::<Vec<_>>(), vec![3]);
}

#[test]
fn malformed_v2_entries() {
    let text = file("malformed.acks");
    let both = "`origin` and `origin_fp` must both be present or both be absent";
    let caveat = "`caveat` must be non-empty text when present";
    let want: Vec<(u32, String)> = vec![
        (3, both.into()),
        (4, both.into()),
        (5, caveat.into()),
        (6, caveat.into()),
        (7, "`origin` must be an address".into()),
        (8, "`origin_fp` must be 32 lowercase hex characters".into()),
        (
            9,
            "unknown key `note`; an entry has the keys dependent, dependency, fp, origin, origin_fp, reason, caveat".into(),
        ),
        (10, caveat.into()),
        (
            11,
            "unsupported header; expected {\"plumb_acks\":1} or {\"plumb_acks\":2}".into(),
        ),
    ];
    assert_eq!(malformed_lines(&text), want);
    let (ok, _) = read_acks(&text);
    assert_eq!(ok.iter().map(|(l, _)| *l).collect::<Vec<_>>(), vec![2]);
}

/// Malformed lines are `acks.malformed` findings (rule, path, line) and input errors (exit 5).
#[test]
fn malformed_lines_are_findings() {
    let mut c = load_fixture("invoicing");
    for (name, lines) in [
        ("v1-header-new-key.acks", vec![2, 4]),
        ("malformed.acks", vec![3, 4, 5, 6, 7, 8, 9, 10, 11]),
    ] {
        c.set_acks(&file(name));
        let v = plumb_core::validate::validate(&c);
        let got: Vec<(String, String, u32)> = v
            .result
            .findings
            .iter()
            .filter(|f| f.rule.as_str().starts_with("acks."))
            .map(|f| (f.rule.as_str().to_string(), f.path.to_string(), f.line))
            .collect();
        let want: Vec<(String, String, u32)> = lines
            .iter()
            .map(|&l| ("acks.malformed".to_string(), "plumb.acks".to_string(), l))
            .collect();
        assert_eq!(got, want, "{name}");
        assert!(!v.complete, "{name}");
    }
}

#[test]
fn same_key_different_caveat_conflicts_different_origin_does_not() {
    let c = check_acks(&file("conflict-caveat.acks"));
    assert_eq!(c.conflicts, vec![vec![2, 3]]);
    assert_eq!(c.not_canonical, None);
    assert!(c.malformed.is_empty());
}

/// The invoicing corpus with `rule-reminders#first-reminder` changed after the lock: the direct
/// pair (proc-dunning#step-1, rule-reminders#first-reminder) is stale.
fn reminders_changed() -> (plumb_core::Corpus, String) {
    let mut c = load_fixture("invoicing");
    let path = RelPath::new("rules/reminders.md").unwrap();
    let text = c.files()[&path].replace("7 days", "10 days");
    assert_ne!(text, c.files()[&path], "fixture text changed");
    c.insert_file(path, &text);
    let now = lockfile::render(&c);
    let fp = read_lock(&now).0.nodes[&addr("rule-reminders#first-reminder")]
        .fp
        .clone();
    (c, fp)
}

fn status_of(c: &plumb_core::Corpus, dependent: &str, dependency: &str) -> Option<StaleStatus> {
    stale(c)
        .result
        .entries
        .iter()
        .find(|e| e.dependent == addr(dependent) && e.dependency == addr(dependency))
        .map(|e| e.status)
}

/// A passed-on acknowledgement (with origin) is for a passed-on pair, never for the direct pair
/// with the same dependent and dependency.
#[test]
fn passed_on_ack_does_not_acknowledge_the_direct_pair() {
    let (mut c, fp) = reminders_changed();
    let (d, on) = ("proc-dunning#step-1", "rule-reminders#first-reminder");
    assert_eq!(status_of(&c, d, on), Some(StaleStatus::Unresolved));
    let origin_fp = c.lock.as_ref().unwrap().nodes[&addr("rule-payment-terms#standard-term")]
        .fp
        .clone();
    c.set_acks(&format!(
        "{{\"plumb_acks\":2}}\n{{\"dependent\":\"{d}\",\"dependency\":\"{on}\",\"fp\":\"{fp}\",\"origin\":\"rule-payment-terms#standard-term\",\"origin_fp\":\"{origin_fp}\",\"reason\":\"Passed on.\"}}\n"
    ));
    assert!(c.input_errors.is_empty(), "{:?}", c.input_errors);
    assert_eq!(status_of(&c, d, on), Some(StaleStatus::Unresolved));
    // A direct acknowledgement with a caveat does acknowledge it.
    c.set_acks(&format!(
        "{{\"plumb_acks\":2}}\n{{\"dependent\":\"{d}\",\"dependency\":\"{on}\",\"fp\":\"{fp}\",\"reason\":\"Relative.\",\"caveat\":\"Check the tone.\"}}\n"
    ));
    assert_eq!(status_of(&c, d, on), Some(StaleStatus::Acknowledged));
}

/// `ack --prune` removes entries whose `fp` or `origin_fp` differs from the committed lock (or
/// whose origin is not in it) and keeps the rest.
#[test]
fn prune_compares_origin_fp() {
    let mut c = load_fixture("invoicing");
    let lock = c.lock.clone().unwrap();
    let fp = |a: &str| lock.nodes[&addr(a)].fp.clone();
    let (d, on, origin) = (
        "proc-dunning#step-1",
        "rule-reminders#first-reminder",
        "rule-payment-terms#standard-term",
    );
    let entry = |origin: &str, origin_fp: &str, reason: &str| {
        format!(
            "{{\"dependent\":\"{d}\",\"dependency\":\"{on}\",\"fp\":\"{}\",\"origin\":\"{origin}\",\"origin_fp\":\"{origin_fp}\",\"reason\":\"{reason}\"}}\n",
            fp(on)
        )
    };
    let mut lines = [
        entry(origin, &fp(origin), "Kept: both current."),
        entry(
            origin,
            "00000000000000000000000000000000",
            "Pruned: origin changed.",
        ),
        entry(
            "rule-gone#x",
            "00000000000000000000000000000000",
            "Pruned: origin not in lock.",
        ),
    ];
    lines.sort();
    c.set_acks(&format!("{{\"plumb_acks\":2}}\n{}", lines.concat()));
    assert!(c.input_errors.is_empty(), "{:?}", c.input_errors);
    let run = acks::prune(&c);
    assert_eq!(run.result.refused, None);
    let mut pruned: Vec<&str> = run
        .result
        .pruned
        .iter()
        .map(|a| a.reason.as_str())
        .collect();
    pruned.sort();
    assert_eq!(
        pruned,
        vec!["Pruned: origin changed.", "Pruned: origin not in lock."]
    );
    let kept = entries(&run.text.unwrap());
    let kept: Vec<&str> = kept.iter().map(|a| a.reason.as_str()).collect();
    assert_eq!(kept, vec!["Kept: both current."]);
}
