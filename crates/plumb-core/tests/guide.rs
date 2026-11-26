//! Golden tests of `plumb guide` (T106, US8, FR-037/FR-038): the generated skill against
//! hand-written expectations, the JSON result, the `--check` comparison and determinism.

mod common;

use std::fs;

use common::fixture_dir;
use plumb_core::guide::{CheckStatus, DEFAULT_PATH, GuideResult, check, generate};
use plumb_core::output::Envelope;
use plumb_core::schema::{Schema, parse_schema};

fn schema_text(fixture: &str) -> String {
    fs::read_to_string(fixture_dir(fixture).join("plumb.toml")).unwrap()
}

fn schema(fixture: &str) -> Schema {
    parse_schema(&schema_text(fixture)).unwrap()
}

fn read(fixture: &str, file: &str) -> String {
    fs::read_to_string(fixture_dir(fixture).join(file)).unwrap()
}

/// Line-by-line comparison, so a failure shows the first differing line.
fn assert_text_eq(actual: &str, expected: &str) {
    for (i, (a, e)) in actual.lines().zip(expected.lines()).enumerate() {
        assert_eq!(a, e, "line {}", i + 1);
    }
    assert_eq!(actual, expected);
}

#[test]
fn golden_example_schema() {
    assert_text_eq(
        &generate(&schema("guide/example")),
        &read("guide/example", "expected-SKILL.md"),
    );
}

/// Field kinds, no terms, no excludes, a hard type that allows cycles, a class selector, `max`,
/// a type without fields, a multi-line description and a name that needs quoting.
#[test]
fn golden_all_kinds() {
    assert_text_eq(
        &generate(&schema("guide/kinds")),
        &read("guide/kinds", "expected-SKILL.md"),
    );
}

/// Scenario 1 / Principle II: changing one description changes exactly that line.
#[test]
fn changed_description_changes_only_its_line() {
    let before = generate(&schema("guide/example"));
    let after = generate(&schema("guide/changed"));
    let diff: Vec<(&str, &str)> = before
        .lines()
        .zip(after.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(before.lines().count(), after.lines().count());
    assert_eq!(
        diff,
        [(
            "Related reading. Informational.",
            "Background reading on a related topic. Informational."
        )]
    );
}

/// Scenario 2: byte-identical for the same schema, whatever the order of its tables.
#[test]
fn deterministic_output() {
    let text = schema_text("guide/example");
    let first = generate(&parse_schema(&text).unwrap());
    assert_eq!(first, generate(&parse_schema(&text).unwrap()));
    // Swap table order: `regulation` after the other doc types, `requires` after the other
    // ref types (constraints keep their written order: it is part of the schema).
    let at = |needle: &str| text.find(needle).unwrap();
    let (a, b, c, d, e) = (
        at("[doc_types.regulation]"),
        at("[doc_types.rule]"),
        at("[ref_types.requires]"),
        at("[ref_types.uses-term]"),
        at("[[constraints]]"),
    );
    let moved = [
        &text[..a],
        &text[b..c],
        &text[a..b],
        &text[d..e],
        &text[c..d],
        &text[e..],
    ]
    .concat();
    assert_ne!(moved, text);
    let reordered_schema = parse_schema(&moved).unwrap();
    assert_eq!(reordered_schema, parse_schema(&text).unwrap());
    assert_eq!(first, generate(&reordered_schema));
}

/// Scenario 3 / FR-038: committed guidance generated from an older schema is out of date.
#[test]
fn check_detects_outdated_guidance() {
    let committed = read("guide/changed", ".claude/skills/plumb/SKILL.md");
    assert_eq!(
        check(&schema("guide/changed"), Some(&committed)),
        CheckStatus::Mismatch
    );
    assert_eq!(
        check(&schema("guide/example"), Some(&committed)),
        CheckStatus::Match
    );
    assert_eq!(check(&schema("guide/example"), None), CheckStatus::Mismatch);
    // Line endings and a byte-order mark are not content (a CRLF checkout still matches).
    let crlf = format!("\u{feff}{}", committed.replace('\n', "\r\n"));
    assert_eq!(
        check(&schema("guide/example"), Some(&crlf)),
        CheckStatus::Match
    );
    let edited = committed.replace("Official short title.", "Official title.");
    assert_eq!(
        check(&schema("guide/example"), Some(&edited)),
        CheckStatus::Mismatch
    );
}

/// contracts/output-json.md: `{ "path": RelPath, "check": "match" | "mismatch" | null }`.
#[test]
fn golden_json_result() {
    let json = |check| {
        Envelope::new(
            "guide",
            true,
            GuideResult {
                path: DEFAULT_PATH.to_string(),
                check,
            },
            vec![],
        )
        .to_json()
    };
    assert_eq!(
        json(Some(CheckStatus::Mismatch)),
        r#"{
  "plumb_format": 1,
  "command": "guide",
  "complete": true,
  "result": {
    "path": ".claude/skills/plumb/SKILL.md",
    "check": "mismatch"
  },
  "errors": []
}
"#
    );
    assert!(json(Some(CheckStatus::Match)).contains(r#""check": "match""#));
    assert!(json(None).contains(r#""check": null"#));
}
