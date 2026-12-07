//! 010 T021, T037, T024: `schemas/related.schema.json` and `schemas/sections.schema.json` match
//! the output types of `plumb related` (both shapes: one subject's list and `--all`'s pairs) and
//! `plumb sections`. Generated like plumb-core's schemas (crates/plumb-core/tests/json_schema.rs,
//! which leaves these files to this test); set `PLUMB_UPDATE_SCHEMAS=1` to regenerate. Runs with `--features json-schema`.

#![cfg(feature = "json-schema")]

use std::path::Path;

use plumb_core::output::Envelope;
use plumb_related::RelatedOutput;
use schemars::schema_for;

#[test]
fn committed_related_schema_matches_the_output_type() {
    let mut want = serde_json::to_string_pretty(&schema_for!(Envelope<RelatedOutput>))
        .expect("schemas serialize");
    want.push('\n');
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/related.schema.json");
    if std::env::var_os("PLUMB_UPDATE_SCHEMAS").is_some() {
        std::fs::write(&path, &want).unwrap();
    }
    let have = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{} is missing ({e}); run with PLUMB_UPDATE_SCHEMAS=1",
            path.display()
        )
    });
    assert!(
        have == want,
        "schemas/related.schema.json differs from the output type; if the change is deliberate, rerun with PLUMB_UPDATE_SCHEMAS=1 and review the diff"
    );
}

/// 010 T024: `schemas/sections.schema.json` matches the output type of `plumb sections`.
#[test]
fn committed_sections_schema_matches_the_output_type() {
    let mut want = serde_json::to_string_pretty(&schema_for!(
        Envelope<plumb_related::sections::SectionsResult>
    ))
    .expect("schemas serialize");
    want.push('\n');
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/sections.schema.json");
    if std::env::var_os("PLUMB_UPDATE_SCHEMAS").is_some() {
        std::fs::write(&path, &want).unwrap();
    }
    let have = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{} is missing ({e}); run with PLUMB_UPDATE_SCHEMAS=1",
            path.display()
        )
    });
    assert!(
        have == want,
        "schemas/sections.schema.json differs from the output type; if the change is deliberate, rerun with PLUMB_UPDATE_SCHEMAS=1 and review the diff"
    );
}
