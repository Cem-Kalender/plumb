//! Smoke test of the core harness on `tests/fixtures/harness-smoke`.

mod common;

use plumb_core::model::Address;

#[test]
fn loads_and_parses_smoke_fixture() {
    let corpus = common::load_fixture("harness-smoke");
    let paths: Vec<&str> = corpus.files().keys().map(|p| p.as_str()).collect();
    assert_eq!(
        paths,
        [
            "definitions/invoice.md",
            "procedures/sub/invoice-approval.md",
            "regulations/late-payment.md",
            "rules/payment-terms.md",
        ]
    );
    let parsed = corpus.parse();
    let findings: Vec<_> = parsed
        .documents
        .iter()
        .flat_map(|d| d.findings.clone())
        .collect();
    assert!(findings.is_empty(), "{findings:?}");
    let deps = parsed
        .graph
        .propagation_dependents(&Address::parse("reg-late-payment#article-4").unwrap());
    let deps: Vec<&str> = deps.iter().map(Address::as_str).collect();
    // A change to article 4 reaches the rule section, the rule file (containment), and both
    // procedure steps: step-2 requires the rule file, step-1 its grace-period section.
    assert_eq!(
        deps,
        [
            "proc-invoice-approval",
            "proc-invoice-approval#step-1",
            "proc-invoice-approval#step-2",
            "reg-late-payment",
            "rule-payment-terms",
            "rule-payment-terms#grace-period",
        ]
    );
    let summary: Vec<String> = parsed
        .documents
        .iter()
        .map(|d| {
            format!(
                "{} {} sections={}",
                d.path,
                d.id.as_ref().map_or("-", |i| i.as_str()),
                d.sections.len()
            )
        })
        .collect();
    snapshot_json!("harness_smoke_documents", summary);
}
