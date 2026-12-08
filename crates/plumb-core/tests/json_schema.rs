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

/// The members serialized with `skip_serializing_if` in the Rust sources of every crate, as
/// `(struct, member)`: a struct field whose `#[serde(...)]` attributes name
/// `skip_serializing_if`, under its serialized name (`rename`); a struct that flattens another
/// (`#[serde(flatten)]`) also has the other's.
fn skipped_members() -> Vec<(String, String)> {
    fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                rust_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    fn struct_name(line: &str) -> Option<&str> {
        let rest = line.trim_start();
        let rest = rest
            .strip_prefix("pub(crate) ")
            .or_else(|| rest.strip_prefix("pub "))
            .unwrap_or(rest);
        let rest = rest.strip_prefix("struct ")?;
        let end = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        Some(&rest[..end])
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for e in std::fs::read_dir(&crates).unwrap() {
        let src = e.unwrap().path().join("src");
        if src.is_dir() {
            rust_files(&src, &mut files);
        }
    }
    files.sort();
    let mut out = Vec::new();
    // (outer struct, flattened type).
    let mut flattened: Vec<(String, String)> = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        let mut current: Option<String> = None;
        let (mut skipped, mut rename, mut flatten) = (false, None::<String>, false);
        for line in text.lines() {
            let t = line.trim();
            if let Some(name) = struct_name(line) {
                current = Some(name.to_string());
                (skipped, rename, flatten) = (false, None, false);
                continue;
            }
            if t.starts_with("#[serde(") {
                skipped |= t.contains("skip_serializing_if");
                flatten |= t.contains("flatten");
                if let Some(r) = t.split("rename = \"").nth(1) {
                    rename = r.split('"').next().map(str::to_string);
                }
                continue;
            }
            if t.starts_with("#[") || t.starts_with("//") {
                continue;
            }
            if skipped || flatten {
                let field = t.strip_prefix("pub ").unwrap_or(t);
                let (name, ty) = field.split_once(':').unwrap();
                let s = current
                    .clone()
                    .unwrap_or_else(|| panic!("{}: {t} outside a struct", f.display()));
                if skipped {
                    out.push((s.clone(), rename.take().unwrap_or(name.trim().to_string())));
                }
                if flatten {
                    let ty = ty.trim().trim_end_matches(',');
                    let ty = ty.rsplit("::").next().unwrap_or(ty);
                    flattened.push((s, ty.to_string()));
                }
            }
            (skipped, rename, flatten) = (false, None, false);
        }
    }
    loop {
        let more: Vec<(String, String)> = flattened
            .iter()
            .flat_map(|(outer, inner)| {
                out.iter()
                    .filter(move |(s, _)| s == inner)
                    .map(move |(_, m)| (outer.clone(), m.clone()))
            })
            .filter(|p| !out.contains(p))
            .collect();
        if more.is_empty() {
            break;
        }
        out.extend(more);
    }
    out.sort();
    out.dedup();
    out
}

/// 011 Polish: a member omitted from the output when empty (`skip_serializing_if`) is never
/// `required` in a committed schema, or a strict validator would reject normal output. Checked
/// for every such member of every crate against every schema in `schemas/` whose definition of
/// that struct has the member.
#[test]
fn skipped_members_are_never_required() {
    let members = skipped_members();
    let mut checked = std::collections::BTreeSet::new();
    let mut required = Vec::new();
    for e in std::fs::read_dir(dir()).unwrap() {
        let p = e.unwrap().path();
        if !p.to_string_lossy().ends_with(".schema.json") {
            continue;
        }
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        let mut defs: Vec<(&str, &serde_json::Value)> = v["$defs"]
            .as_object()
            .map(|m| m.iter().map(|(k, d)| (k.as_str(), d)).collect())
            .unwrap_or_default();
        defs.push((v["title"].as_str().unwrap_or_default(), &v));
        for (name, def) in defs {
            for (s, m) in &members {
                if s != name || def["properties"].get(m).is_none() {
                    continue;
                }
                checked.insert((s.clone(), m.clone()));
                let req = def["required"].as_array();
                if req.is_some_and(|r| r.iter().any(|x| x == m.as_str())) {
                    let file = p.file_name().unwrap().to_string_lossy().into_owned();
                    required.push(format!("{file}: {s}.{m}"));
                }
            }
        }
    }
    required.sort();
    required.dedup();
    assert!(
        required.is_empty(),
        "members omitted when empty are required in the schemas (add #[serde(default)]):\n{}",
        required.join("\n")
    );
    // The check reaches the members it is about (008 and 011), so a parsing slip cannot pass it
    // vacuously.
    for (s, m) in [
        ("UnresolvedPath", "matches"),
        ("MentionsResult", "common_terms"),
        ("MentionsResult", "ambiguous_paths"),
        ("MentionsResult", "unresolved_paths"),
        ("MentionsConfigView", "quiet_terms"),
        ("MentionCounts", "unresolved_paths"),
        ("StatusMentions", "ambiguous_paths"),
        ("Candidate", "anchor_name_required"),
        // Flattened: `RelatedEntry` and `SectionSegment` carry `Candidate`'s members.
        ("RelatedEntry", "anchor_name_required"),
        ("SectionSegment", "anchor_name_required"),
    ] {
        assert!(
            checked.contains(&(s.to_string(), m.to_string())),
            "{s}.{m} not checked; checked: {checked:?}"
        );
    }
}
