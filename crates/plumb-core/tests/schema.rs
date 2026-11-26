//! T009: every schema-error fixture produces exactly its expected errors (key + code).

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
    assert!(dirs.len() >= 8, "expected the schema-error fixtures");
    for dir in dirs {
        let text = fs::read_to_string(dir.join("plumb.toml")).unwrap();
        let expected: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("expected.json")).unwrap()).unwrap();
        let expected: Vec<(String, String)> = expected
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["key"].as_str().unwrap().to_string(),
                    e["code"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        let errors = parse_schema(&text).expect_err(&format!("{} must fail", dir.display()));
        let got: Vec<(String, String)> = errors
            .iter()
            .map(|e| (e.key.clone(), e.code.to_string()))
            .collect();
        assert_eq!(got, expected, "fixture {}", dir.display());
    }
}
