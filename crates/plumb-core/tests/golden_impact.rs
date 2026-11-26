//! Golden JSON output of `impact` (T051, Principle IV): default, `--soft`, with cycles, and a
//! refused target. Snapshots were reviewed against the hand-derived expectations in each
//! fixture's `expected-impact/`.

mod common;

use common::load_fixture;
use plumb_core::impact::{ImpactRequest, impact};
use plumb_core::output::Envelope;

fn golden(fixture: &str, target: &str, soft: bool) -> String {
    let i = impact(&load_fixture(fixture), &ImpactRequest { target, soft });
    Envelope::new("impact", i.complete, &i.result, vec![]).to_json()
}

#[test]
fn golden_impact_default() {
    insta::assert_snapshot!(
        "impact_grace_period",
        golden("impact-graph", "rule-payment-terms#grace-period", false)
    );
}

#[test]
fn golden_impact_soft() {
    insta::assert_snapshot!(
        "impact_grace_period_soft",
        golden("impact-graph", "rule-payment-terms#grace-period", true)
    );
}

#[test]
fn golden_impact_cycles() {
    insta::assert_snapshot!("impact_cycles", golden("impact-cycles", "rule-a", false));
}

#[test]
fn golden_impact_refused() {
    insta::assert_snapshot!(
        "impact_refused",
        golden("impact-errors", "rule-payment-terms#limitz", false)
    );
}
