//! 012 T031 (US4; spec FR-030–FR-034, rows PA1, PA12, PA13, PA17, PA20, PA21; contracts/cli.md
//! "`plumb mentions`", "Post-edit hook", contracts/json.md): other candidates, table-row markers
//! and `not-a-candidate` markers through the CLI, the MCP tool, `--review`, `validate`, `lock`,
//! the post-edit hook, `--help` and `guide`, on temporary copies of `tests/fixtures/ab012-paths`
//! (loaded by the CLI's discovery; the variants written as its `ROWS.md` lists them). The text
//! lines are written by hand from contracts/cli.md; the JSON oracle is the hand-written
//! `expected/mentions.json` (the insta goldens pin the whole outputs).

mod common;
mod mcp_session;

use std::path::{Path, PathBuf};

use common::{fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::Env;
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

/// PA1's line in `svc/guide.md` and its other-candidate line (contracts/cli.md).
const PA1_LINE: &str = "svc/guide.md:8:14  svc-guide names agent-svc (path), no declared reference";
const ROOT_LINE: &str = "  another reading names CLAUDE.md (agent-root); if that file is meant: <!-- plumb:mention agent-root -->";
/// PA12's row and its marker line.
const PA10_ROW: &str = "| `README.md` | deploy notes | <!-- plumb:mention dep-readme -->\n";
const PA12_ROW: &str = "| `README.md` | deploy notes | <!-- plumb:mention note-ferry -->\n";
const PA12_LINE: &str = "Marker <!-- plumb:mention note-ferry --> at docs/ops.md:10 names no file its paths can name (`README.md`: README.md); name one, or write the path from the corpus root (/…) or this file's directory (./…).";
/// PA13's row (a reference marker after a row of a document without entries).
const PA13_ROW: &str = "| x | y | <!-- plumb:see-also note-ferry -->\n";

/// A temporary directory with the fixture at `kb/`, `edits` applied as (path, from, to), each
/// `from` occurring exactly once.
fn project(edits: &[(&str, &str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let kb = tmp.path().join("kb");
    mcp_session::copy_dir(&fixture_dir("ab012-paths"), &kb);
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

/// The line after `line` in `text`.
fn next_line<'t>(text: &'t str, line: &str) -> Option<&'t str> {
    let mut it = text.lines().skip_while(|l| *l != line);
    it.next()?;
    it.next()
}

/// PA1: `result` equals the hand-written `expected/mentions.json`; PA1's text line is followed
/// by its other-candidate line (also with `--all`), PA2's by its resolution lines.
#[test]
fn pa01_mentions_text_and_json() {
    let (_t, kb) = project(&[]);
    let o = plumb(&kb, true, &["mentions"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("ab012-paths").join("expected/mentions.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(json_of(&o)["result"], want);
    insta::assert_snapshot!("ab012_paths_mentions_json", o.stdout);
    for args in [&["mentions"][..], &["mentions", "--all"]] {
        let o = plumb(&kb, false, args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert_eq!(
            next_line(&o.stdout, PA1_LINE),
            Some(ROOT_LINE),
            "{}",
            o.stdout
        );
        assert_eq!(
            next_line(
                &o.stdout,
                "svc/guide.md:10:30  svc-guide names agent-root (path), no declared reference"
            ),
            Some("  link:  plumb link svc-guide see-also agent-root"),
            "{}",
            o.stdout
        );
        assert_eq!(
            o.stdout.matches("  another reading names ").count(),
            2,
            "{}",
            o.stdout
        );
        if args.len() == 1 {
            insta::assert_snapshot!("ab012_paths_mentions_text", o.stdout);
        } else {
            insta::assert_snapshot!("ab012_paths_mentions_all_text", o.stdout);
        }
    }
}

/// PA1: the `--review` line of PA1's key carries `other_candidates` (the union over PA1's and
/// PA4's locations); the line of `/CLAUDE.md` has none.
#[test]
fn pa01_review_line_carries_other_candidates() {
    let (_t, kb) = project(&[]);
    let o = plumb(&kb, false, &["mentions", "--review"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let lines: Vec<Value> = o
        .stdout
        .lines()
        .skip(1)
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let pa1 = lines
        .iter()
        .find(|l| l["from"] == "svc-guide" && l["to"] == "agent-svc" && l["text"] == "CLAUDE.md")
        .unwrap_or_else(|| panic!("{}", o.stdout));
    assert_eq!(
        pa1["other_candidates"],
        json!([{ "path": "CLAUDE.md", "address": "agent-root" }])
    );
    let pa2 = lines
        .iter()
        .find(|l| l["from"] == "svc-guide" && l["text"] == "/CLAUDE.md")
        .unwrap();
    assert!(pa2.get("other_candidates").is_none(), "{pa2}");
}

/// PA12: the `not-a-candidate` marker's line in every listing mode, as text and JSON.
#[test]
fn pa12_not_a_candidate_marker_line() {
    let (_t, kb) = project(&[("docs/ops.md", PA10_ROW, PA12_ROW)]);
    for args in [
        &["mentions"][..],
        &["mentions", "--all"],
        &["mentions", "docs/ops.md"],
    ] {
        let o = plumb(&kb, false, args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let marker: Vec<&str> = o
            .stdout
            .lines()
            .filter(|l| l.starts_with("Marker "))
            .collect();
        assert_eq!(marker, [PA12_LINE], "{args:?}: {}", o.stdout);
        let o = plumb(&kb, true, args);
        let u = &json_of(&o)["result"]["unused_markers"];
        let at: Vec<&Value> = u
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["line"] == 10)
            .collect();
        assert_eq!(
            at,
            [&json!({
                "path": "docs/ops.md",
                "line": 10,
                "target": "note-ferry",
                "scope": "block",
                "reason": "not-a-candidate",
                "paths": [{ "text": "README.md", "candidates": ["README.md"] }],
            })],
            "{args:?}"
        );
    }
    let o = plumb(&kb, false, &["mentions"]);
    insta::assert_snapshot!("ab012_paths_pa12_mentions_text", o.stdout);
}

/// PA13: the base's reference marker after a row: `validate` exit 1 with `marker.misplaced` at
/// `docs/ops.md:14`.
#[test]
fn pa13_validate_reports_the_misplaced_marker() {
    let (_t, kb) = project(&[]);
    let o = plumb(&kb, true, &["validate"]);
    assert_eq!(o.code, 1, "{}{}", o.stdout, o.stderr);
    let v = json_of(&o);
    let f: Vec<(String, String, u64)> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["rule"].as_str().unwrap().to_string(),
                f["path"].as_str().unwrap().to_string(),
                f["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        f,
        [(
            "marker.misplaced".to_string(),
            "docs/ops.md".to_string(),
            14
        )]
    );
}

/// PA17: with `unresolved_paths = "finding"` (and PA13's row removed, so only path findings
/// remain): PA1 is no finding, PA7 is `path.ambiguous`; `validate` exits 1 and `lock` refuses
/// (as 0.1.9).
#[test]
fn pa17_strict_paths_validate_and_lock() {
    let (_t, kb) = project(&[
        (
            "plumb.toml",
            "addresses = \"see-also\"\n",
            "addresses = \"see-also\"\nunresolved_paths = \"finding\"\n",
        ),
        ("docs/ops.md", PA13_ROW, "| x | y |\n"),
    ]);
    let o = plumb(&kb, true, &["validate"]);
    assert_eq!(o.code, 1, "{}{}", o.stdout, o.stderr);
    let v = json_of(&o);
    let f: Vec<(String, String, u64)> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["rule"].as_str().unwrap().to_string(),
                f["path"].as_str().unwrap().to_string(),
                f["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        f,
        [("path.ambiguous".to_string(), "svc/CLAUDE.md".to_string(), 8)]
    );
    let o = plumb(&kb, true, &["lock"]);
    assert_eq!(o.code, 1, "{}{}", o.stdout, o.stderr);
    assert!(!kb.join("plumb.lock").exists());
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

/// PA20: the post-edit hook for `docs/ops.md` of PA12 lists the `not-a-candidate` marker.
#[test]
fn pa20_hook_lists_the_not_a_candidate_marker() {
    let (_t, kb) = project(&[("docs/ops.md", PA10_ROW, PA12_ROW)]);
    let ctx = post_edit(&kb, "docs/ops.md");
    let line = format!("- {PA12_LINE}");
    assert!(ctx.lines().any(|l| l == line), "{ctx}");
}

/// PA21: the post-edit hook for `svc/guide.md`: the mention entry of PA1 carries the
/// other-candidate line.
#[test]
fn pa21_hook_mention_entry_carries_the_other_candidate() {
    let (_t, kb) = project(&[]);
    let ctx = post_edit(&kb, "svc/guide.md");
    assert_eq!(
        next_line(&ctx, "- svc/guide.md:8 svc-guide names agent-svc"),
        Some(ROOT_LINE),
        "{ctx}"
    );
    assert_eq!(ctx.matches("  another reading names ").count(), 2, "{ctx}");
}

/// G22 (012 FR-045 with FR-030, amended after the whole-PR review): with `svc/guide.md` a
/// generated file, PA1's mention there keeps `other_candidates` in JSON but prints no
/// "another reading names …; if that file is meant: <marker>" line (a marker there would be
/// `generated.marker`), in the listing and in the post-edit hook; it offers neither `link` nor
/// a marker.
#[test]
fn g22_no_other_candidate_marker_in_a_generated_file() {
    let (_t, kb) = project(&[(
        "plumb.toml",
        "exclude = [\"ROWS.md\", \"drafts/**\", \"**/.*/**\"]\n",
        "exclude = [\"ROWS.md\", \"drafts/**\", \"**/.*/**\"]\ngenerated = [\"svc/guide.md\"]\n",
    )]);
    let j = json_of(&plumb(&kb, true, &["mentions"]));
    let pa1 = j["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["path"] == "svc/guide.md" && e["line"] == 8 && e["column"] == 14)
        .unwrap_or_else(|| panic!("{j}"))
        .clone();
    assert_eq!(pa1["generated"], true);
    assert_eq!(
        pa1["other_candidates"],
        json!([{ "path": "CLAUDE.md", "address": "agent-root" }])
    );
    assert!(pa1.get("link_command").is_none(), "{pa1}");
    assert!(pa1.get("marker").is_none(), "{pa1}");
    let first = format!(
        "{PA1_LINE} (generated file: record it as not a link or declare the reference in its source)"
    );
    let o = plumb(&kb, false, &["mentions"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let next = next_line(&o.stdout, &first).unwrap_or_else(|| panic!("{}", o.stdout));
    assert!(
        next.starts_with("  or record as not a link:  "),
        "{}",
        o.stdout
    );
    assert!(!o.stdout.contains("if that file is meant"), "{}", o.stdout);
    let ctx = post_edit(&kb, "svc/guide.md");
    let next = next_line(&ctx, "- svc/guide.md:8 svc-guide names agent-svc")
        .unwrap_or_else(|| panic!("{ctx}"));
    assert!(next.starts_with("  or not a link: "), "{ctx}");
    assert!(!ctx.contains("if that file is meant"), "{ctx}");
}

/// The MCP `mentions` tool gives the CLI's result and its text the same other-candidate line.
#[test]
fn mcp_mentions_equals_the_cli() {
    let (_t, kb) = project(&[]);
    let cli = json_of(&plumb(&kb, true, &["mentions"]));
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "mentions", "arguments": {}}})
        .to_string(),
    )];
    let s = serve(&["--root", "."], &kb, steps, None, &WalkdirLister);
    assert_eq!(s.code, 0, "{}", s.stderr);
    let v: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    let r = &v["result"];
    assert_eq!(r["structuredContent"]["result"], cli["result"]);
    let text = r["content"][0]["text"].as_str().unwrap();
    assert_eq!(next_line(text, PA1_LINE), Some(ROOT_LINE), "{text}");
}

/// FR-034: `plumb mentions --help` names `other_candidates` and selection by a marker.
#[test]
fn help_states_other_candidates_and_marker_selection() {
    let (_t, kb) = project(&[]);
    let o = plumb(&kb, false, &["mentions", "--help"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let help = o.stdout.split_whitespace().collect::<Vec<_>>().join(" ");
    for s in [
        "other_candidates",
        "whose path ends with the written path",
        "also resolves an unresolved path",
    ] {
        assert!(help.contains(s), "{s}: {help}");
    }
}

/// FR-034: the guide's "Paths in sub-projects" (with `path_roots`) and "File paths" (with
/// `unresolved_paths = "finding"`) sections state `other_candidates` and marker selection.
#[test]
fn guide_path_sections_state_other_candidates() {
    let (_t, kb) = project(&[(
        "plumb.toml",
        "addresses = \"see-also\"\n",
        "addresses = \"see-also\"\nunresolved_paths = \"finding\"\npath_roots = [\n  { dir = \"svc\", description = \"Service sub-project.\" },\n]\n",
    )]);
    let out = kb.join("guide-out.md");
    let o = plumb(&kb, false, &["guide", "--out", out.to_str().unwrap()]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let text = std::fs::read_to_string(&out).unwrap();
    for heading in ["## Paths in sub-projects", "## File paths"] {
        let section: String = text
            .lines()
            .skip_while(|l| *l != heading)
            .skip(1)
            .take_while(|l| !l.starts_with("## "))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(!section.is_empty(), "{heading}: {text}");
        assert!(
            section.contains("`other_candidates`")
                && section.contains("whose path ends with the written path"),
            "{heading}: {section}"
        );
    }
}
