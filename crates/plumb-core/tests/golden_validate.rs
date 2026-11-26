//! Golden JSON output of `validate` (T035, Principle IV) and the FR-007d rendering check.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::output::Envelope;
use plumb_core::validate::validate;

#[test]
fn golden_validate_broken() {
    let v = validate(&load_fixture("validate-broken"));
    let env = Envelope::new("validate", v.complete, &v.result, vec![]);
    insta::assert_snapshot!("validate_broken", env.to_json());
}

#[test]
fn golden_validate_cycles() {
    let v = validate(&load_fixture("cycles"));
    let env = Envelope::new("validate", v.complete, &v.result, vec![]);
    insta::assert_snapshot!("validate_cycles", env.to_json());
}

/// US7 (T103): duplicate term declarations, with every location in `related`.
#[test]
fn golden_validate_terms() {
    let v = validate(&load_fixture("terms/broken"));
    let env = Envelope::new("validate", v.complete, &v.result, vec![]);
    insta::assert_snapshot!("validate_terms", env.to_json());
}

/// FR-007d: markers are invisible when rendered. Rendered HTML keeps them only as HTML
/// comments; outside comments and code, no `plumb:` text appears.
#[test]
fn markers_are_invisible_when_rendered() {
    let root = fixture_dir("validate-clean");
    for rel in [
        "regulations/late-payment.md",
        "rules/payment-terms.md",
        "procedures/invoice-approval.md",
        "definitions/invoice.md",
    ] {
        let src = std::fs::read_to_string(root.join(rel)).unwrap();
        let parser = pulldown_cmark::Parser::new_ext(&src, plumb_core::parse::markdown::options());
        let mut html = String::new();
        pulldown_cmark::html::push_html(&mut html, parser);
        // Remove HTML comments and code blocks (documentation examples are visible on purpose).
        let mut visible = String::new();
        let mut rest = html.as_str();
        while let Some(i) = rest.find("<!--") {
            visible.push_str(&rest[..i]);
            rest = &rest[i..];
            let end = rest.find("-->").map_or(rest.len(), |e| e + 3);
            rest = &rest[end..];
        }
        visible.push_str(rest);
        while let (Some(a), Some(b)) = (visible.find("<pre>"), visible.find("</pre>")) {
            visible.replace_range(a..b + 6, "");
        }
        assert!(
            !visible.contains("plumb:"),
            "{rel} shows a marker:\n{visible}"
        );
    }
}
