//! T009: every schema-error fixture produces exactly its expected errors (key, code, message).

use std::fs;
use std::path::Path;

use plumb_core::schema::parse_schema;
use serde_json::Value;

#[test]
fn schema_error_fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/schema-errors");
    let mut dirs: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dirs.sort();
    assert!(dirs.len() >= 11, "expected the schema-error fixtures");
    for dir in dirs {
        let text = fs::read_to_string(dir.join("plumb.toml")).unwrap();
        let expected: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("expected.json")).unwrap()).unwrap();
        let expected: Vec<(String, String, String)> = expected
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["key"].as_str().unwrap().to_string(),
                    e["code"].as_str().unwrap().to_string(),
                    e["message"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        let errors = parse_schema(&text).expect_err(&format!("{} must fail", dir.display()));
        let got: Vec<(String, String, String)> = errors
            .iter()
            .map(|e| (e.key.clone(), e.code.to_string(), e.message.clone()))
            .collect();
        assert_eq!(got, expected, "fixture {}", dir.display());
    }
}

/// examples/schema/plumb.toml and the copy in contracts/schema-toml.md must stay identical.
#[test]
fn example_schema_matches_contract() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = fs::read_to_string(root.join("examples/schema/plumb.toml")).unwrap();
    let contract =
        fs::read_to_string(root.join("specs/001-plumb-consistency-cli/contracts/schema-toml.md"))
            .unwrap();
    let start = contract.find("```toml\n").unwrap() + "```toml\n".len();
    let end = start + contract[start..].find("```").unwrap();
    assert_eq!(&contract[start..end], example);
}

/// Fixture schemas are the example schema, possibly extended (extra types, fields, constraints):
/// every line of examples/schema/plumb.toml appears in each fixture's plumb.toml, in order, so
/// a change to the example (such as a new exclude pattern) cannot silently drift.
#[test]
fn fixture_schemas_extend_the_example_schema() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = fs::read_to_string(root.join("examples/schema/plumb.toml")).unwrap();
    let mut checked = 0;
    // Every fixture schema at any depth (e.g. terms/broken), except the deliberately invalid
    // ones under schema-errors.
    let mut dirs = vec![root.join("tests/fixtures")];
    let mut schemas = Vec::new();
    while let Some(dir) = dirs.pop() {
        for e in fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() && !p.ends_with("schema-errors") {
                schemas.push(p.join("plumb.toml"));
                dirs.push(p);
            }
        }
    }
    schemas.sort();
    for path in schemas {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let mut lines = text.lines();
        for want in example.lines() {
            assert!(
                lines.any(|l| l == want),
                "{}: missing or out of order: {want:?}",
                path.display()
            );
        }
        checked += 1;
    }
    assert!(checked >= 12, "{checked}");
}
