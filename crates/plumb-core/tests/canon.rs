//! Canonicalization pairs (T062, FR-020): every directory under `tests/fixtures/canon/` holds a
//! hand-written `before.md` / `after.md` pair and `expected.json` saying whether the file
//! fingerprint and the listed section fingerprints are the `same` or `different`.

mod common;

use common::fixture_dir;
use plumb_core::model::RelPath;
use plumb_core::parse::{Document, parse_document};
use plumb_core::schema::parse_schema;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Expected {
    rule: String,
    file: String,
    /// `[anchor before, anchor after, same|different]`.
    sections: Vec<(String, String, String)>,
    /// `crlf-bom`: `after.md` is `before.md` with CRLF line endings and a UTF-8 BOM, derived
    /// here so git's eol handling cannot change it.
    derive: Option<String>,
}

fn doc(text: &str) -> Document {
    let schema = parse_schema(include_str!("../../../examples/schema/plumb.toml")).unwrap();
    parse_document(
        &RelPath::new("rules/canon.md").unwrap(),
        &plumb_core::normalize(text),
        &schema,
    )
}

fn section_fp<'a>(d: &'a Document, anchor: &str, pair: &str) -> &'a str {
    d.sections
        .iter()
        .find(|s| s.anchor.as_str() == anchor)
        .unwrap_or_else(|| panic!("{pair}: no section `{anchor}`"))
        .fingerprint
        .as_str()
}

fn verdict(a: &str, b: &str) -> &'static str {
    if a == b { "same" } else { "different" }
}

fn is_fp(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[test]
fn every_canon_pair_matches_its_expectation() {
    let root = fixture_dir("canon");
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert!(names.len() >= 40, "{names:?}");
    let mut failures = Vec::new();
    for name in &names {
        let dir = root.join(name);
        let exp: Expected =
            serde_json::from_str(&std::fs::read_to_string(dir.join("expected.json")).unwrap())
                .unwrap();
        let before = std::fs::read_to_string(dir.join("before.md")).unwrap();
        let after = match exp.derive.as_deref() {
            Some("crlf-bom") => format!("\u{feff}{}", before.replace('\n', "\r\n")),
            Some(other) => panic!("{name}: unknown derive `{other}`"),
            None => std::fs::read_to_string(dir.join("after.md")).unwrap(),
        };
        let (b, a) = (doc(&before), doc(&after));
        assert!(is_fp(&b.fingerprint) && is_fp(&a.fingerprint), "{name}");
        let got = verdict(&b.fingerprint, &a.fingerprint);
        if got != exp.file {
            failures.push(format!(
                "{name} ({}): file {got}, want {}",
                exp.rule, exp.file
            ));
        }
        for (sb, sa, want) in &exp.sections {
            let got = verdict(section_fp(&b, sb, name), section_fp(&a, sa, name));
            if got != want {
                failures.push(format!(
                    "{name} ({}): section {sb}->{sa} {got}, want {want}",
                    exp.rule
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every FR-020a/b/c/d rule named in the spec has at least one pair (FR-020).
#[test]
fn every_rule_has_a_pair() {
    let root = fixture_dir("canon");
    let rules: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path().join("expected.json");
            let v: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
            v["rule"].as_str().unwrap().to_string()
        })
        .collect();
    for needle in [
        "FR-020a whitespace",
        "FR-020a blank lines",
        "FR-020a line endings",
        "FR-020a indentation",
        "FR-020a reflow",
        "FR-020a list marker style",
        "FR-020a emphasis marker style",
        "FR-020a whitespace inside markers",
        "R3 rule 3 tight vs loose list",
        "FR-020b text",
        "FR-020b number",
        "FR-020b link target",
        "FR-020b table cell",
        "FR-020b heading text",
        "FR-020b adding emphasis",
        "FR-020b removing emphasis",
        "FR-020b adding a list item",
        "FR-020b removing a list item",
        "FR-020c whitespace in a code block is content",
        "FR-020c whitespace in inline code is content",
        "FR-020c remaining structural difference",
        "FR-020c frontmatter key order",
        "FR-020c frontmatter quoting style",
        "FR-020c frontmatter value change",
        "FR-020d adding an anchor marker",
        "FR-020d removing an anchor marker",
        "FR-020d rewriting an anchor marker",
        "FR-020d adding a reference marker",
        "FR-020d removing a reference marker",
        "FR-020d rewriting a reference marker",
        "FR-020d adding a frontmatter reference",
        "FR-020d removing a frontmatter reference",
        "FR-020d rewriting a frontmatter reference",
        "FR-020d marker change together with a text change",
    ] {
        assert!(rules.iter().any(|r| r == needle), "no pair for {needle}");
    }
}
