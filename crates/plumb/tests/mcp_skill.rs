//! The MCP `skill` tool (009 US1 part, spec FR-040; contracts/mcp.md "Tool `skill`") and, from
//! US4, the `initialize` instructions (FR-041).

mod common;
mod mcp_session;

use std::path::Path;

use common::run_cli;
use mcp_session::{Step, copy_dir, fixture_dir, serve};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

/// One session: every message in order; the responses.
fn session(dir: &Path, args: &[&str], messages: &[Value]) -> Vec<Value> {
    let steps = messages.iter().map(|m| Step::Send(m.to_string())).collect();
    let s = serve(args, dir, steps, None, &WalkdirLister);
    assert_eq!(s.code, 0, "{}", s.stderr);
    s.stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn call(id: u64, arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
           "params": {"name": "skill", "arguments": arguments}})
}

fn list(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/list"})
}

/// A directory with a corpus at `kb/` (`with_corpus`) or no plumb.toml at all.
fn dir(with_corpus: bool) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    if with_corpus {
        copy_dir(&fixture_dir("invoicing"), &d.path().join("kb"));
    }
    d
}

fn cli_body(name: &str) -> String {
    let d = tempfile::tempdir().unwrap();
    let out = run_cli(&["skill", name], d.path(), &WalkdirLister, None);
    assert_eq!(out.code, 0);
    out.stdout
}

/// `tools/list` lists `skill` last, with and without plumb.toml; its `name` is the enum of the
/// registered skills.
#[test]
fn skill_is_listed_with_and_without_a_corpus() {
    for (with, args) in [(true, &["--root", "kb"][..]), (false, &[][..])] {
        let d = dir(with);
        let r = session(d.path(), args, &[list(1)]);
        let tools = r[0]["result"]["tools"].as_array().unwrap();
        let last = tools.last().unwrap();
        assert_eq!(last["name"], "skill", "with corpus: {with}");
        assert_eq!(
            last["inputSchema"],
            json!({
                "type": "object",
                "properties": {"name": {"type": "string", "enum": ["onboard", "relate", "discover", "edit", "maintain"], "description": "The skill to return (plumb skill <name>)."}},
                "required": ["name"],
                "additionalProperties": false
            })
        );
        assert_eq!(
            last["outputSchema"]["$defs"]["SkillResult"]["properties"]["body"]["type"],
            json!(["string", "null"])
        );
    }
}

/// The result follows 002's shape: `structuredContent` is the `plumb skill <name> --format json`
/// envelope plus `exit_code` and `guidance`; `content[0]` is the whole body.
#[test]
fn skill_returns_the_body() {
    for (with, args) in [(true, &["--root", "kb"][..]), (false, &[][..])] {
        let d = dir(with);
        let r = session(d.path(), args, &[call(1, json!({"name": "onboard"}))]);
        let result = &r[0]["result"];
        let body = cli_body("onboard");
        let sc = &result["structuredContent"];
        assert_eq!(
            sc,
            &json!({
                "plumb_format": 1,
                "command": "skill",
                "complete": true,
                "result": {
                    "skills": null,
                    "name": "onboard",
                    "body": body,
                    "files": null,
                    "check": null
                },
                "errors": [],
                "exit_code": 0,
                "guidance": {"kind": "none", "message": "Follow the skill.", "command": null}
            })
        );
        assert_eq!(result["isError"], false);
        assert_eq!(result["content"][0]["text"], body);
        assert_eq!(
            serde_json::from_str::<Value>(result["content"][1]["text"].as_str().unwrap()).unwrap(),
            *sc
        );
    }
}

/// An invalid name is a usage error (exit 2) with the usage envelope, `isError: true`.
#[test]
fn invalid_name_is_a_usage_error() {
    let d = dir(false);
    for args in [
        json!({"name": "nothing"}),
        json!({}),
        json!({"name": 3}),
        json!({"name": "onboard", "extra": 1}),
    ] {
        let r = session(d.path(), &[], &[call(1, args.clone())]);
        let result = &r[0]["result"];
        assert_eq!(result["isError"], true, "{args}");
        let sc = &result["structuredContent"];
        assert_eq!(sc["exit_code"], 2, "{args}");
        assert_eq!(sc["result"], Value::Null);
        assert_eq!(sc["errors"][0]["kind"], "usage");
        assert_eq!(sc["errors"][0]["code"], "invalid-argument");
        assert_eq!(sc["guidance"]["kind"], "fix-error");
    }
}

/// 002 FR-046: with `--expect-version` set to another version, the mismatch line precedes the
/// body in `content[0]`; `result.body` stays byte-equal.
#[test]
fn version_mismatch_line_precedes_the_body() {
    let d = dir(false);
    let r = session(
        d.path(),
        &["--expect-version", "0.0.1"],
        &[call(1, json!({"name": "onboard"}))],
    );
    let result = &r[0]["result"];
    let body = cli_body("onboard");
    let text = result["content"][0]["text"].as_str().unwrap();
    assert_eq!(
        text,
        format!(
            "plumb: version mismatch — plugin generated for 0.0.1, running {}; install 0.0.1 or run plumb plugin again.\n{body}",
            env!("CARGO_PKG_VERSION")
        )
    );
    assert_eq!(result["structuredContent"]["result"]["body"], body);
    assert_eq!(
        result["structuredContent"]["version_mismatch"]["expected"],
        "0.0.1"
    );
}

/// The exemption from 002's caps never matters in practice: every shipped body stays under
/// 9,000 characters (010 FR-026: `discover` and the tightened `relate` and `onboard` too).
#[test]
fn shipped_bodies_stay_under_the_text_cap() {
    for s in plumb_core::skills::list() {
        let n = plumb_core::skills::body(s.name).unwrap().chars().count();
        assert!(n < 9_000, "{}: {n} characters", s.name);
    }
}

/// US3: every shipped skill, by name, is the text of `plumb skill <name>` (010: `discover`
/// included, after `relate`).
#[test]
fn every_skill_is_served() {
    let d = dir(false);
    let names = ["onboard", "relate", "discover", "edit", "maintain"];
    let registered: Vec<&str> = plumb_core::skills::list().iter().map(|s| s.name).collect();
    assert_eq!(registered, names);
    let calls: Vec<Value> = names
        .iter()
        .enumerate()
        .map(|(i, n)| call(i as u64 + 1, json!({"name": n})))
        .collect();
    let r = session(d.path(), &[], &calls);
    for (i, n) in names.iter().enumerate() {
        let body = cli_body(n);
        assert_eq!(
            r[i]["result"]["structuredContent"]["result"]["body"], body,
            "{n}"
        );
        assert_eq!(r[i]["result"]["content"][0]["text"], body, "{n}");
    }
}

// --- US4: `initialize.instructions` (spec FR-041; contracts/mcp.md) ----------------------------

fn initialize(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "initialize",
           "params": {"protocolVersion": "2025-11-25", "capabilities": {},
                      "clientInfo": {"name": "test", "version": "1"}}})
}

const WITH_CORPUS: &str = "Before changing an item of the knowledge base, call `requirements` to see what it must stay consistent with. Before you finish, call `check` and resolve what it reports. For 'which X have no path to any Y' questions call coverage; impact, requirements and stale cover declared references only. The `skill` tool returns plumb's workflow skills (onboard, relate, discover, edit, maintain).";

const WITHOUT_CORPUS: &str = "No plumb.toml was found in the project directory or its parents (or at --root), so plumb is not set up there. Call the `skill` tool with {\"name\": \"onboard\"} and follow it; its first command is `plumb init`, which drafts plumb.toml from the repository layout. Restart this MCP server after `plumb init`.";

/// With a corpus (found by `--root` or by the parent search), the existing text gains the
/// `skill` sentence.
#[test]
fn initialize_with_a_corpus_names_the_skill_tool() {
    let d = dir(true);
    let r = session(d.path(), &["--root", "kb"], &[initialize(1)]);
    assert_eq!(r[0]["result"]["instructions"], WITH_CORPUS);
    assert_eq!(plumb::mcp::server::INSTRUCTIONS, WITH_CORPUS);
    let r = session(&d.path().join("kb"), &[], &[initialize(1)]);
    assert_eq!(r[0]["result"]["instructions"], WITH_CORPUS);
}

/// Without a corpus (no plumb.toml up the tree, or none at `--root`), the fixed no-corpus text.
/// The rest of the result is unchanged.
#[test]
fn initialize_without_a_corpus_points_at_onboarding() {
    for args in [&[][..], &["--root", "missing"][..]] {
        let d = dir(false);
        let r = session(d.path(), args, &[initialize(1)]);
        let result = &r[0]["result"];
        assert_eq!(result["instructions"], WITHOUT_CORPUS, "{args:?}");
        assert_eq!(plumb::mcp::server::NO_CORPUS_INSTRUCTIONS, WITHOUT_CORPUS);
        assert_eq!(result["protocolVersion"], "2025-11-25");
        assert_eq!(result["serverInfo"]["name"], "plumb");
    }
}

/// The root is resolved at every `initialize`: a corpus created after the server started is seen
/// by the next `initialize`.
#[test]
fn initialize_resolves_the_root_each_time() {
    let d = dir(false);
    let steps = vec![
        Step::Send(initialize(1).to_string()),
        Step::Write {
            path: "plumb.toml".into(),
            content: Some(
                std::fs::read_to_string(fixture_dir("invoicing").join("plumb.toml")).unwrap(),
            ),
            append: None,
        },
        Step::Send(initialize(2).to_string()),
    ];
    let s = serve(&[], d.path(), steps, None, &WalkdirLister);
    assert_eq!(s.code, 0, "{}", s.stderr);
    let r: Vec<Value> = s
        .stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(r[0]["result"]["instructions"], WITHOUT_CORPUS);
    assert_eq!(r[1]["result"]["instructions"], WITH_CORPUS);
}
