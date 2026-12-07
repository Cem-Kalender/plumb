//! 008 T005 (US1; spec FR-005, contracts/cli.md "US1: ambiguous paths", "US1 and US2: `status`
//! and post-edit hook"): ambiguous paths through the CLI, the MCP tool and the post-edit hook on
//! the synthetic fixture `tests/fixtures/resolution-paths/` (rows P7, P8 and P12 are its
//! ambiguous paths). Expectations are written by hand from the spec and the contracts; the
//! `mentions --all` goldens were reviewed by hand against `expected/outcomes.json`.

mod common;
mod mcp_session;

use std::path::Path;

use common::{assert_deterministic, fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::Env;
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const B: &str = "services/billing/CLAUDE.md";
const F: &str = "services/billing/docs/guide/invoicing.md";

fn corpus() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    mcp_session::copy_dir(&fixture_dir("resolution-paths"), dir.path());
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

/// The ambiguous paths of a `mentions` result as (path, line, column, source, text, candidate
/// paths).
fn ambiguous(v: &Value) -> Vec<(String, u64, u64, String, String, Vec<String>)> {
    v["result"]["ambiguous_paths"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    let s = |k: &str| x[k].as_str().unwrap().to_string();
                    (
                        s("path"),
                        x["line"].as_u64().unwrap(),
                        x["column"].as_u64().unwrap(),
                        s("source"),
                        s("text"),
                        x["candidates"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|c| c["path"].as_str().unwrap().to_string())
                            .collect(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn row(
    path: &str,
    line: u64,
    column: u64,
    source: &str,
    text: &str,
    cands: &[&str],
) -> (String, u64, u64, String, String, Vec<String>) {
    (
        path.into(),
        line,
        column,
        source.into(),
        text.into(),
        cands.iter().map(|c| c.to_string()).collect(),
    )
}

fn p7() -> (String, u64, u64, String, String, Vec<String>) {
    row(
        B,
        11,
        7,
        "agent-billing#layout",
        "CLAUDE.md",
        &["CLAUDE.md", B],
    )
}

fn p8() -> (String, u64, u64, String, String, Vec<String>) {
    row(
        B,
        13,
        37,
        "agent-billing#layout",
        "CLAUDE.md",
        &["CLAUDE.md", B],
    )
}

fn p12() -> (String, u64, u64, String, String, Vec<String>) {
    row(
        F,
        16,
        22,
        "doc-billing-invoicing#decisions",
        "docs/guide/invoicing.md",
        &["docs/guide/invoicing.md", F],
    )
}

/// `mentions` lists the ambiguous paths in every listing mode, sorted, with their candidates
/// (the mentioning file's `link_command` is `null`), and counts them.
#[test]
fn mentions_lists_ambiguous_paths() {
    let dir = fixture_dir("resolution-paths");
    for args in [
        &["--format", "json", "mentions"][..],
        &["--format", "json", "mentions", "--all"][..],
    ] {
        let v = json_of(&assert_deterministic(args, &dir));
        assert_eq!(ambiguous(&v), [p7(), p8(), p12()], "{args:?}");
        assert_eq!(v["result"]["counts"]["ambiguous_paths"], 3);
    }
    let v = json_of(&plumb(&["--format", "json", "mentions"], &dir));
    assert_eq!(
        v["result"]["ambiguous_paths"][0]["candidates"],
        json!([
            {"path": "CLAUDE.md", "address": "agent-root",
             "link_command": "plumb link agent-billing#layout see-also agent-root"},
            {"path": B, "address": "agent-billing", "link_command": null}
        ])
    );
    // The text output: one line per ambiguous path.
    let out = plumb(&["mentions"], &dir);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let lines: Vec<&str> = out
        .stdout
        .lines()
        .filter(|l| l.starts_with("Ambiguous path"))
        .collect();
    assert_eq!(
        lines,
        [
            "Ambiguous path services/billing/CLAUDE.md:11:7 CLAUDE.md (agent-billing#layout): CLAUDE.md, services/billing/CLAUDE.md",
            "Ambiguous path services/billing/CLAUDE.md:13:37 CLAUDE.md (agent-billing#layout): CLAUDE.md, services/billing/CLAUDE.md",
            "Ambiguous path services/billing/docs/guide/invoicing.md:16:22 docs/guide/invoicing.md (doc-billing-invoicing#decisions): docs/guide/invoicing.md, services/billing/docs/guide/invoicing.md",
        ]
    );
}

/// The `mentions --all` goldens (JSON and text), reviewed by hand against the truth set.
#[test]
fn mentions_all_goldens() {
    let dir = fixture_dir("resolution-paths");
    let json = assert_deterministic(&["--format", "json", "mentions", "--all"], &dir);
    insta::assert_snapshot!("resolution_paths_mentions_all_json", json.stdout);
    let text = assert_deterministic(&["mentions", "--all"], &dir);
    insta::assert_snapshot!("resolution_paths_mentions_all_text", text.stdout);
}

/// Narrowing by mentioning item: a target keeps the ambiguous paths whose mentioning item is
/// in it; counts follow the scope; an empty list is omitted.
#[test]
fn narrowing_by_mentioning_item() {
    let dir = fixture_dir("resolution-paths");
    let narrowed = |targets: &[&str]| {
        let mut args = vec!["--format", "json", "mentions"];
        args.extend_from_slice(targets);
        json_of(&plumb(&args, &dir))
    };
    let v = narrowed(&["agent-billing"]);
    assert_eq!(ambiguous(&v), [p7(), p8()]);
    assert_eq!(v["result"]["counts"]["ambiguous_paths"], 2);
    let v = narrowed(&["agent-billing#layout"]);
    assert_eq!(ambiguous(&v), [p7(), p8()]);
    let v = narrowed(&[F]);
    assert_eq!(ambiguous(&v), [p12()]);
    assert_eq!(v["result"]["counts"]["ambiguous_paths"], 1);
    // The root `CLAUDE.md` is a candidate of P7 and P8, but not their mentioning item.
    let v = narrowed(&["agent-root"]);
    assert!(v["result"].get("ambiguous_paths").is_none(), "{v}");
    assert!(
        v["result"]["counts"].get("ambiguous_paths").is_none(),
        "{v}"
    );
}

/// FR-041: the new members are omitted when empty (a fixture without ambiguous paths).
#[test]
fn members_omitted_when_empty() {
    let v = json_of(&plumb(
        &["--format", "json", "mentions", "--all"],
        &fixture_dir("register-precision"),
    ));
    assert!(v["result"].get("ambiguous_paths").is_none());
    assert!(v["result"]["counts"].get("ambiguous_paths").is_none());
    let v = json_of(&plumb(
        &["--format", "json", "status"],
        &fixture_dir("register-precision"),
    ));
    assert!(v["result"]["mentions"].get("ambiguous_paths").is_none());
}

/// FR-005: no `--review` lines for ambiguous paths (the review lists unlinked mentions only).
#[test]
fn no_review_lines_for_ambiguous_paths() {
    let out = plumb(&["mentions", "--review"], &fixture_dir("resolution-paths"));
    assert_eq!(out.code, 0, "{}", out.stderr);
    let mut n = 0;
    for l in out.stdout.lines().skip(1) {
        let v: Value = serde_json::from_str(l).unwrap();
        n += 1;
        for loc in v["locations"].as_array().unwrap() {
            let at = (loc["path"].as_str().unwrap(), loc["line"].as_u64().unwrap());
            assert!(
                ![(B, 11), (B, 13), (F, 16)].contains(&at),
                "a review line for an ambiguous path: {l}"
            );
        }
    }
    assert!(n > 0);
}

/// `status`: the count member and its advisory line; never the next step.
#[test]
fn status_counts_ambiguous_paths() {
    let dir = fixture_dir("resolution-paths");
    let v = json_of(&plumb(&["--format", "json", "status"], &dir));
    // No lock: every file is touched.
    assert_eq!(
        v["result"]["mentions"]["ambiguous_paths"],
        json!({"touched": 3, "corpus": 3})
    );
    let out = plumb(&["status"], &dir);
    let lines: Vec<&str> = out
        .stdout
        .lines()
        .filter(|l| l.starts_with("Paths:"))
        .collect();
    assert_eq!(
        lines,
        // 008 US2: the fixture's seven unresolved paths (rows U1, U5, U6, U8, U9, U10).
        ["Paths: 7 unresolved and 3 ambiguous in touched files, 7 and 3 in the corpus"]
    );
    // Never the next step: on a locked copy (without the ID-less file, whose finding blocks
    // the lock) nothing is touched, nothing else is open, and the ambiguous paths stay counted.
    let copy = corpus();
    std::fs::remove_file(copy.path().join("services/billing/docs/notes.md")).unwrap();
    assert_eq!(plumb(&["lock"], copy.path()).code, 0);
    let v = json_of(&plumb(&["--format", "json", "status"], copy.path()));
    assert_eq!(
        v["result"]["mentions"]["ambiguous_paths"],
        json!({"touched": 0, "corpus": 3})
    );
    let kind = v["result"]["next_step"]["kind"].as_str().unwrap_or("none");
    assert!(
        !["link-mentions", "fix-findings"].contains(&kind),
        "{}",
        v["result"]["next_step"]
    );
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

/// The post-edit hook's context after editing `rel` in `dir`.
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

/// The post-edit hook lists the ambiguous paths of the edited file only (never those of other
/// files that name it as a candidate).
#[test]
fn post_edit_hook_lists_the_edited_files_ambiguous_paths() {
    let dir = corpus();
    let entries = |ctx: &str| -> Vec<String> {
        ctx.lines()
            .filter(|l| l.starts_with("- ") && l.contains(" ambiguous path "))
            .map(str::to_string)
            .collect()
    };
    let ctx = post_edit(dir.path(), B);
    assert!(
        ctx.contains("Paths that name this file first and other files further out"),
        "{ctx}"
    );
    assert_eq!(
        entries(&ctx),
        [
            "- services/billing/CLAUDE.md:11 ambiguous path CLAUDE.md (agent-billing#layout): CLAUDE.md, services/billing/CLAUDE.md",
            "- services/billing/CLAUDE.md:13 ambiguous path CLAUDE.md (agent-billing#layout): CLAUDE.md, services/billing/CLAUDE.md",
        ]
    );
    assert_eq!(
        entries(&post_edit(dir.path(), F)),
        [
            "- services/billing/docs/guide/invoicing.md:16 ambiguous path docs/guide/invoicing.md (doc-billing-invoicing#decisions): docs/guide/invoicing.md, services/billing/docs/guide/invoicing.md"
        ]
    );
    let ctx = post_edit(dir.path(), "CLAUDE.md");
    assert_eq!(entries(&ctx), Vec::<String>::new());
    assert!(!ctx.contains("Paths that name this file first"), "{ctx}");
}

/// One `tools/call` in a fresh session on `dir`; the `result` object.
fn mcp_call(dir: &Path, tool: &str, arguments: Value) -> Value {
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": tool, "arguments": arguments}})
        .to_string(),
    )];
    let s = serve(&["--root", "."], dir, steps, None, &WalkdirLister);
    assert_eq!(s.code, 0, "{}", s.stderr);
    let v: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    v["result"].clone()
}

/// The MCP `mentions` tool gives the CLI's result, ambiguous paths included.
#[test]
fn mcp_mentions_equals_the_cli() {
    let dir = corpus();
    for (args, arguments) in [
        (vec!["--format", "json", "mentions"], json!({})),
        (
            vec!["--format", "json", "mentions", "--all"],
            json!({"all": true}),
        ),
        (
            vec!["--format", "json", "mentions", "agent-billing"],
            json!({"targets": ["agent-billing"]}),
        ),
    ] {
        let cli = json_of(&plumb(&args, dir.path()));
        let r = mcp_call(dir.path(), "mentions", arguments);
        let mut sc = r["structuredContent"].clone();
        for k in ["exit_code", "guidance", "truncation"] {
            sc.as_object_mut().unwrap().remove(k);
        }
        assert_eq!(sc, cli, "{args:?}");
        assert!(ambiguous(&sc).len() >= 2);
        // The text content carries the same lines as the CLI's text output.
        let text = r["content"][0]["text"].as_str().unwrap();
        assert!(
            text.contains("Ambiguous path services/billing/CLAUDE.md:11:7"),
            "{text}"
        );
    }
}
