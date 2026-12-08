//! 011 T011 (US2; spec FR-010–FR-013; contracts/cli.md "`plumb mentions`: unresolved paths",
//! contracts/json.md): the suffix hint and `matches` through the CLI, the MCP tool and the
//! post-edit hook on the synthetic fixture `tests/fixtures/followups-paths/` (its `README.md`
//! locates rows P1, P3, P3b, P9 and P11). The JSON oracle is the hand-written
//! `expected/mentions.json`, compared structurally; the text lines are written by hand from
//! contracts/cli.md (the insta goldens pin the whole outputs).

mod common;
mod mcp_session;

use std::path::Path;

use common::{fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::Env;
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const INDEX: &str = "notes/index.md";

/// A copy of the fixture.
fn corpus() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    mcp_session::copy_dir(&fixture_dir("followups-paths"), dir.path());
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

/// The lines of `text` that describe unresolved paths (contracts/cli.md: the 008 line and the
/// `  matches:` line after it).
fn path_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| l.starts_with("Unresolved path ") || l.starts_with("  matches: "))
        .collect()
}

/// The `result` of `plumb --format json mentions` equals the hand-written
/// `expected/mentions.json` (structural `Value` equality).
#[test]
fn expected_mentions_match_the_hand_written_file() {
    let dir = corpus();
    let out = plumb(&["--format", "json", "mentions"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("followups-paths").join("expected/mentions.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(json_of(&out)["result"], want);
}

/// contracts/cli.md: the 008 line with the hint as `; closest:`, then `  matches:` when the path
/// has matches; `--all` adds the dismissed path (P11) with its hint.
#[test]
fn text_lines_show_hint_and_matches() {
    let dir = corpus();
    let open = [
        "Unresolved path notes/index.md:7:9 Glas.md (doc-index); closest: docs/concepts/Glas.md",
        "Unresolved path notes/index.md:8:7 Eis.md (doc-index); closest: a/Eis.md",
        "  matches: a/Eis.md, b/Eis.md",
        "Unresolved path notes/index.md:9:8 Kalk.md (doc-index); closest: a/Kalk.md",
        "Unresolved path notes/index.md:10:8 Moors.md (doc-index); closest: Moor.md",
    ];
    let out = plumb(&["mentions"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(path_lines(&out.stdout), open, "{}", out.stdout);
    insta::assert_snapshot!("followups_paths_mentions_text", out.stdout);
    let out = plumb(&["mentions", "--all"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    let mut all = open.to_vec();
    all.push(
        "Unresolved path notes/index.md:11:8 Torf.md (doc-index); closest: docs/Torf.md, not a link",
    );
    assert_eq!(path_lines(&out.stdout), all, "{}", out.stdout);
    insta::assert_snapshot!("followups_paths_mentions_all_text", out.stdout);
}

/// JSON `--all`: the dismissed path keeps its hint (P11); the goldens of both modes.
#[test]
fn json_all_keeps_the_dismissed_hint() {
    let dir = corpus();
    let out = plumb(&["--format", "json", "mentions"], dir.path());
    insta::assert_snapshot!("followups_paths_mentions_json", out.stdout);
    let out = plumb(&["--format", "json", "mentions", "--all"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v = json_of(&out);
    let torf: Vec<&Value> = v["result"]["unresolved_paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|u| u["text"] == "Torf.md")
        .collect();
    assert_eq!(torf.len(), 1);
    assert_eq!(torf[0]["status"], "dismissed");
    assert_eq!(torf[0]["hint"], "docs/Torf.md");
    assert!(torf[0].get("matches").is_none());
    insta::assert_snapshot!("followups_paths_mentions_all_json", out.stdout);
}

/// The MCP `mentions` tool gives the CLI's result, `matches` included.
#[test]
fn mcp_mentions_equals_the_cli() {
    let dir = corpus();
    for (args, arguments) in [
        (vec!["--format", "json", "mentions"], json!({})),
        (
            vec!["--format", "json", "mentions", "--all"],
            json!({"all": true}),
        ),
    ] {
        let cli = json_of(&plumb(&args, dir.path()));
        let r = mcp_call(dir.path(), "mentions", arguments);
        let mut sc = r["structuredContent"].clone();
        for k in ["exit_code", "guidance", "truncation"] {
            sc.as_object_mut().unwrap().remove(k);
        }
        assert_eq!(sc, cli, "{args:?}");
        let eis = sc["result"]["unresolved_paths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["text"] == "Eis.md")
            .unwrap()
            .clone();
        assert_eq!(eis["matches"], json!(["a/Eis.md", "b/Eis.md"]));
        let text = r["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("  matches: a/Eis.md, b/Eis.md"), "{text}");
    }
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

/// contracts/cli.md: in the post-edit hook's unresolved-paths block, the P3 entry carries the
/// `  matches:` line before its `  or not a link:` line; the other entries have no such line.
#[test]
fn post_edit_hook_shows_matches_before_not_a_link() {
    let dir = corpus();
    let ctx = post_edit(dir.path(), INDEX);
    let block: Vec<&str> = ctx
        .lines()
        .skip_while(|l| !l.starts_with("Paths that name no file"))
        .skip(1)
        .take_while(|l| l.starts_with("- ") || l.starts_with("  "))
        .collect();
    assert_eq!(
        block,
        [
            "- notes/index.md:7 unresolved path Glas.md (doc-index); closest: docs/concepts/Glas.md",
            "  or not a link: plumb notlink doc-index path: --text Glas.md --reason '<why>'",
            "- notes/index.md:8 unresolved path Eis.md (doc-index); closest: a/Eis.md",
            "  matches: a/Eis.md, b/Eis.md",
            "  or not a link: plumb notlink doc-index path: --text Eis.md --reason '<why>'",
            "- notes/index.md:9 unresolved path Kalk.md (doc-index); closest: a/Kalk.md",
            "  or not a link: plumb notlink doc-index path: --text Kalk.md --reason '<why>'",
            "- notes/index.md:10 unresolved path Moors.md (doc-index); closest: Moor.md",
            "  or not a link: plumb notlink doc-index path: --text Moors.md --reason '<why>'",
        ],
        "{ctx}"
    );
}

/// FR-011: the hint is advisory: `validate` (exit code and output) and `graph` (bytes) are the
/// same before and after a `plumb mentions` run, and `validate` passes.
#[test]
fn hints_change_no_validation_or_graph() {
    let dir = corpus();
    let before = (
        plumb(&["--format", "json", "validate"], dir.path()),
        plumb(&["--format", "json", "graph"], dir.path()),
    );
    assert_eq!(before.0.code, 0, "{}", before.0.stdout);
    let m = plumb(&["mentions", "--all"], dir.path());
    assert_eq!(m.code, 0);
    let after = (
        plumb(&["--format", "json", "validate"], dir.path()),
        plumb(&["--format", "json", "graph"], dir.path()),
    );
    assert_eq!(after.0.code, before.0.code);
    assert_eq!(after.0.stdout, before.0.stdout);
    assert_eq!(after.1.code, before.1.code);
    assert_eq!(after.1.stdout, before.1.stdout);
}
