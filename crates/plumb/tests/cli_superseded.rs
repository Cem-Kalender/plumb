//! 012 T044 (US6; spec FR-050–FR-053, rows S1–S4, S12–S14, S17; contracts/cli.md "Post-edit
//! hook", "Findings"; contracts/json.md `impact`, `requirements`, `graph`): superseded items
//! through the CLI, the post-edit hook and the MCP `requirements` tool, on temporary copies of
//! `tests/fixtures/ab012-superseded` (loaded by the CLI's discovery; the variants written as its
//! `README.md` lists them). JSON results are compared with the hand-written `expected/*.json`;
//! text lines are written by hand from contracts/cli.md (` (superseded by <addresses>)` at the
//! end of requirement and dependent lines).

mod common;
mod mcp_session;

use std::path::{Path, PathBuf};

use common::{fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::Env;
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const FIXTURE: &str = "ab012-superseded";
/// S1's finding as `plumb validate` prints it (render::finding_line).
const S1_LINE: &str = "notes/ferry.md:7: ref.superseded: `reg-dec@B1` is superseded by `reg-dec@B3`; a hard reference to it depends on what is no longer in force [reg-dec@B1] — fix: point the reference to a replacement and remove this one, or remove it (did you mean `reg-dec@B3`?)";
/// S4: the direct requirement line of `requirements note-ferry`.
const S4_LINE: &str = "direct 1 reg-dec@B1 (hard) via notes/ferry.md:7 (note-ferry requires) — text: | B1 | Ferries leave on the hour. |\\n (superseded by reg-dec@B3)";

/// A temporary project with the fixture at its root (canonical path), `edits` applied as
/// (path, from, to), each `from` occurring exactly once.
fn project(edits: &[(&str, &str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let kb = tmp.path().canonicalize().unwrap();
    mcp_session::copy_dir(&fixture_dir(FIXTURE), &kb);
    for (path, from, to) in edits {
        let p = kb.join(path);
        let text = std::fs::read_to_string(&p).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{path}: {from:?}");
        std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
    }
    (tmp, kb)
}

fn plumb(kb: &Path, json: bool, args: &[&str]) -> common::Output {
    let mut full: Vec<&str> = Vec::new();
    if json {
        full.extend(["--format", "json"]);
    }
    full.extend_from_slice(args);
    run_cli(&full, kb, &WalkdirLister, Some(1))
}

fn json_of(o: &common::Output) -> Value {
    serde_json::from_str(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}{}", o.stdout, o.stderr))
}

fn expected(name: &str) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(fixture_dir(FIXTURE).join(format!("expected/{name}.json")))
            .unwrap(),
    )
    .unwrap()
}

/// Whether `superseded_by` occurs anywhere in `v`.
fn has_superseded_by(v: &Value) -> bool {
    match v {
        Value::Object(m) => m.contains_key("superseded_by") || m.values().any(has_superseded_by),
        Value::Array(a) => a.iter().any(has_superseded_by),
        _ => false,
    }
}

fn run_stdin(args: &[&str], cwd: &Path, stdin: &str) -> common::Output {
    let env = Env {
        cwd: cwd.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: None,
        home: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb"];
    full.extend_from_slice(args);
    let code = plumb::run_io(full, &env, &mut stdin.as_bytes(), &mut out, &mut err);
    common::Output {
        code,
        stdout: String::from_utf8(out).unwrap(),
        stderr: String::from_utf8(err).unwrap(),
    }
}

/// The post-edit hook's context after an edit of `rel`.
fn post_edit(dir: &Path, rel: &str) -> String {
    let stdin = json!({
        "session_id": "00000000-0000-0000-0000-000000000000",
        "transcript_path": "transcript.jsonl",
        "cwd": dir.to_string_lossy(),
        "permission_mode": "default",
        "hook_event_name": "PostToolUse",
        "tool_name": "Edit",
        "tool_input": {"file_path": dir.join(rel).to_string_lossy(), "old_string": "a", "new_string": "b", "replace_all": false},
        "tool_response": {"filePath": dir.join(rel).to_string_lossy(), "success": true}
    })
    .to_string();
    let out = run_stdin(&["hook", "claude", "post-edit"], dir, &stdin);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// S1: `plumb validate`: exit 1, the finding line; JSON `result` equals
/// `expected/validate.json`.
#[test]
fn s01_validate_text_and_json() {
    let (_t, kb) = project(&[]);
    let t = plumb(&kb, false, &["validate"]);
    assert_eq!(t.code, 1, "{}{}", t.stdout, t.stderr);
    assert_eq!(t.stdout.lines().next(), Some(S1_LINE), "{}", t.stdout);
    assert_eq!(t.stdout.lines().count(), 2, "{}", t.stdout);
    let j = plumb(&kb, true, &["validate"]);
    assert_eq!(j.code, 1);
    assert_eq!(json_of(&j)["result"], expected("validate"));
}

/// S2: `requirements note-quay --soft`: the soft entry `reg-dec@B1` carries `superseded_by`
/// and its text line the suffix.
#[test]
fn s02_requirements_soft_text_and_json() {
    let (_t, kb) = project(&[]);
    let j = json_of(&plumb(&kb, true, &["requirements", "note-quay", "--soft"]));
    let soft = &j["result"]["soft"];
    assert_eq!(soft[0]["address"], "reg-dec@B1", "{soft}");
    assert_eq!(soft[0]["superseded_by"], json!(["reg-dec@B3"]), "{soft}");
    let t = plumb(&kb, false, &["requirements", "note-quay", "--soft"]);
    let line = t
        .stdout
        .lines()
        .find(|l| l.starts_with("soft 1 reg-dec@B1 "))
        .unwrap_or_else(|| panic!("{}", t.stdout));
    assert!(line.ends_with(" (superseded by reg-dec@B3)"), "{line}");
}

/// S3: `impact reg-dec@B1`: JSON `result` equals `expected/impact.json` (`superseded_by` on the
/// result); the text names the target's status on a line of its own after the queried items.
#[test]
fn s03_impact_text_and_json() {
    let (_t, kb) = project(&[]);
    let j = plumb(&kb, true, &["impact", "reg-dec@B1"]);
    assert_eq!(j.code, 0, "{}", j.stdout);
    assert_eq!(json_of(&j)["result"], expected("impact"));
    let t = plumb(&kb, false, &["impact", "reg-dec@B1"]);
    let lines: Vec<&str> = t.stdout.lines().collect();
    assert_eq!(
        lines[..4],
        [
            "queried reg-dec",
            "queried reg-dec@B1",
            "target reg-dec@B1 (superseded by reg-dec@B3)",
            "direct 1 note-ferry (hard) via notes/ferry.md:7",
        ],
        "{}",
        t.stdout
    );
}

/// S3 for a superseded dependent (FR-053: `superseded_by` on every `ImpactEntry`): in the S5
/// variant `note-old` (superseded by `note-new`) requires `note-quay`; `impact note-quay` lists
/// `note-old` with `superseded_by` and the suffix; the result (note-quay) has none.
#[test]
fn s03_impact_superseded_dependent() {
    let (_t, kb) = project(&[
        (
            "notes/new.md",
            "title: New harbour plan\n---",
            "title: New harbour plan\nrefs:\n  supersedes:\n    - note-old\n---",
        ),
        (
            "notes/old.md",
            "title: Old harbour plan\n---",
            "title: Old harbour plan\nrefs:\n  requires:\n    - note-quay\n---",
        ),
    ]);
    let j = json_of(&plumb(&kb, true, &["impact", "note-quay"]));
    let d = &j["result"]["direct"];
    assert_eq!(d[0]["address"], "note-old", "{d}");
    assert_eq!(d[0]["superseded_by"], json!(["note-new"]), "{d}");
    assert!(j["result"].get("superseded_by").is_none(), "{j}");
    let t = plumb(&kb, false, &["impact", "note-quay"]);
    assert!(
        t.stdout
            .lines()
            .any(|l| l == "direct 1 note-old (hard) via notes/old.md:7 (superseded by note-new)"),
        "{}",
        t.stdout
    );
    assert!(!t.stdout.contains("target "), "{}", t.stdout);
}

/// S4: `requirements note-ferry`: JSON `result` equals `expected/requirements.json`; the text
/// line ends with the suffix.
#[test]
fn s04_requirements_text_and_json() {
    let (_t, kb) = project(&[]);
    let j = plumb(&kb, true, &["requirements", "note-ferry"]);
    assert_eq!(json_of(&j)["result"], expected("requirements"));
    let t = plumb(&kb, false, &["requirements", "note-ferry"]);
    let lines: Vec<&str> = t.stdout.lines().collect();
    assert_eq!(lines[..2], ["item note-ferry", S4_LINE], "{}", t.stdout);
}

/// S4, the queried target superseded: `requirements reg-dec@B1` names the target's status on a
/// line after its items; JSON `superseded_by` on the result.
#[test]
fn s04_requirements_of_superseded_target() {
    let (_t, kb) = project(&[]);
    let j = json_of(&plumb(&kb, true, &["requirements", "reg-dec@B1"]));
    assert_eq!(j["result"]["superseded_by"], json!(["reg-dec@B3"]), "{j}");
    let t = plumb(&kb, false, &["requirements", "reg-dec@B1"]);
    let lines: Vec<&str> = t.stdout.lines().collect();
    assert_eq!(
        lines[..3],
        [
            "item reg-dec",
            "item reg-dec@B1",
            "target reg-dec@B1 (superseded by reg-dec@B3)"
        ],
        "{}",
        t.stdout
    );
}

/// S12: `replaces = "yes"`: exit 3, the schema error.
#[test]
fn s12_schema_error_exit_3() {
    let kb = fixture_dir("ab012-superseded-errors").join("not-a-bool");
    let j = plumb(&kb, true, &["validate"]);
    assert_eq!(j.code, 3, "{}", j.stdout);
    let e = &json_of(&j)["errors"][0];
    assert_eq!(e["key"], "ref_types.supersedes.replaces", "{e}");
    assert_eq!(e["code"], "invalid-value", "{e}");
}

/// S13: without `replaces`, `validate`, `impact`, `requirements`, `graph` and the post-edit hook
/// show nothing of US6: no `superseded_by` member, no suffix, no `ref.superseded`.
#[test]
fn s13_without_replaces_no_member() {
    let (_t, kb) = project(&[("plumb.toml", "replaces = true\n", "")]);
    let v = plumb(&kb, true, &["validate"]);
    assert_eq!(v.code, 0, "{}", v.stdout);
    for args in [
        &["impact", "reg-dec@B1", "--soft"][..],
        &["requirements", "note-ferry", "--soft"],
        &["requirements", "reg-dec@B1"],
        &["graph"],
    ] {
        let j = json_of(&plumb(&kb, true, args));
        assert!(!has_superseded_by(&j), "{args:?}: {j}");
        let t = plumb(&kb, false, args);
        assert!(!t.stdout.contains("superseded"), "{args:?}: {}", t.stdout);
    }
    assert!(!post_edit(&kb, "notes/ferry.md").contains("superseded"));
}

/// S14: `graph --format json`: `result` equals `expected/graph.json` (exit 1: S1's finding makes
/// the export incomplete); the text summary counts the superseded nodes.
#[test]
fn s14_graph_json_and_text() {
    let (_t, kb) = project(&[]);
    let j = plumb(&kb, true, &["graph"]);
    assert_eq!(j.code, 1, "{}", j.stdout);
    assert_eq!(json_of(&j)["result"], expected("graph"));
    let t = plumb(&kb, false, &["graph"]);
    assert_eq!(
        t.stdout.lines().next(),
        Some(
            "plumb graph: 12 nodes (5 files, 7 sections), 3 edges (1 hard, 2 soft), 0 cycle components, 1 superseded node"
        ),
        "{}",
        t.stdout
    );
    // Only `ref.superseded` findings, whose references are edges: nothing is missing (review
    // 012-us6-1).
    assert_eq!(
        t.stdout.lines().last(),
        Some(
            "plumb graph: incomplete: 1 finding; every reference with a finding (ref.superseded) is in the graph"
        ),
        "{}",
        t.stdout
    );
}

/// S17: the post-edit hook after editing `notes/ferry.md`: its requirements line for
/// `reg-dec@B1` ends "(superseded by reg-dec@B3)".
#[test]
fn s17_post_edit_requirements_line() {
    let (_t, kb) = project(&[]);
    let ctx = post_edit(&kb, "notes/ferry.md");
    let lines: Vec<&str> = ctx.lines().filter(|l| l.contains("reg-dec@B1")).collect();
    assert!(
        lines
            .iter()
            .any(|l| l.contains("requires") && l.ends_with(" (superseded by reg-dec@B3)")),
        "{ctx}"
    );
}

/// S17, dependents: the post-edit hook after editing `notes/quay.md` in the S5 variant where
/// `note-old` requires `note-quay`: the dependent line of `note-old` ends with the suffix.
#[test]
fn s17_post_edit_dependent_line() {
    let (_t, kb) = project(&[
        (
            "notes/new.md",
            "title: New harbour plan\n---",
            "title: New harbour plan\nrefs:\n  supersedes:\n    - note-old\n---",
        ),
        (
            "notes/old.md",
            "title: Old harbour plan\n---",
            "title: Old harbour plan\nrefs:\n  requires:\n    - note-quay\n---",
        ),
    ]);
    let ctx = post_edit(&kb, "notes/quay.md");
    assert!(
        ctx.lines()
            .any(|l| l.contains("note-old (hard)") && l.ends_with(" (superseded by note-new)")),
        "{ctx}"
    );
}

/// MCP parity (Principle IV): the `requirements` tool's `structuredContent.result` equals the
/// CLI's JSON result, and its text carries the suffix.
#[test]
fn s04_mcp_requirements_equals_the_cli() {
    let (_t, kb) = project(&[]);
    let cli = json_of(&plumb(&kb, true, &["requirements", "note-ferry"]));
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "requirements", "arguments": {"target": "note-ferry"}}})
        .to_string(),
    )];
    let s = serve(&["--root", "."], &kb, steps, None, &WalkdirLister);
    assert_eq!(s.code, 0, "{}", s.stderr);
    let v: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    let r = &v["result"];
    assert_eq!(r["structuredContent"]["result"], cli["result"]);
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(text.contains(S4_LINE), "{text}");
}
