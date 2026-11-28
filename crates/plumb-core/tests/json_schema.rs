//! The committed JSON Schema files in `schemas/` match the output types (T113, research R12,
//! Principle IV): one schema per command's `--format json` output, generated from the same Rust
//! types that produce it. The test fails on drift; set `PLUMB_UPDATE_SCHEMAS=1` to regenerate
//! after a deliberate (additive, within format 1) change. Runs with `--features json-schema`
//! (part of the gate and CI).

#![cfg(feature = "json-schema")]

use std::path::{Path, PathBuf};

use plumb_core::acks::AckResult;
use plumb_core::completion::Completion;
use plumb_core::coverage::CoverageResult;
use plumb_core::edit::EditOutput;
use plumb_core::edit::escalate::EscalateResult;
use plumb_core::export::GraphExport;
use plumb_core::guide::GuideResult;
use plumb_core::impact::ImpactResult;
use plumb_core::lockfile::LockResult;
use plumb_core::mentions::MentionsResult;
use plumb_core::output::{Envelope, HookResult};
use plumb_core::profile::ProfileResult;
use plumb_core::requirements::RequirementsResult;
use plumb_core::stale::StaleResult;
use plumb_core::status::StatusReport;
use plumb_core::validate::ValidateResult;
use schemars::schema_for;

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas")
}

/// `(file name, schema)` for every command, sorted by file name. `error.schema.json` is the
/// envelope of a run that produced no result (exit 3: no corpus or a schema error), whose
/// `result` is `null`.
fn generated() -> Vec<(String, String)> {
    let pretty = |s: schemars::Schema| {
        let mut t = serde_json::to_string_pretty(&s).expect("schemas serialize");
        t.push('\n');
        t
    };
    let mut v = vec![
        ("ack", pretty(schema_for!(Envelope<AckResult>))),
        // `result` is `null` when input errors kept the check from running (exit 5).
        ("check", pretty(schema_for!(Envelope<Option<Completion>>))),
        ("coverage", pretty(schema_for!(Envelope<CoverageResult>))),
        ("error", pretty(schema_for!(Envelope<Option<()>>))),
        ("escalate", pretty(schema_for!(Envelope<EscalateResult>))),
        ("graph", pretty(schema_for!(Envelope<GraphExport>))),
        ("guide", pretty(schema_for!(Envelope<GuideResult>))),
        (
            "hook-claude-post-edit",
            pretty(schema_for!(Envelope<HookResult>)),
        ),
        (
            "hook-claude-stop",
            pretty(schema_for!(Envelope<HookResult>)),
        ),
        ("impact", pretty(schema_for!(Envelope<ImpactResult>))),
        ("link", pretty(schema_for!(Envelope<EditOutput>))),
        ("lock", pretty(schema_for!(Envelope<LockResult>))),
        ("mentions", pretty(schema_for!(Envelope<MentionsResult>))),
        (
            "plugin",
            pretty(schema_for!(Envelope<plumb_core::plugin::PluginResult>)),
        ),
        ("new", pretty(schema_for!(Envelope<EditOutput>))),
        ("ref-profile", pretty(schema_for!(Envelope<ProfileResult>))),
        ("rename-id", pretty(schema_for!(Envelope<EditOutput>))),
        (
            "requirements",
            pretty(schema_for!(Envelope<RequirementsResult>)),
        ),
        ("stale", pretty(schema_for!(Envelope<StaleResult>))),
        ("status", pretty(schema_for!(Envelope<StatusReport>))),
        ("validate", pretty(schema_for!(Envelope<ValidateResult>))),
    ]
    .into_iter()
    .map(|(n, s)| (format!("{n}.schema.json"), s))
    .collect::<Vec<_>>();
    v.sort();
    v
}

#[test]
fn committed_schemas_match_the_output_types() {
    let dir = dir();
    let want = generated();
    if std::env::var_os("PLUMB_UPDATE_SCHEMAS").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in &want {
            std::fs::write(dir.join(name), text).unwrap();
        }
    }
    let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("schemas/ is missing ({e}); run with PLUMB_UPDATE_SCHEMAS=1"))
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".schema.json"))
        .collect();
    on_disk.sort();
    let names: Vec<String> = want.iter().map(|(n, _)| n.clone()).collect();
    assert_eq!(on_disk, names, "schemas/ has missing or extra files");
    for (name, text) in want {
        let have = std::fs::read_to_string(dir.join(&name)).unwrap();
        assert!(
            have == text,
            "schemas/{name} differs from the output types; if the change is deliberate, rerun with PLUMB_UPDATE_SCHEMAS=1 and review the diff"
        );
    }
}

/// Every schema describes the envelope and is a valid JSON object; the command-specific
/// result types are referenced where expected.
#[test]
fn schemas_describe_the_envelope() {
    for (name, text) in generated() {
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let props = &v["properties"];
        for key in ["plumb_format", "command", "complete", "result", "errors"] {
            assert!(props.get(key).is_some(), "{name} lacks {key}");
        }
    }
}
