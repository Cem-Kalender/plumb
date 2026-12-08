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
use plumb_core::output::{Envelope, HookResult, ViewReport};
use plumb_core::profile::ProfileResult;
use plumb_core::requirements::RequirementsResult;
use plumb_core::stale::StaleResult;
use plumb_core::status::StatusReport;
use plumb_core::validate::ValidateResult;
use schemars::schema_for;

/// `T` or `null`, as `Option<T>` serializes, but always present: schemars makes an `Option`
/// field optional, while the envelope always writes `result` (`null` on exit 3). Used only to
/// describe the `view` envelope as contracts/view.schema.json does (004 T016); the output is
/// the same bytes as `Envelope<Option<ViewReport>>`.
struct OrNull<T>(#[allow(dead_code)] Option<T>);

impl<T: schemars::JsonSchema> schemars::JsonSchema for OrNull<T> {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        format!("OrNull_{}", T::schema_name()).into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(g: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "anyOf": [g.subschema_for::<T>(), { "type": "null" }] })
    }
}

impl<T: serde::Serialize> serde::Serialize for OrNull<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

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
        // 010 US1: `plumb anchor`.
        (
            "anchor",
            pretty(schema_for!(
                Envelope<plumb_core::edit::anchor::AnchorResult>
            )),
        ),
        // 009 US2: `plumb adopt`.
        (
            "adopt",
            pretty(schema_for!(Envelope<plumb_core::edit::adopt::AdoptResult>)),
        ),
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
        // 009: `result` is `null` when `init` ran into an input error before a draft existed
        // (a missing `--root`, a failed write).
        (
            "init",
            pretty(schema_for!(Envelope<OrNull<plumb_core::draft::InitResult>>)),
        ),
        ("link", pretty(schema_for!(Envelope<EditOutput>))),
        ("lock", pretty(schema_for!(Envelope<LockResult>))),
        ("mentions", pretty(schema_for!(Envelope<MentionsResult>))),
        // 006 US4: `mentions --apply` and `mentions --review` (contracts/cli.md).
        (
            "mentions-apply",
            pretty(schema_for!(Envelope<plumb_core::review::ApplyResult>)),
        ),
        (
            "mentions-review",
            pretty(schema_for!(Envelope<plumb_core::review::ReviewResult>)),
        ),
        (
            "notlink",
            pretty(schema_for!(Envelope<plumb_core::notlinks::NotlinkResult>)),
        ),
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
        (
            "skill",
            pretty(schema_for!(Envelope<plumb_core::skills::SkillResult>)),
        ),
        ("stale", pretty(schema_for!(Envelope<StaleResult>))),
        ("status", pretty(schema_for!(Envelope<StatusReport>))),
        ("validate", pretty(schema_for!(Envelope<ValidateResult>))),
        // `result` is `null` on a schema error (exit 3), as contracts/view.schema.json allows,
        // and always present.
        ("view", pretty(schema_for!(Envelope<OrNull<ViewReport>>))),
    ]
    .into_iter()
    .map(|(n, s)| (format!("{n}.schema.json"), s))
    .collect::<Vec<_>>();
    v.sort();
    v
}

/// Schemas of output types outside plumb-core (010 research R1: the advisory crate), each
/// checked by its own crate's test.
const OTHER_CRATES: &[&str] = &[
    // crates/plumb-related/tests/json_schema.rs
    "related.schema.json",
    // crates/plumb-related/tests/json_schema.rs (010 US4)
    "sections.schema.json",
];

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
        .filter(|n| !OTHER_CRATES.contains(&n.as_str()))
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

#[path = "common/schema_check.rs"]
mod schema_check;

/// 004 T016: the generated `schemas/view.schema.json` accepts and rejects the same documents as
/// the contract's expected schema (specs/004-knowledge-graph-view/contracts/view.schema.json):
/// one valid report (and one with `result: null`), one with each required field missing (at
/// every level of the contract), and one with a wrong `op`.
#[test]
fn view_schema_matches_the_contract() {
    use serde_json::{Value, json};
    let read = |p: PathBuf| -> Value {
        serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap()
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let generated = read(dir().join("view.schema.json"));
    let contract = read(root.join("specs/004-knowledge-graph-view/contracts/view.schema.json"));

    let valid = json!({
        "plumb_format": 1,
        "command": "view",
        "complete": false,
        "result": {
            "written": true,
            "path": "plumb-view.html",
            "bytes": 192413,
            "title": "Control catalogue",
            "documents": 19,
            "links": 23,
            "groups": 2,
            "grouping": ["family", "dir"],
            "text": true,
            "excluded": { "documents": 5, "by": [
                { "field": "status", "op": "=", "value": "withdrawn", "documents": 5 }
            ] },
            "hidden_ref_types": ["related"],
            "ungrouped": [{ "key": "family", "group": "(no family)", "documents": 2 }],
            "not_shown": { "documents": 1, "references": 2 },
            "findings": [{
                "rule": "ref.unknown-target", "path": "rules/a.md", "line": 3,
                "value": "rule-x", "message": "m", "fix": "f", "related": []
            }]
        },
        "errors": [{ "kind": "input", "path": null, "line": null, "key": null, "code": "write",
                     "message": "m", "cwd": null, "resolved": null }]
    });
    let both = |v: &Value| {
        (
            schema_check::is_valid(&generated, v),
            schema_check::is_valid(&contract, v),
        )
    };
    assert_eq!(both(&valid), (true, true), "the valid report");
    let mut null_result = valid.clone();
    null_result["result"] = Value::Null;
    assert_eq!(both(&null_result), (true, true), "result null (exit 3)");

    // Every required field of the contract, at each level of the sample.
    let required: [(&[&str], &[&str]); 8] = [
        (
            &[],
            &["plumb_format", "command", "complete", "result", "errors"],
        ),
        (
            &["result"],
            &[
                "written",
                "path",
                "bytes",
                "title",
                "documents",
                "links",
                "groups",
                "grouping",
                "text",
                "excluded",
                "hidden_ref_types",
                "ungrouped",
                "not_shown",
                "findings",
            ],
        ),
        (&["result", "excluded"], &["documents", "by"]),
        (
            &["result", "excluded", "by", "0"],
            &["field", "op", "value", "documents"],
        ),
        (
            &["result", "ungrouped", "0"],
            &["key", "group", "documents"],
        ),
        (&["result", "not_shown"], &["documents", "references"]),
        (
            &["result", "findings", "0"],
            &["rule", "path", "line", "value", "message", "fix", "related"],
        ),
        (&["errors", "0"], &["kind", "message"]),
    ];
    let mut cases = 0;
    for (at, keys) in required {
        for key in keys {
            let mut v = valid.clone();
            let mut node = &mut v;
            for seg in at {
                node = match seg.parse::<usize>() {
                    Ok(i) => &mut node[i],
                    Err(_) => &mut node[*seg],
                };
            }
            assert!(
                node.as_object_mut().unwrap().remove(*key).is_some(),
                "{at:?}.{key}"
            );
            assert_eq!(both(&v), (false, false), "missing {at:?}.{key}");
            cases += 1;
        }
    }
    // 5 + 14 + 2 + 4 + 3 + 2 + 7 + 2 required fields.
    assert_eq!(cases, 39);

    let mut wrong_op = valid.clone();
    wrong_op["result"]["excluded"]["by"][0]["op"] = json!("==");
    assert_eq!(both(&wrong_op), (false, false), "op ==");
}
