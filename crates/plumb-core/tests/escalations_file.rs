//! `plumb.escalations` as a file (002 T008; data-model.md `Escalation.question`,
//! `Escalation.origin`/`Escalation.origin_fp`; contracts/files.md; research R3): parsing,
//! canonical write and sort (pairs, then findings), normalize, and the `escalations.*` findings.
//! Fixture files are hand-written; every expected line, message and byte string below is
//! written by hand.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::escalations::{
    Escalation, check_escalations, normalized, read_escalations, render_escalations,
};
use plumb_core::model::{Address, Location, RelPath};

fn file(dir: &str, name: &str) -> String {
    std::fs::read_to_string(fixture_dir(dir).join(name)).unwrap()
}

fn canonical() -> String {
    file("escalations-union-merge", "canonical.escalations")
}

fn valid(text: &str) -> Vec<Escalation> {
    let (entries, malformed) = read_escalations(text);
    assert!(malformed.is_empty(), "{malformed:?}");
    entries.into_iter().map(|(_, e)| e).collect()
}

fn addr(s: &str) -> Address {
    Address::parse(s).unwrap()
}

#[test]
fn parse_canonical_file() {
    let e = valid(&canonical());
    assert_eq!(e.len(), 5);
    let Escalation::Pair(p) = &e[0] else {
        panic!("{:?}", e[0])
    };
    assert_eq!(p.dependent, addr("proc-archiving#step-1"));
    assert_eq!(p.dependency, addr("rule-retention#period"));
    assert_eq!(p.fp, "0b44e1d2c3a5f6e7d8c9b0a1f2e3d4c5");
    assert_eq!((&p.origin, &p.origin_fp), (&None, &None));
    assert_eq!(
        p.question,
        "rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?"
    );
    // Stored as written, trailing space included (FR-001).
    assert_eq!(e[1].question(), "Does step 1 still hold? ");
    let Escalation::Pair(p) = &e[2] else {
        panic!("{:?}", e[2])
    };
    assert_eq!(p.origin, Some(addr("rule-payment-terms#standard-term")));
    assert_eq!(
        p.origin_fp.as_deref(),
        Some("1f2e3d4c5b6a79880716253443526170")
    );
    let Escalation::Finding(f) = &e[3] else {
        panic!("{:?}", e[3])
    };
    assert_eq!(
        f.finding.path,
        RelPath::new("procedures/disputes.md").unwrap()
    );
    assert_eq!(f.finding.rule, "constraint.min");
    assert_eq!(f.finding.value, "0");
    assert_eq!(
        e[4].question(),
        "Should a rule-disputes rule be written (€ amounts)?"
    );
    let c = check_escalations(&canonical());
    assert_eq!(c.not_canonical, None);
    assert!(c.conflicts.is_empty() && c.malformed.is_empty());
}

#[test]
fn canonical_write_is_byte_identical_and_sorts_pairs_before_findings() {
    let text = canonical();
    assert_eq!(render_escalations(&valid(&text)), text);
    // Reversed input order: same bytes.
    let mut rev = valid(&text);
    rev.reverse();
    assert_eq!(render_escalations(&rev), text);
    // An empty file is the header alone.
    assert_eq!(render_escalations(&[]), "{\"plumb_escalations\":1}\n");
}

#[test]
fn entry_lines_and_json_output() {
    let e = valid(&canonical());
    assert_eq!(
        e[2].line(),
        "{\"dependent\":\"proc-dunning#step-1\",\"dependency\":\"rule-reminders#first-reminder\",\"fp\":\"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b\",\"origin\":\"rule-payment-terms#standard-term\",\"origin_fp\":\"1f2e3d4c5b6a79880716253443526170\",\"question\":\"The payment term changed; is the \\\"first reminder\\\" day still right?\"}"
    );
    assert_eq!(
        e[3].line(),
        "{\"finding\":{\"path\":\"procedures/disputes.md\",\"rule\":\"constraint.min\",\"value\":\"0\"},\"question\":\"Which rule does the disputed-invoice procedure carry out? None exists yet.\"}"
    );
    // JSON output uses the same shapes; absent origin keys are omitted.
    assert_eq!(
        serde_json::to_string(&e[1]).unwrap(),
        "{\"dependent\":\"proc-dunning#step-1\",\"dependency\":\"rule-reminders#first-reminder\",\"fp\":\"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b\",\"question\":\"Does step 1 still hold? \"}"
    );
    assert_eq!(serde_json::to_string(&e[3]).unwrap(), e[3].line());
}

#[test]
fn union_merge_variants_are_not_canonical_and_normalize() {
    for (name, line) in [
        ("unsorted.escalations", 2),
        ("findings-first.escalations", 2),
        ("duplicate.escalations", 4),
        ("header-misplaced.escalations", 1),
        ("header-missing.escalations", 1),
    ] {
        let text = file("escalations-union-merge", name);
        let c = check_escalations(&text);
        assert_eq!(c.not_canonical, Some(line), "{name}");
        assert!(c.conflicts.is_empty() && c.malformed.is_empty(), "{name}");
        assert_eq!(normalized(&text).unwrap(), canonical(), "{name}");
    }
    assert_eq!(normalized(&canonical()).unwrap(), canonical());
}

#[test]
fn conflicts() {
    let text = file("escalations-conflict", "conflict.escalations");
    let c = check_escalations(&text);
    assert_eq!(c.conflicts, vec![vec![2, 3], vec![4, 5]]);
    assert_eq!(c.not_canonical, None);
    assert!(c.malformed.is_empty());
    assert_eq!(normalized(&text).unwrap_err().code, "conflict");
}

#[test]
fn malformed_lines() {
    let text = file("escalations-malformed", "malformed.escalations");
    let both = "`origin` and `origin_fp` must both be present or both be absent";
    let want: Vec<(u32, &str)> = vec![
        (3, "not a JSON object"),
        (4, both),
        (5, "`question` must be non-empty text"),
        (6, "`fp` must be 32 lowercase hex characters"),
        (
            7,
            "unknown key `reason`; a pair entry has the keys dependent, dependency, fp, origin, origin_fp, question",
        ),
        (
            8,
            "`finding` must be an object with exactly the keys path, rule, value",
        ),
        (9, "`rule` must be a finding rule code"),
        (10, "`path` must be a corpus-relative path"),
        (11, "unsupported header; expected {\"plumb_escalations\":1}"),
        (
            13,
            "a pair entry has the keys dependent, dependency, fp and question, and optionally origin and origin_fp",
        ),
        (14, "`origin_fp` must be 32 lowercase hex characters"),
        (15, "`dependent` and `dependency` must be addresses"),
        (
            16,
            "unknown key `x`; a finding entry has the keys finding, question",
        ),
        (17, "`question` must be non-empty text"),
    ];
    let (ok, malformed) = read_escalations(&text);
    let got: Vec<(u32, &str)> = malformed
        .iter()
        .map(|m| (m.line, m.message.as_str()))
        .collect();
    assert_eq!(got, want);
    assert_eq!(ok.iter().map(|(l, _)| *l).collect::<Vec<_>>(), vec![2, 12]);
    let c = check_escalations(&text);
    assert_eq!(c.not_canonical, None);
    assert!(c.conflicts.is_empty());
    assert_eq!(normalized(&text).unwrap_err().code, "malformed");
}

type Row = (String, String, u32, String, Vec<(String, u32)>);

/// `validate` findings for the escalations file `text` in the invoicing corpus: (rule, path,
/// line, value, related), and whether the result is complete.
fn findings(text: &str) -> (Vec<Row>, bool) {
    let mut c = load_fixture("invoicing");
    c.set_escalations(text);
    let v = plumb_core::validate::validate(&c);
    let rows = v
        .result
        .findings
        .iter()
        .filter(|f| f.rule.as_str().starts_with("escalations."))
        .map(|f| {
            (
                f.rule.as_str().to_string(),
                f.path.to_string(),
                f.line,
                f.value.clone(),
                f.related
                    .iter()
                    .map(|Location { path, line }| (path.to_string(), *line))
                    .collect(),
            )
        })
        .collect();
    (rows, v.complete)
}

fn line_of(text: &str, n: u32) -> String {
    text.lines().nth(n as usize - 1).unwrap().to_string()
}

fn row(rule: &str, line: u32, value: String, related: &[u32]) -> Row {
    (
        rule.to_string(),
        "plumb.escalations".to_string(),
        line,
        value,
        related
            .iter()
            .map(|&l| ("plumb.escalations".to_string(), l))
            .collect(),
    )
}

#[test]
fn validate_reports_escalations_rules_exactly() {
    // Canonical: nothing.
    assert_eq!(findings(&canonical()), (vec![], true));
    // Not canonical: once, at the first differing line, value = that line's text.
    let t = file("escalations-union-merge", "duplicate.escalations");
    assert_eq!(
        findings(&t),
        (
            vec![row("escalations.not-canonical", 4, line_of(&t, 4), &[])],
            true
        )
    );
    let t = file("escalations-union-merge", "header-misplaced.escalations");
    assert_eq!(
        findings(&t),
        (
            vec![row("escalations.not-canonical", 1, line_of(&t, 1), &[])],
            true
        )
    );
    // Conflict: once per key at its first line, the others in `related`.
    let t = file("escalations-conflict", "conflict.escalations");
    assert_eq!(
        findings(&t),
        (
            vec![
                row("escalations.conflict", 2, line_of(&t, 2), &[3]),
                row("escalations.conflict", 4, line_of(&t, 4), &[5]),
            ],
            true
        )
    );
    // Malformed: one per bad line; the input is incomplete (exit 5).
    let t = file("escalations-malformed", "malformed.escalations");
    let want: Vec<Row> = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 15, 16, 17]
        .into_iter()
        .map(|l| row("escalations.malformed", l, line_of(&t, l), &[]))
        .collect();
    assert_eq!(findings(&t), (want, false));
}

#[test]
fn not_canonical_suggests_normalize() {
    let mut c = load_fixture("invoicing");
    c.set_escalations(&file("escalations-union-merge", "unsorted.escalations"));
    let v = plumb_core::validate::validate(&c);
    let f = v
        .result
        .findings
        .iter()
        .find(|f| f.rule.as_str() == "escalations.not-canonical")
        .unwrap();
    assert_eq!(f.suggestion.as_deref(), Some("plumb escalate --normalize"));
}
