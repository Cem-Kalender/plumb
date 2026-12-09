//! `--expect-version` (002 T087, FR-046; contracts/cli.md global options): equal → output
//! unchanged; different → the mismatch line first in post-edit `additionalContext`, the stop
//! `reason` or `systemMessage` (its own `systemMessage` on an otherwise silent outcome), and at
//! the start of every MCP tool result's text, with `structuredContent` unchanged apart from an
//! added `version_mismatch`. The command otherwise runs normally.

mod mcp_session;

use std::path::Path;

use mcp_session::{Step, copy_dir, fixture_dir, serve};
use plumb::Env;
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const RUNNING: &str = env!("CARGO_PKG_VERSION");
/// contracts/cli.md, written by hand.
const NOTICE_999: &str = "plumb: version mismatch — plugin generated for 9.9.9, running 0.1.10; install 9.9.9 or run plumb plugin again.";

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), &dir.path().join("kb"));
    dir
}

/// `s` as the inside of a JSON string (a Windows path's `\` escaped).
fn js(s: &str) -> String {
    let q = serde_json::to_string(s).unwrap();
    q[1..q.len() - 1].to_string()
}

/// `plumb [--expect-version v] --root kb hook claude <event>` with the recorded stdin.
fn hook(dir: &Path, version: Option<&str>, event: &str, stdin_file: &str, file: &str) -> String {
    let stdin = std::fs::read_to_string(fixture_dir("hooks/stdin").join(stdin_file))
        .unwrap()
        .replace("{CWD}", &js(dir.to_str().unwrap()))
        .replace("{TRANSCRIPT}", "transcript.jsonl")
        .replace("{FILE_PATH}", &js(dir.join(file).to_str().unwrap()));
    let env = Env {
        cwd: dir.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: Some(dir.to_path_buf()),
        home: None,
    };
    let mut args = vec!["plumb"];
    if let Some(v) = version {
        args.extend(["--expect-version", v]);
    }
    args.extend(["--root", "kb", "hook", "claude", event]);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = plumb::run_io(args, &env, &mut stdin.as_bytes(), &mut out, &mut err);
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&err));
    String::from_utf8(out).unwrap()
}

fn change_standard_term(dir: &Path) {
    let p = dir.join("kb/rules/payment-terms.md");
    let t = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, t.replace("within 30 days", "within 14 days")).unwrap();
}

/// The same hook on two identical copies, without and with `--expect-version`.
fn pair(
    prepare: impl Fn(&Path),
    version: &str,
    event: &str,
    stdin: &str,
    file: &str,
) -> (String, String) {
    let (a, b) = (project(), project());
    prepare(a.path());
    prepare(b.path());
    (
        hook(a.path(), None, event, stdin, file),
        hook(b.path(), Some(version), event, stdin, file),
    )
}

fn parse(s: &str) -> Value {
    serde_json::from_str(s.trim_end()).unwrap()
}

#[test]
fn equal_version_changes_nothing() {
    for (event, stdin) in [("post-edit", "post-edit.json"), ("stop", "stop.json")] {
        let (plain, with) = pair(
            change_standard_term,
            RUNNING,
            event,
            stdin,
            "kb/rules/payment-terms.md",
        );
        assert!(!plain.is_empty(), "{event}");
        assert_eq!(plain, with, "{event}");
    }
}

#[test]
fn post_edit_starts_with_the_mismatch() {
    let (plain, with) = pair(
        change_standard_term,
        "9.9.9",
        "post-edit",
        "post-edit.json",
        "kb/rules/payment-terms.md",
    );
    let (mut p, w) = (parse(&plain), parse(&with));
    let ctx = p["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .to_string();
    p["hookSpecificOutput"]["additionalContext"] = json!(format!("{NOTICE_999}\n{ctx}"));
    assert_eq!(w, p);
}

/// An edit outside the corpus prints nothing; with a mismatch it prints the notice alone.
#[test]
fn silent_post_edit_reports_the_mismatch() {
    let (plain, with) = pair(|_| {}, "9.9.9", "post-edit", "post-edit.json", "notes.txt");
    assert_eq!(plain, "");
    assert_eq!(
        parse(&with),
        json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": NOTICE_999}})
    );
}

#[test]
fn stop_block_reason_starts_with_the_mismatch() {
    let (plain, with) = pair(
        change_standard_term,
        "9.9.9",
        "stop",
        "stop.json",
        "kb/rules/payment-terms.md",
    );
    let (mut p, w) = (parse(&plain), parse(&with));
    assert_eq!(p["decision"], "block");
    let reason = p["reason"].as_str().unwrap().to_string();
    p["reason"] = json!(format!("{NOTICE_999}\n{reason}"));
    assert_eq!(w, p);
}

/// Complete with nothing to say: the stop hook is silent, and with a mismatch shows the notice
/// as a `systemMessage` (it still locks).
#[test]
fn silent_stop_reports_the_mismatch() {
    let (plain, with) = pair(|_| {}, "9.9.9", "stop", "stop.json", "kb/plumb.toml");
    assert_eq!(plain, "");
    assert_eq!(parse(&with), json!({"systemMessage": NOTICE_999}));
}

/// Waiting on the user: the `systemMessage` starts with the notice.
#[test]
fn stop_system_message_starts_with_the_mismatch() {
    let escalate_all = |d: &Path| {
        change_standard_term(d);
        let env = Env {
            cwd: d.to_path_buf(),
            lister: &WalkdirLister,
            threads: None,
            claude_project_dir: None,
            home: None,
        };
        let run = |args: &[&str]| {
            let mut full = vec!["plumb", "--root", "kb", "--format", "json"];
            full.extend_from_slice(args);
            let (mut o, mut e) = (Vec::new(), Vec::new());
            let code = plumb::run(full, &env, &mut o, &mut e);
            (code, String::from_utf8(o).unwrap())
        };
        let (_, out) = run(&["stale"]);
        for e in parse(&out)["result"]["entries"].as_array().unwrap() {
            let (code, _) = run(&[
                "escalate",
                e["dependent"].as_str().unwrap(),
                "--on",
                e["dependency"].as_str().unwrap(),
                "--question",
                "Is 14 days intended?",
            ]);
            assert_eq!(code, 0);
        }
    };
    let (plain, with) = pair(
        escalate_all,
        "9.9.9",
        "stop",
        "stop.json",
        "kb/rules/payment-terms.md",
    );
    let (mut p, w) = (parse(&plain), parse(&with));
    let m = p["systemMessage"].as_str().unwrap().to_string();
    p["systemMessage"] = json!(format!("{NOTICE_999}\n{m}"));
    assert_eq!(w, p);
}

/// Every tool result: the text starts with the notice; `structuredContent` gains
/// `version_mismatch` as its first field and is otherwise unchanged (also for an argument error).
#[test]
fn mcp_results_carry_the_mismatch() {
    let calls = [
        json!({"name": "status", "arguments": {}}),
        json!({"name": "stale", "arguments": {}}),
        json!({"name": "impact", "arguments": {"target": "rule-payment-terms", "limit": 1}}),
        json!({"name": "validate", "arguments": {"limit": 0}}),
    ];
    let steps = || -> Vec<Step> {
        calls
            .iter()
            .enumerate()
            .map(|(i, p)| {
                Step::Send(
                    json!({"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": p})
                        .to_string(),
                )
            })
            .collect()
    };
    let (a, b) = (project(), project());
    change_standard_term(a.path());
    change_standard_term(b.path());
    let plain = serve(&["--root", "kb"], a.path(), steps(), None, &WalkdirLister);
    let with = serve(
        &["--expect-version", "9.9.9", "--root", "kb"],
        b.path(),
        steps(),
        None,
        &WalkdirLister,
    );
    assert_eq!(plain.stdout.lines().count(), calls.len());
    for (p, w) in plain.stdout.lines().zip(with.stdout.lines()) {
        let (p, w) = (parse(p)["result"].clone(), parse(w)["result"].clone());
        // `version_mismatch` is the first field (the model reads `structuredContent`), then the
        // plain result's fields in their order.
        let mut sc = serde_json::Map::new();
        sc.insert(
            "version_mismatch".into(),
            json!({
                "message": NOTICE_999,
                "expected": "9.9.9",
                "running": "0.1.10"
            }),
        );
        sc.extend(p["structuredContent"].as_object().unwrap().clone());
        let sc = Value::Object(sc);
        assert_eq!(w["structuredContent"], sc);
        assert_eq!(
            w["structuredContent"]
                .as_object()
                .unwrap()
                .keys()
                .next()
                .map(String::as_str),
            Some("version_mismatch")
        );
        assert_eq!(
            w["content"][0]["text"],
            json!(format!(
                "{NOTICE_999}\n{}",
                p["content"][0]["text"].as_str().unwrap()
            ))
        );
        assert_eq!(w["content"][1]["text"], json!(sc.to_string()));
        assert_eq!(w["isError"], p["isError"]);
    }
}

/// Outside hooks and MCP the option changes nothing (the CLI reports no mismatch).
#[test]
fn other_commands_run_normally() {
    let dir = project();
    let env = Env {
        cwd: dir.path().to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: None,
        home: None,
    };
    let run = |args: &[&str]| {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let code = plumb::run(args.to_vec(), &env, &mut o, &mut e);
        (code, String::from_utf8(o).unwrap())
    };
    assert_eq!(
        run(&["plumb", "--root", "kb", "validate"]),
        run(&[
            "plumb",
            "--expect-version",
            "9.9.9",
            "--root",
            "kb",
            "validate"
        ])
    );
}
