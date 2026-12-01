//! `plumb mcp` (002 US6a, T063, T065; contracts/mcp.md): recorded sessions compared byte for
//! byte with the hand-written goldens in `tests/fixtures/mcp/`, equivalence of every 001-command
//! tool with the CLI's JSON (SC-017), and the process-level lifecycle (exit 0 on end of input,
//! never blocking on a closed stdin). Every test that runs the server has a timeout.

mod common;
mod mcp_session;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use mcp_session::{Session, Step, TIMEOUT, golden, guarded, project, serve};
use plumb::Env;
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

/// Compare the session output with the golden line by line (a readable failure), then byte for
/// byte. The project directory's absolute path is written as `<DIR>` in goldens.
fn assert_session(name: &str, args: &[&str], dir: &Path, subst: &[(&str, Value)]) -> Session {
    let (steps, expected) = golden(name, subst);
    let s = serve(args, dir, steps, Some(1), &WalkdirLister);
    assert_eq!(s.code, 0, "{name}: {}", s.stderr);
    assert_eq!(s.stderr, "", "{name}");
    let got = common::redact_dir(&s.stdout, &[dir], "<DIR>");
    let (g, e): (Vec<&str>, Vec<&str>) = (got.lines().collect(), expected.lines().collect());
    for (i, (a, b)) in g.iter().zip(&e).enumerate() {
        assert_eq!(a, b, "{name}: message {} differs", i + 1);
    }
    assert_eq!(g.len(), e.len(), "{name}: message count\n{got}");
    assert_eq!(got, expected, "{name}");
    s
}

fn example_tools(extra_toml: &str) -> Value {
    let toml = format!("{}{extra_toml}", plumb_fixtures::EXAMPLE_SCHEMA);
    let schema = plumb_core::schema::parse_schema(&toml).unwrap();
    plumb_core::mcp_tools::tools_list(Some(&schema))
}

// --- T063: recorded sessions ------------------------------------------------------------------

#[test]
fn session_initialize() {
    let dir = project();
    assert_session("session-initialize", &["--root", "kb"], dir.path(), &[]);
}

#[test]
fn session_validate() {
    let dir = project();
    assert_session("session-validate", &["--root", "kb"], dir.path(), &[]);
}

#[test]
fn session_errors() {
    let dir = project();
    assert_session("session-errors", &["--root", "missing"], dir.path(), &[]);
}

#[test]
fn session_status() {
    let dir = project();
    assert_session("session-status", &["--root", "kb"], dir.path(), &[]);
}

#[test]
fn session_check() {
    let dir = project();
    assert_session("session-check", &["--root", "kb"], dir.path(), &[]);
}

#[test]
fn session_escalate() {
    let dir = project();
    assert_session("session-escalate", &["--root", "kb"], dir.path(), &[]);
    // Written exactly once, through the CLI's writer.
    assert!(dir.path().join("kb/plumb.escalations").is_file());
}

#[test]
fn session_requirements() {
    let dir = project();
    assert_session("session-requirements", &["--root", "kb"], dir.path(), &[]);
}

/// 003 T026 (FR-013; contracts/mcp.md): the `mentions` tool (default, `all` with a `limit` cut
/// and its truncation object, a refused target, a wrong argument type), and the mentions in the
/// `impact` and `status` results. `structuredContent` is the CLI's JSON plus `exit_code` and
/// `guidance`.
#[test]
fn session_mentions() {
    let dir = project();
    let s = assert_session("session-mentions", &["--root", "kb"], dir.path(), &[]);
    let first: Value = serde_json::from_str(s.stdout.lines().nth(1).unwrap()).unwrap();
    let mut sc = first["result"]["structuredContent"].clone();
    let o = sc.as_object_mut().unwrap();
    o.remove("exit_code");
    o.remove("guidance");
    let env = plumb::Env {
        cwd: dir.path().to_path_buf(),
        lister: &WalkdirLister,
        threads: Some(1),
        claude_project_dir: None,
        home: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    plumb::run(
        ["plumb", "--root", "kb", "--format", "json", "mentions"],
        &env,
        &mut out,
        &mut err,
    );
    // The CLI run sees the file written during the session; the first call did not.
    let mut cli: Value = serde_json::from_slice(&out).unwrap();
    let entries = cli["result"]["entries"].as_array_mut().unwrap();
    entries.retain(|e| e["path"] == "procedures/dunning.md");
    cli["result"]["counts"]["unlinked"] = 1.into();
    assert_eq!(sc, cli);
}

#[test]
fn session_list_changed() {
    let dir = project();
    let memo = "\n[doc_types.memo]\ndescription = \"An internal memo.\"\nid_prefix = \"memo\"\ndir = \"memos\"\n";
    assert_session(
        "session-list-changed",
        &["--root", "kb"],
        dir.path(),
        &[
            ("$TOOLS_LIST", example_tools("")),
            ("$TOOLS_LIST_WITH_MEMO", example_tools(memo)),
        ],
    );
    // The call after the change ran with the new schema: the memo exists.
    assert!(dir.path().join("kb/memos/weekly-note.md").is_file());
}

#[test]
fn session_truncated() {
    let dir = project();
    let s = assert_session("session-truncated", &["--root", "kb"], dir.path(), &[]);
    // Independent of the golden: every serialized structuredContent is within the cap and is
    // content[1] exactly; every text block within 9,000 characters.
    for line in s.stdout.lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        let Some(r) = v
            .get("result")
            .filter(|r| r.get("structuredContent").is_some())
        else {
            continue;
        };
        let sc = r["structuredContent"].to_string();
        assert!(sc.chars().count() <= 40_000, "{}", sc.chars().count());
        assert_eq!(r["content"][1]["text"].as_str().unwrap(), sc);
        assert!(r["content"][0]["text"].as_str().unwrap().chars().count() <= 9_000);
    }
}

/// The served tool list is the core's for the corpus schema (its bytes are golden-tested in
/// plumb-core `mcp_tools`).
#[test]
fn tools_list_is_the_core_tool_list() {
    let dir = project();
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string(),
    )];
    let s = serve(&["--root", "kb"], dir.path(), steps, None, &WalkdirLister);
    assert_eq!(
        s.stdout,
        format!(
            "{}\n",
            json!({"jsonrpc": "2.0", "id": 1, "result": example_tools("")})
        )
    );
}

// --- T065: equivalence with the CLI (SC-017) ----------------------------------------------------

/// `plumb --root kb --format <fmt> <args>` in `dir`.
fn cli(dir: &Path, fmt: &str, args: &[&str]) -> (i32, String) {
    let env = Env {
        cwd: dir.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: None,
        home: None,
    };
    let mut full = vec!["plumb", "--root", "kb", "--format", fmt];
    full.extend_from_slice(args);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = plumb::run(full, &env, &mut out, &mut err);
    assert_eq!(String::from_utf8(err).unwrap(), "");
    (code, String::from_utf8(out).unwrap())
}

/// One `tools/call` in a fresh session; the `result` object.
fn mcp_call(dir: &Path, tool: &str, arguments: Value) -> Value {
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": tool, "arguments": arguments}})
        .to_string(),
    )];
    let s = serve(&["--root", "kb"], dir, steps, None, &WalkdirLister);
    assert_eq!(s.code, 0, "{}", s.stderr);
    let v: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    assert_eq!(s.stdout.lines().count(), 1, "{}", s.stdout);
    v["result"].clone()
}

/// Every file under `dir`, path → bytes.
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_str().unwrap().to_string();
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// Tokens of a text line that carry data: anything with a digit, `#`, `/`, `.` or `-`.
fn facts(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || "`'\"(),:;[]".contains(c))
        // `<min>..<max>` (ref-profile) is two numbers.
        .flat_map(|t| t.split(".."))
        .map(|t| t.trim_end_matches(['.', '…']))
        // A path step `-<type>->` (coverage) names the reference type.
        .map(|t| {
            t.strip_prefix('-')
                .and_then(|t| t.strip_suffix("->"))
                .unwrap_or(t)
        })
        .filter(|t| t.chars().any(|c| c.is_ascii_digit() || "#/.-".contains(c)))
        // `->` is notation (an arrow between source and target), not data.
        .filter(|t| !t.is_empty() && *t != "-" && *t != "—" && *t != "->")
        // plumb's own file names and option words are fixed text, not data.
        .filter(|t| !t.starts_with("plumb.") && !t.starts_with("--"))
        .map(str::to_string)
        .collect()
}

/// SC-017 for one call: run the CLI on one copy and the tool on an identical copy, then compare
/// the JSON, the exit code, the text, `content[1]`, `isError` and (write tools) the files.
fn equivalent(prepare: impl Fn(&Path), tool: &str, arguments: Value, cli_args: &[&str]) -> Value {
    let (a, b) = (project(), project());
    prepare(a.path());
    prepare(b.path());
    let (code, json_out) = cli(a.path(), "json", cli_args);
    let r = mcp_call(b.path(), tool, arguments);
    let sc = &r["structuredContent"];
    assert_eq!(sc["exit_code"], json!(code), "{tool}: exit code");
    let mut stripped = sc.clone();
    for k in ["exit_code", "guidance", "truncation"] {
        stripped.as_object_mut().unwrap().remove(k);
    }
    let want: Value = serde_json::from_str(&json_out).unwrap();
    assert_eq!(stripped, want, "{tool}: structuredContent ≠ CLI JSON");
    assert_eq!(
        serde_json::to_string(&stripped).unwrap(),
        serde_json::to_string(&want).unwrap(),
        "{tool}: key order"
    );
    assert!(sc.get("truncation").is_none(), "{tool}");
    let g = &sc["guidance"];
    assert!(g["kind"].is_string() && g["message"].is_string(), "{tool}");
    assert_eq!(r["content"][1]["text"].as_str().unwrap(), sc.to_string());
    assert_eq!(r["isError"], json!(matches!(code, 2 | 3 | 5)), "{tool}");
    assert_eq!(
        tree(a.path()),
        tree(b.path()),
        "{tool}: written files differ"
    );
    // The text block is the CLI's text plus the guidance line, and says nothing the
    // structured content lacks. (Text runs on a third copy: write commands write.)
    let c = project();
    prepare(c.path());
    let (_, text_out) = cli(c.path(), "text", cli_args);
    let text = r["content"][0]["text"].as_str().unwrap();
    let mut want_text = text_out.trim_end_matches('\n').to_string();
    if !want_text.is_empty() {
        want_text.push('\n');
    }
    let mut next = format!(
        "plumb: next step ({}): {}",
        g["kind"].as_str().unwrap(),
        g["message"].as_str().unwrap()
    );
    if let Some(c) = g["command"].as_str() {
        next.push_str(&format!(" (`{c}`)"));
    }
    want_text.push_str(&next);
    assert_eq!(text, want_text, "{tool}: text");
    let serialized = sc.to_string();
    // A count in the text is a fact of the JSON when it is a list's length there.
    fn lengths(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Array(a) => {
                out.push(a.len().to_string());
                a.iter().for_each(|x| lengths(x, out));
            }
            Value::Object(o) => o.values().for_each(|x| lengths(x, out)),
            _ => {}
        }
    }
    let mut lens = Vec::new();
    lengths(sc, &mut lens);
    // Diff lines (002 US2: `@@` hunk headers and ` `/`-`/`+` lines under a change header) are a
    // rendering of `change.old`/`change.new`, which the structured content carries in full.
    let undiffed: String = text
        .lines()
        .filter(|l| {
            !(l.starts_with("  ") && l[2..].starts_with([' ', '-', '+']) || l.starts_with("  @@ "))
        })
        .collect::<Vec<_>>()
        .join("\n");
    for f in facts(&undiffed) {
        assert!(
            serialized.contains(&f) || lens.contains(&f),
            "{tool}: `{f}` is in the text but not in structuredContent"
        );
    }
    r
}

fn no_change(_: &Path) {}

/// The standard term changes from 30 to 14 days: its dependents become stale.
fn change_standard_term(dir: &Path) {
    let p = dir.join("kb/rules/payment-terms.md");
    let text = std::fs::read_to_string(&p).unwrap();
    let changed = text.replace("within 30 days", "within 14 days");
    assert_ne!(text, changed);
    std::fs::write(&p, changed).unwrap();
}

#[test]
fn read_tools_equal_the_cli() {
    let r = equivalent(no_change, "validate", json!({}), &["validate"]);
    assert_eq!(r["structuredContent"]["exit_code"], 0);
    let broken = |dir: &Path| {
        std::fs::write(
            dir.join("kb/rules/broken.md"),
            "---\nid: rule-broken\ntype: rule\ntitle: Broken\nrefs:\n  requires:\n    - rule-nope\n---\n\n# Broken\n",
        )
        .unwrap();
    };
    let r = equivalent(broken, "validate", json!({}), &["validate"]);
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    equivalent(
        no_change,
        "impact",
        json!({"target": "rule-payment-terms"}),
        &["impact", "rule-payment-terms"],
    );
    equivalent(
        no_change,
        "impact",
        json!({"target": "def-due-date", "soft": true}),
        &["impact", "--soft", "def-due-date"],
    );
    let r = equivalent(
        no_change,
        "impact",
        json!({"target": "rule-nope"}),
        &["impact", "rule-nope"],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    equivalent(
        change_standard_term,
        "impact",
        json!({"target": "rules/payment-terms.md", "changed": true}),
        &["impact", "--changed", "rules/payment-terms.md"],
    );
    equivalent(no_change, "stale", json!({}), &["stale"]);
    let r = equivalent(change_standard_term, "stale", json!({}), &["stale"]);
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    assert!(
        !r["structuredContent"]["result"]["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    // No baseline: exit 4 is an ordinary result.
    let r = equivalent(
        |d: &Path| std::fs::remove_file(d.join("kb/plumb.lock")).unwrap(),
        "stale",
        json!({}),
        &["stale"],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 4);
    assert_eq!(r["isError"], false);
    assert_eq!(r["structuredContent"]["guidance"]["kind"], "lock");
}

#[test]
fn write_tools_equal_the_cli() {
    let r = equivalent(
        no_change,
        "new",
        json!({"doc_type": "rule", "title": "Round invoice totals"}),
        &["new", "rule", "--title", "Round invoice totals"],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 0);
    equivalent(
        no_change,
        "new",
        json!({"doc_type": "rule", "title": "Round", "id": "rule-rounding"}),
        &["new", "rule", "--title", "Round", "--id", "rule-rounding"],
    );
    let r = equivalent(
        no_change,
        "new",
        json!({"doc_type": "rul", "title": "X"}),
        &["new", "rul", "--title", "X"],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    equivalent(
        no_change,
        "link",
        json!({"source": "proc-credit-note#step-2", "ref_type": "requires", "target": "rule-credit-notes"}),
        &[
            "link",
            "proc-credit-note#step-2",
            "requires",
            "rule-credit-notes",
        ],
    );
    let r = equivalent(
        no_change,
        "link",
        json!({"source": "proc-credit-note#step-2", "ref_type": "requries", "target": "rule-credit-notes"}),
        &[
            "link",
            "proc-credit-note#step-2",
            "requries",
            "rule-credit-notes",
        ],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    equivalent(
        no_change,
        "rename_id",
        json!({"old": "def-grace-period", "new": "def-grace-days"}),
        &["rename-id", "def-grace-period", "def-grace-days"],
    );
    // A refused lock (unresolved stale dependents), then ack, then a written lock.
    let r = equivalent(change_standard_term, "lock", json!({}), &["lock"]);
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    let first = {
        let d = project();
        change_standard_term(d.path());
        let (_, out) = cli(d.path(), "json", &["stale"]);
        let v: Value = serde_json::from_str(&out).unwrap();
        v["result"]["entries"][0].clone()
    };
    let (dependent, dependency) = (
        first["dependent"].as_str().unwrap().to_string(),
        first["dependency"].as_str().unwrap().to_string(),
    );
    let r = equivalent(
        change_standard_term,
        "ack",
        json!({"dependent": dependent, "dependency": dependency, "reason": "Still holds: \"14 days\" is quoted elsewhere."}),
        &[
            "ack",
            &dependent,
            "--on",
            &dependency,
            "--reason",
            "Still holds: \"14 days\" is quoted elsewhere.",
        ],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 0);
    // 002 FR-039: a caveat goes through as `--caveat`; an empty one is refused like the CLI.
    let r = equivalent(
        change_standard_term,
        "ack",
        json!({"dependent": dependent, "dependency": dependency, "reason": "checked", "caveat": "Worth a review by finance."}),
        &[
            "ack",
            &dependent,
            "--on",
            &dependency,
            "--reason",
            "checked",
            "--caveat",
            "Worth a review by finance.",
        ],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 0);
    assert_eq!(
        r["structuredContent"]["result"]["added"][0]["caveat"],
        "Worth a review by finance."
    );
    let r = equivalent(
        change_standard_term,
        "ack",
        json!({"dependent": dependent, "dependency": dependency, "reason": "checked", "caveat": " "}),
        &[
            "ack",
            &dependent,
            "--on",
            &dependency,
            "--reason",
            "checked",
            "--caveat",
            " ",
        ],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    assert_eq!(
        r["structuredContent"]["result"]["refused"]["code"],
        "caveat"
    );
    // Acknowledging the direct pairs passes the change on (002 FR-020): ack in rounds until
    // nothing is unresolved, with `--origin` for passed-on pairs.
    let ack_direct = |d: &Path| {
        change_standard_term(d);
        ack_round(d);
    };
    let ack_all = |d: &Path| {
        change_standard_term(d);
        while ack_round(d) > 0 {}
    };
    // The passed-on pair, acknowledged through the tool with its origin.
    let passed = {
        let d = project();
        ack_direct(d.path());
        let (_, out) = cli(d.path(), "json", &["stale"]);
        let v: Value = serde_json::from_str(&out).unwrap();
        v["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["status"] == "unresolved" && e["passed_on"].is_object())
            .expect("a passed-on pair")
            .clone()
    };
    let (dependent, dependency, origin) = (
        passed["dependent"].as_str().unwrap().to_string(),
        passed["dependency"].as_str().unwrap().to_string(),
        passed["passed_on"]["origin"].as_str().unwrap().to_string(),
    );
    let r = equivalent(
        ack_direct,
        "ack",
        json!({"dependent": dependent, "dependency": dependency, "origin": origin, "reason": "checked"}),
        &[
            "ack",
            &dependent,
            "--on",
            &dependency,
            "--origin",
            &origin,
            "--reason",
            "checked",
        ],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 0);
    // stale with passed-on entries: each entry's text spans several lines (old → new text).
    let r = equivalent(ack_direct, "stale", json!({}), &["stale"]);
    assert!(r["content"][0]["text"].as_str().unwrap().contains("\n  "));
    let r = equivalent(ack_all, "lock", json!({}), &["lock"]);
    assert_eq!(r["structuredContent"]["exit_code"], 0);
}

/// An entry whose text spans several lines (a pair and its old → new text) is kept or
/// dropped as a whole when the result is narrowed or cut.
#[test]
fn multi_line_entries_are_cut_whole() {
    let dir = project();
    change_standard_term(dir.path());
    ack_round(dir.path());
    let (_, all) = cli(dir.path(), "json", &["stale"]);
    let all: Value = serde_json::from_str(&all).unwrap();
    let (_, text) = cli(dir.path(), "text", &["stale"]);
    let entries = all["result"]["entries"].as_array().unwrap();
    let p = entries
        .iter()
        .position(|e| e["passed_on"].is_object())
        .unwrap();
    assert!(p + 1 < entries.len(), "an entry after the passed-on one");
    let lines: Vec<&str> = text.lines().collect();
    let block_of = |i: usize| -> Vec<&str> {
        // Entry i's line and its indented continuation lines in the CLI text.
        let mut seen = 0;
        let mut out = Vec::new();
        for l in &lines {
            if !l.starts_with("  ") {
                if seen == i + 1 {
                    break;
                }
                seen += 1;
            }
            if seen == i + 1 {
                out.push(*l);
            }
        }
        out
    };
    assert!(block_of(p).len() >= 2, "{text}");
    let r = mcp_call(dir.path(), "stale", json!({"limit": p + 1}));
    let got = r["content"][0]["text"].as_str().unwrap();
    let mut want: Vec<&str> = (0..=p).flat_map(block_of).collect();
    // The summary and the declared-hard-only line (003 FR-026) end the CLI text.
    let tail = &lines[lines.len() - 2..];
    assert_eq!(
        tail[1],
        "Covers declared hard references only; soft references never make anything stale."
    );
    want.extend(tail);
    let n = entries.len() - p - 1;
    let notice = format!(
        "plumb: list truncated, {n} more {} omitted. Full list: plumb stale",
        if n == 1 { "entry" } else { "entries" }
    );
    want.push(&notice);
    let got_lines: Vec<&str> = got.lines().collect();
    assert_eq!(&got_lines[..got_lines.len() - 1], &want[..], "{got}");
    // Dropping the passed-on entry drops its continuation lines too: the text ends with the
    // previous entry's block (002 US2: continuation lines are old → new diffs, which other
    // entries may share, so compare whole blocks).
    let r = mcp_call(dir.path(), "stale", json!({"limit": p.max(1)}));
    let got = r["content"][0]["text"].as_str().unwrap();
    if p >= 1 {
        assert!(!got.contains(block_of(p)[0]), "{got}");
        let got_lines: Vec<&str> = got.lines().collect();
        let want: Vec<&str> = (0..p).flat_map(block_of).collect();
        assert_eq!(&got_lines[..want.len()], &want[..], "{got}");
        assert!(!got_lines[want.len()].starts_with("  "), "{got}");
    }
}

/// Acknowledge every unresolved pair once (`--origin` for passed-on pairs); the number acked.
fn ack_round(d: &Path) -> usize {
    let (_, out) = cli(d, "json", &["stale"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    let mut n = 0;
    for e in v["result"]["entries"].as_array().unwrap() {
        if e["status"] != "unresolved" {
            continue;
        }
        let mut args = vec![
            "ack",
            e["dependent"].as_str().unwrap(),
            "--on",
            e["dependency"].as_str().unwrap(),
        ];
        if let Some(o) = e["passed_on"]["origin"].as_str() {
            args.extend(["--origin", o]);
        }
        args.extend(["--reason", "checked"]);
        let (code, _) = cli(d, "json", &args);
        assert_eq!(code, 0);
        n += 1;
    }
    n
}

/// tests/fixtures/passed-on-origins in `kb/`: locked, both origins changed (v2), and rule-i#s
/// acknowledged on each, so proc-x#step-1 has two passed-on pairs on rule-i#s.
fn two_origins(d: &Path) {
    let kb = d.join("kb");
    std::fs::remove_dir_all(&kb).unwrap();
    mcp_session::copy_dir(&common_fixture("passed-on-origins/base"), &kb);
    assert_eq!(cli(d, "json", &["lock"]).0, 0);
    mcp_session::copy_dir(&common_fixture("passed-on-origins/changes/v2/files"), &kb);
    for o in ["rule-o1#s", "rule-o2#s"] {
        let (code, _) = cli(
            d,
            "json",
            &["ack", "rule-i#s", "--on", o, "--reason", "still holds"],
        );
        assert_eq!(code, 0);
    }
}

fn common_fixture(name: &str) -> std::path::PathBuf {
    mcp_session::fixture_dir(name)
}

/// SC-017 for the 002 tools: status, check, requirements and escalate (pair, passed-on pair
/// with origin, finding) equal the CLI.
#[test]
fn new_tools_equal_the_cli() {
    let r = equivalent(no_change, "status", json!({}), &["status"]);
    assert_eq!(
        r["structuredContent"]["guidance"],
        r["structuredContent"]["result"]["next_step"]
    );
    let r = equivalent(change_standard_term, "status", json!({}), &["status"]);
    assert_eq!(
        r["structuredContent"]["guidance"],
        r["structuredContent"]["result"]["next_step"]
    );
    equivalent(no_change, "check", json!({}), &["check"]);
    let r = equivalent(change_standard_term, "check", json!({}), &["check"]);
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    equivalent(
        no_change,
        "requirements",
        json!({"target": "proc-dunning#step-2"}),
        &["requirements", "proc-dunning#step-2"],
    );
    equivalent(
        no_change,
        "requirements",
        json!({"target": "procedures/dunning.md", "soft": true}),
        &["requirements", "--soft", "procedures/dunning.md"],
    );
    let r = equivalent(
        no_change,
        "requirements",
        json!({"target": "rule-nope"}),
        &["requirements", "rule-nope"],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    let r = equivalent(
        change_standard_term,
        "escalate",
        json!({"dependent": "proc-customer-onboarding#terms", "dependency": "rule-payment-terms#standard-term", "question": "Is 14 days intended?"}),
        &[
            "escalate",
            "proc-customer-onboarding#terms",
            "--on",
            "rule-payment-terms#standard-term",
            "--question",
            "Is 14 days intended?",
        ],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 0);
    // Waiting on the user after escalating every open item.
    let escalate_all = |d: &Path| {
        change_standard_term(d);
        let (_, out) = cli(d, "json", &["stale"]);
        let v: Value = serde_json::from_str(&out).unwrap();
        for e in v["result"]["entries"].as_array().unwrap() {
            let (code, _) = cli(
                d,
                "json",
                &[
                    "escalate",
                    e["dependent"].as_str().unwrap(),
                    "--on",
                    e["dependency"].as_str().unwrap(),
                    "--question",
                    "Is 14 days intended?",
                ],
            );
            assert_eq!(code, 0);
        }
    };
    let r = equivalent(escalate_all, "check", json!({}), &["check"]);
    assert_eq!(r["structuredContent"]["exit_code"], 6);
    assert_eq!(r["isError"], false);
    // Agent eval follow-up: a lock refused only by escalated items is not about unresolved
    // dependents; the guidance says to wait on the user, as check does.
    let r = equivalent(escalate_all, "lock", json!({}), &["lock"]);
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    assert_eq!(r["structuredContent"]["guidance"]["kind"], "wait-on-user");
    assert_eq!(
        r["structuredContent"]["guidance"]["message"],
        "The lock was refused: every open item is escalated and waits on the user's decision. Finish and tell the user the questions; do not lock."
    );
    let broken = |d: &Path| {
        std::fs::write(
            d.join("kb/rules/broken.md"),
            "---\nid: rule-broken\ntype: rule\ntitle: Broken\nrefs:\n  requires:\n    - rule-nope\n---\n\n# Broken\n",
        )
        .unwrap();
    };
    let r = equivalent(
        broken,
        "escalate",
        json!({"finding": {"path": "rules/broken.md", "rule": "ref.unknown-target", "value": "rule-nope"}, "question": "Create rule-nope?"}),
        &[
            "escalate",
            "--finding",
            "rules/broken.md",
            "--rule",
            "ref.unknown-target",
            "--value",
            "rule-nope",
            "--question",
            "Create rule-nope?",
        ],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 0);
    // A passed-on pair: escalated with its origin.
    let r = equivalent(
        two_origins,
        "escalate",
        json!({"dependent": "proc-x#step-1", "dependency": "rule-i#s", "origin": "rule-o2#s", "question": "Which interest applies?"}),
        &[
            "escalate",
            "proc-x#step-1",
            "--on",
            "rule-i#s",
            "--origin",
            "rule-o2#s",
            "--question",
            "Which interest applies?",
        ],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 0);
}

/// `ack`'s `origin` reaches the command (lead decision 4): with two origins, `origin` selects
/// the pair (CLI: exit 0), a bogus origin and a missing origin are refused like the CLI. A
/// tool that dropped `origin` would get `ambiguous-origin` for the first call.
#[test]
fn ack_origin_reaches_the_command() {
    let ack = |origin: Option<&str>| {
        let mut args = json!({"dependent": "proc-x#step-1", "dependency": "rule-i#s", "reason": "checked", "caveat": "the 7 days are tight"});
        let mut cli_args = vec!["ack", "proc-x#step-1", "--on", "rule-i#s"];
        if let Some(o) = origin {
            args["origin"] = json!(o);
            cli_args.extend(["--origin", o]);
        }
        cli_args.extend(["--reason", "checked", "--caveat", "the 7 days are tight"]);
        equivalent(two_origins, "ack", args, &cli_args)
    };
    let r = ack(Some("rule-o1#s"));
    assert_eq!(r["structuredContent"]["exit_code"], 0);
    assert_eq!(
        r["structuredContent"]["result"]["added"][0]["origin"], "rule-o1#s",
        "{r}"
    );
    let r = ack(Some("rule-bogus#s"));
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    assert_eq!(
        r["structuredContent"]["result"]["refused"]["code"],
        "not-stale"
    );
    let r = ack(None);
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    assert_eq!(
        r["structuredContent"]["result"]["refused"]["code"],
        "ambiguous-origin"
    );
}

/// Arguments that start with `-` are values, not options (the tool passes them after `--`).
#[test]
fn dash_arguments_are_values() {
    equivalent(
        no_change,
        "impact",
        json!({"target": "--soft"}),
        &["impact", "--", "--soft"],
    );
}

/// `path`, `address` and `limit` narrow the result; narrowing by `path`/`address` is not
/// truncation, `limit` is (FR-042a).
#[test]
fn narrowing_parameters() {
    let dir = project();
    change_standard_term(dir.path());
    let (_, all) = cli(dir.path(), "json", &["stale"]);
    let all: Value = serde_json::from_str(&all).unwrap();
    let entries = all["result"]["entries"].as_array().unwrap().clone();
    assert!(entries.len() >= 2, "{all}");
    let addr = entries[0]["dependent"].as_str().unwrap();
    let file = addr.split('#').next().unwrap();
    let r = mcp_call(dir.path(), "stale", json!({"address": file}));
    let sc = &r["structuredContent"];
    let want: Vec<&Value> = entries
        .iter()
        .filter(|e| {
            ["dependent", "dependency"].iter().any(|k| {
                let a = e[*k].as_str().unwrap();
                a == file || a.starts_with(&format!("{file}#"))
            })
        })
        .collect();
    assert_eq!(
        sc["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .collect::<Vec<_>>(),
        want
    );
    assert!(sc.get("truncation").is_none());
    assert_eq!(sc["result"]["counts"], all["result"]["counts"]);
    let r = mcp_call(dir.path(), "stale", json!({"limit": 1}));
    let sc = &r["structuredContent"];
    assert_eq!(sc["result"]["entries"], json!([entries[0]]));
    let n = entries.len() - 1;
    assert_eq!(sc["result"]["omitted"], json!({"entries": n}));
    assert_eq!(
        sc["truncation"],
        json!({"truncated": true, "omitted": n, "full_command": "plumb stale"})
    );
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(text.contains(&format!(
        "plumb: list truncated, {n} more {} omitted. Full list: plumb stale",
        if n == 1 { "entry" } else { "entries" }
    )));
    // The text lists only the kept entry.
    let second = format!(
        "{} depends on {}",
        entries[1]["dependent"].as_str().unwrap(),
        entries[1]["dependency"].as_str().unwrap()
    );
    assert!(!text.contains(&second), "{text}");
}

// --- lifecycle through the real binary ----------------------------------------------------------

/// Spawn the binary, write `input`, close stdin and wait for the exit (with a timeout).
fn binary(args: &[&str], dir: &Path, input: &[u8]) -> (i32, String) {
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_plumb"))
        .args(args)
        .current_dir(dir)
        .env_remove("CLAUDE_PROJECT_DIR")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input).unwrap();
    drop(stdin);
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            let mut out = String::new();
            child
                .stdout
                .take()
                .unwrap()
                .read_to_string(&mut out)
                .unwrap();
            return (status.code().unwrap(), out);
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            panic!("plumb mcp did not exit after stdin closed");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn closed_stdin_exits_0() {
    let dir = project();
    let (code, out) = binary(&["--root", "kb", "mcp"], dir.path(), b"");
    assert_eq!((code, out.as_str()), (0, ""));
}

/// A last line without `\n` is still answered; then end of input ends the server.
#[test]
fn last_line_without_newline() {
    let dir = project();
    let (code, out) = binary(
        &["--root", "kb", "mcp"],
        dir.path(),
        br#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#,
    );
    assert_eq!(code, 0);
    assert_eq!(out, "{\"jsonrpc\":\"2.0\",\"id\":9,\"result\":{}}\n");
}

/// Answers are written per line while stdin stays open (the server never reads ahead to the
/// end of input), and closing stdin then ends it with exit 0.
#[test]
fn answers_while_stdin_is_open() {
    let dir = project();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_plumb"))
        .args(["--root", "kb", "mcp"])
        .current_dir(dir.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = std::io::BufReader::new(child.stdout.take().unwrap());
    stdin
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n")
        .unwrap();
    stdin.flush().unwrap();
    let line = guarded(move || {
        let mut line = String::new();
        std::io::BufRead::read_line(&mut stdout, &mut line).unwrap();
        line
    });
    assert_eq!(line, "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}\n");
    drop(stdin);
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            panic!("plumb mcp did not exit after stdin closed");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(status.code(), Some(0));
}

/// A narrowed `status` text keeps only the entry lines of the kept entries: the guidance names
/// every escalated pair (and the review entries name the changed addresses), yet lines about
/// addresses outside the narrowing are dropped (contracts/mcp.md: the text never says more
/// than `structuredContent`).
#[test]
fn narrowed_status_text_drops_lines_the_guidance_names() {
    let dir = project();
    change_standard_term(dir.path());
    let dependents = [
        "proc-customer-onboarding#terms",
        "proc-invoice-approval#step-1",
        "proc-invoice-approval#step-2",
        "rule-reminders#first-reminder",
    ];
    for d in dependents {
        let (code, _) = cli(
            dir.path(),
            "json",
            &[
                "escalate",
                d,
                "--on",
                "rule-payment-terms#standard-term",
                "--question",
                "Is 14 days intended?",
            ],
        );
        assert_eq!(code, 0);
    }
    let r = mcp_call(dir.path(), "status", json!({"address": "rule-reminders"}));
    let sc = &r["structuredContent"];
    let message = sc["guidance"]["message"].as_str().unwrap();
    for d in dependents {
        assert!(message.contains(d), "the guidance names {d}: {message}");
    }
    assert_eq!(sc["result"]["changed"], json!([]));
    assert_eq!(sc["result"]["escalated_pairs"].as_array().unwrap().len(), 1);
    let text = r["content"][0]["text"].as_str().unwrap();
    let entry_lines: Vec<&str> = text.lines().filter(|l| l.starts_with("  ")).collect();
    assert_eq!(
        entry_lines,
        [
            "  rule-reminders#first-reminder depends on rule-payment-terms#standard-term: Is 14 days intended?"
        ],
        "{text}"
    );
    assert!(text.contains("Changed since the last lock (2):\nNeeds review: nothing.\n"));
}

// --- 003 US2 (T045): the `coverage` tool -------------------------------------------------------

/// Recorded session on the invoicing fixture: structured selectors (the Q4 shape), an unknown
/// field refused with `fix-error`, a malformed selector (exit 2) and the tool list with the
/// schema's enums. Hand-written golden.
#[test]
fn session_coverage() {
    let dir = project();
    assert_session(
        "session-coverage",
        &["--root", "kb"],
        dir.path(),
        &[("$TOOLS_LIST", example_tools(""))],
    );
}

/// A project directory with the generated corpus (seed 2026, 2,000 files: the eval's L3 corpus)
/// at `kb/`.
fn generated_project() -> tempfile::TempDir {
    let g = plumb_fixtures::generate(2026, 2000);
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, content: &str| {
        let p = dir.path().join("kb").join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    };
    for (p, c) in &g.files {
        write(p, c);
    }
    write("plumb.toml", &g.schema);
    dir
}

/// The L3 shape on the generated corpus, cut by `limit` (the truncation object, the per-list
/// `omitted` count, the full command and the cut text). Hand-written golden.
#[test]
fn session_coverage_generated_limit() {
    let dir = generated_project();
    assert_session(
        "session-coverage-generated",
        &["--root", "kb"],
        dir.path(),
        &[],
    );
}

/// contracts/mcp.md: `structuredContent` equals the CLI's JSON (minus `exit_code`, `guidance`,
/// `truncation`), and the text is the CLI's plus the guidance line, for computed, covered,
/// refused and depth-limited queries.
#[test]
fn coverage_equals_the_cli() {
    let r = equivalent(
        no_change,
        "coverage",
        json!({"from": {"doc_types": ["procedure"], "kind": "section"}, "to": {"doc_types": ["regulation"]}}),
        &[
            "coverage",
            "--from",
            "procedure",
            "--from-kind",
            "section",
            "--to",
            "regulation",
        ],
    );
    assert_eq!(r["structuredContent"]["guidance"]["kind"], "none");
    equivalent(
        no_change,
        "coverage",
        json!({"from": {"doc_types": ["regulation"], "kind": "section"}, "to": {"doc_types": ["procedure", "rule"], "where": [{"field": "title", "op": "!=", "value": "Dunning"}]}, "via": ["class:hard", "uses-term"], "direction": "downstream", "max_depth": 2, "covered": true}),
        &[
            "coverage",
            "--from",
            "regulation",
            "--from-kind",
            "section",
            "--to",
            "procedure,rule",
            "--to-where",
            "title!=Dunning",
            "--via",
            "class:hard",
            "--via",
            "uses-term",
            "--direction",
            "downstream",
            "--max-depth",
            "2",
            "--covered",
        ],
    );
    // Empty selectors select every node (`--from ''`).
    equivalent(
        no_change,
        "coverage",
        json!({"from": {}, "to": {"kind": "file"}, "covered": true}),
        &["coverage", "--from", "", "--to-kind", "file", "--covered"],
    );
    let r = equivalent(
        no_change,
        "coverage",
        json!({"from": {"doc_types": ["procedur"]}, "to": {}}),
        &["coverage", "--from", "procedur", "--to", ""],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    assert_eq!(r["structuredContent"]["guidance"]["kind"], "fix-error");
    assert_eq!(
        r["structuredContent"]["result"]["refused"]["suggestion"],
        "procedure"
    );
    // An empty field name is refused by the command (exit 1), not as an argument.
    let r = equivalent(
        no_change,
        "coverage",
        json!({"from": {"where": [{"field": "", "op": "=", "value": "x"}]}, "to": {}}),
        &["coverage", "--from-where", "=x", "--to", ""],
    );
    assert_eq!(
        r["structuredContent"]["result"]["refused"]["rule"],
        "invalid-selector"
    );
}

// --- 003 US3 (T055): ref_profile ------------------------------------------------------------------

/// A recorded session on the NIST-like slice with the two wrong links (hand-written golden
/// `tests/fixtures/mcp/session-ref-profile.jsonl`): the profile of `enhances`, an unknown type
/// (refused with the closest name, exit 1) and an argument of the wrong type (exit 2).
#[test]
fn session_ref_profile() {
    let dir = tempfile::tempdir().unwrap();
    mcp_session::copy_dir(
        &mcp_session::fixture_dir("nist-slice-wrong-enhances"),
        &dir.path().join("kb"),
    );
    let before = tree(dir.path());
    assert_session("session-ref-profile", &["--root", "kb"], dir.path(), &[]);
    // Never writes (FR-024).
    assert_eq!(tree(dir.path()), before);
}

/// MCP equals CLI (SC-017 for the new tool) on invoicing: all types, one type, a refusal.
#[test]
fn ref_profile_equals_the_cli() {
    // 006: with the example schema's `instructions` type the full profile of invoicing has 30
    // suggestions, and its text passes the 9,000-character cap of `content[0]` (entries dropped
    // and counted, as specified); the structured result is still the CLI's, and the text is
    // compared on the `requires` profile, which fits.
    let p = project();
    let (code, json_out) = cli(p.path(), "json", &["ref-profile"]);
    let r = mcp_call(project().path(), "ref_profile", json!({}));
    let mut stripped = r["structuredContent"].clone();
    for k in ["exit_code", "guidance", "truncation"] {
        stripped.as_object_mut().unwrap().remove(k);
    }
    assert_eq!(code, 0);
    assert_eq!(stripped, serde_json::from_str::<Value>(&json_out).unwrap());
    assert_eq!(r["structuredContent"]["exit_code"], 0);
    assert_eq!(
        r["structuredContent"]["result"]["suggestions"]
            .as_array()
            .unwrap()
            .len(),
        30
    );
    equivalent(
        no_change,
        "ref_profile",
        json!({"ref_type": "requires"}),
        &["ref-profile", "--ref-type", "requires"],
    );
    equivalent(
        no_change,
        "ref_profile",
        json!({"ref_type": "uses-term"}),
        &["ref-profile", "--ref-type", "uses-term"],
    );
    let r = equivalent(
        no_change,
        "ref_profile",
        json!({"ref_type": "require"}),
        &["ref-profile", "--ref-type", "require"],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    assert_eq!(r["structuredContent"]["guidance"]["kind"], "fix-error");
}

/// A corpus whose profile is larger than the 40,000-character cap: 14 document types `t00` …
/// `t13`, each with one document linking to the next type, so every type is a source and a
/// target of `links`: 14·14 − 14 = 182 forbid suggestions, plus `min = 1` and `max = 1` for
/// each of the 14 occurring pairs (one document per type), 210 in all. The tool cuts whole
/// suggestions; the text keeps exactly the kept TOML blocks (each `[[constraints]]` block is
/// one entry, the "Suggested constraints" line stays with the first).
#[test]
fn ref_profile_cuts_whole_suggestions() {
    let dir = tempfile::tempdir().unwrap();
    let kb = dir.path().join("kb");
    let mut toml = String::from(
        "schema_version = 1\n\n[corpus]\ninclude = [\"**/*.md\"]\n\n[ref_types.links]\ndescription = \"A link.\"\nclass = \"soft\"\n",
    );
    for i in 0..14 {
        toml.push_str(&format!(
            "\n[doc_types.t{i:02}]\ndescription = \"Type {i}.\"\nid_prefix = \"t{i:02}\"\ndir = \"t{i:02}\"\n"
        ));
        let next = (i + 1) % 14;
        let p = kb.join(format!("t{i:02}/d.md"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            p,
            format!(
                "---\nid: t{i:02}-d\ntype: t{i:02}\nrefs:\n  links: [t{next:02}-d]\n---\n\n# D\n"
            ),
        )
        .unwrap();
    }
    std::fs::write(kb.join("plumb.toml"), toml).unwrap();
    let (code, json_out) = cli(dir.path(), "json", &["ref-profile"]);
    assert_eq!(code, 0, "{json_out}");
    let all: Value = serde_json::from_str(&json_out).unwrap();
    let all_suggestions = all["result"]["suggestions"].as_array().unwrap();
    assert_eq!(all_suggestions.len(), 210);
    assert_eq!(all["errors"], json!([]));
    let r = mcp_call(dir.path(), "ref_profile", json!({}));
    let sc = &r["structuredContent"];
    assert!(sc.to_string().chars().count() <= 40_000);
    let kept = sc["result"]["suggestions"].as_array().unwrap();
    assert!(!kept.is_empty() && kept.len() < 210, "{}", kept.len());
    assert_eq!(
        sc["result"]["omitted"]["suggestions"],
        json!(210 - kept.len())
    );
    assert_eq!(kept[..], all_suggestions[..kept.len()]);
    assert_eq!(sc["truncation"]["full_command"], "plumb ref-profile");
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(text.chars().count() <= 9_000);
    // Every TOML block in the text is a kept suggestion, in order; nothing cut is shown.
    let blocks: Vec<&str> = text.split("[[constraints]]\n").skip(1).collect();
    assert!(!blocks.is_empty() && blocks.len() <= kept.len(), "{text}");
    for (b, s) in blocks.iter().zip(kept) {
        let toml = s["toml"].as_str().unwrap();
        assert!(b.starts_with(&toml["[[constraints]]\n".len()..]), "{b}");
    }
    assert!(text.contains(
        "Suggested constraints (copy into plumb.toml if they state your intent; never applied by plumb):\n[[constraints]]\n"
    ));
    for s in &all_suggestions[kept.len()..] {
        assert!(
            !text.contains(s["description"].as_str().unwrap()),
            "{}",
            s["description"]
        );
    }
    assert!(text.contains("plumb: list truncated,"), "{text}");
}

/// `kb/` with `n` document types `t00` … and one document each that references every other
/// type's document over each of `ref_types` (a full mesh; review of US3, round 1).
fn mesh(n: usize, ref_types: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let kb = dir.path().join("kb");
    let mut toml = String::from("schema_version = 1\n\n[corpus]\ninclude = [\"**/*.md\"]\n");
    for r in ref_types {
        toml.push_str(&format!(
            "\n[ref_types.{r}]\ndescription = \"A link.\"\nclass = \"soft\"\n"
        ));
    }
    for i in 0..n {
        toml.push_str(&format!(
            "\n[doc_types.t{i:02}]\ndescription = \"Type {i}.\"\nid_prefix = \"t{i:02}\"\ndir = \"t{i:02}\"\n"
        ));
        let targets: Vec<String> = (0..n)
            .filter(|j| *j != i)
            .map(|j| format!("t{j:02}-d"))
            .collect();
        let refs: String = ref_types
            .iter()
            .map(|r| format!("  {r}: [{}]\n", targets.join(", ")))
            .collect();
        let p = kb.join(format!("t{i:02}/d.md"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            p,
            format!("---\nid: t{i:02}-d\ntype: t{i:02}\nrefs:\n{refs}---\n\n# D\n"),
        )
        .unwrap();
    }
    std::fs::write(kb.join("plumb.toml"), toml).unwrap();
    dir
}

/// The 20-type mesh: `links` has 20·19 = 380 pairs (each 1 reference from 1 document, per
/// document 1..1, one example at line 5) and 20 forbid (t_i → t_i) + 380 min + 380 max = 780
/// suggestions. Far over the cap: the type entry stays with its total, its pairs are cut at
/// whole pairs (a prefix, `omitted.pairs`), every suggestion is cut first
/// (`omitted.suggestions` = 780), and the kept pairs use the budget (the next one would not
/// fit). The text shows a prefix of the kept pairs; its notice counts everything left out.
#[test]
fn ref_profile_cuts_pairs_inside_a_type() {
    let dir = mesh(20, &["links"]);
    let (code, json_out) = cli(dir.path(), "json", &["ref-profile"]);
    assert_eq!(code, 0);
    let all: Value = serde_json::from_str(&json_out).unwrap();
    let all_pairs = all["result"]["ref_types"][0]["pairs"].as_array().unwrap();
    assert_eq!(all_pairs.len(), 380);
    assert_eq!(
        all_pairs[0],
        json!({
            "from_type": "t00", "to_type": "t01", "count": 1, "sources": 1,
            "per_document": {"min": 1, "max": 1},
            "by_kind": {"file_to_file": 1, "file_to_section": 0, "section_to_file": 0, "section_to_section": 0},
            "examples": [{"from": "t00-d", "to": "t01-d", "path": "t00/d.md", "line": 5}],
            "constraints": []
        })
    );
    assert_eq!(all["result"]["suggestions"].as_array().unwrap().len(), 780);
    let r = mcp_call(dir.path(), "ref_profile", json!({}));
    let sc = &r["structuredContent"];
    let size = sc.to_string().chars().count();
    assert!(size <= 40_000, "{size}");
    let t = &sc["result"]["ref_types"][0];
    assert_eq!(sc["result"]["ref_types"].as_array().unwrap().len(), 1);
    assert_eq!(
        (&t["ref_type"], &t["class"], &t["total"]),
        (&json!("links"), &json!("soft"), &json!(380))
    );
    let kept = t["pairs"].as_array().unwrap();
    let k = kept.len();
    assert!(k > 100 && k < 380, "{k}");
    assert_eq!(kept[..], all_pairs[..k]);
    assert_eq!(t["omitted"], json!({"pairs": 380 - k}));
    assert_eq!(sc["result"]["suggestions"], json!([]));
    assert_eq!(sc["result"]["omitted"], json!({"suggestions": 780}));
    assert_eq!(
        sc["truncation"],
        json!({"truncated": true, "omitted": 380 - k + 780, "full_command": "plumb ref-profile"})
    );
    // The budget is used: one more pair would not fit.
    assert!(size + all_pairs[k].to_string().chars().count() + 1 > 40_000);
    assert_eq!(r["content"][1]["text"].as_str().unwrap(), sc.to_string());
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(text.chars().count() <= 9_000);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "links (soft): 380 references");
    let shown: Vec<&str> = lines[1..]
        .iter()
        .copied()
        .take_while(|l| l.starts_with("  "))
        .collect();
    // Each pair is its line and one example line.
    assert_eq!(shown.len() % 2, 0);
    let pairs_shown = shown.len() / 2;
    assert!(pairs_shown > 0 && pairs_shown <= k);
    for (i, p) in all_pairs[..pairs_shown].iter().enumerate() {
        let (f, to) = (
            p["from_type"].as_str().unwrap(),
            p["to_type"].as_str().unwrap(),
        );
        assert_eq!(
            shown[2 * i],
            format!("  {f} -> {to}  1  (1 document; per {f} 1..1)")
        );
        assert_eq!(shown[2 * i + 1], format!("    {f}/d.md:5  {f}-d -> {to}-d"));
    }
    assert!(!text.contains("Suggested constraints"), "{text}");
    assert!(!text.contains("[[constraints]]"));
    let rest: Vec<&str> = lines[1 + shown.len()..].to_vec();
    assert_eq!(
        rest[..2],
        [
            "plumb ref-profile: 1 reference type, 780 suggested constraints",
            format!(
                "plumb: list truncated, {} more entries omitted. Full list: plumb ref-profile",
                380 - pairs_shown + 780
            )
            .as_str()
        ]
    );
    assert!(
        rest[2].starts_with("plumb: next step (none): "),
        "{}",
        rest[2]
    );
    assert_eq!(rest.len(), 3);
}

/// Two reference types over the same mesh: pairs are kept round-robin, so both types keep
/// their entries, totals and about the same number of pairs.
#[test]
fn ref_profile_keeps_every_type_round_robin() {
    let dir = mesh(20, &["cites", "links"]);
    let r = mcp_call(dir.path(), "ref_profile", json!({}));
    let sc = &r["structuredContent"];
    assert!(sc.to_string().chars().count() <= 40_000);
    let types = sc["result"]["ref_types"].as_array().unwrap();
    assert_eq!(types.len(), 2);
    let kept: Vec<usize> = types
        .iter()
        .map(|t| {
            assert_eq!(t["total"], 380);
            let k = t["pairs"].as_array().unwrap().len();
            assert_eq!(t["omitted"], json!({"pairs": 380 - k}));
            k
        })
        .collect();
    assert!(kept[0] > 0 && kept[0] - kept[1] <= 1, "{kept:?}");
    assert_eq!(sc["result"]["omitted"], json!({"suggestions": 1560}));
}

/// 003 US4 (FR-026, contracts/mcp.md "Guidance"): impact, requirements and stale guidance ends
/// 002's message with what the result covers; a refused target has no result and no sentence.
#[test]
fn guidance_says_what_the_result_covers() {
    const DECLARED: &str = "Covers declared references only; text that names an item without a reference: plumb mentions.";
    const HARD: &str =
        "Covers declared hard references only; soft references never make anything stale.";
    let dir = project();
    let message = |tool: &str, args: Value| {
        let r = mcp_call(dir.path(), tool, args);
        r["structuredContent"]["guidance"]["message"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(
        message("stale", json!({})),
        format!("Nothing is unresolved. {HARD}")
    );
    assert_eq!(
        message("impact", json!({"target": "def-due-date"})),
        format!("Nothing depends on the target. {DECLARED}")
    );
    assert_eq!(
        message("impact", json!({"target": "rule-payment-terms"})),
        format!(
            "After changing the target, review each listed dependent: update it, or acknowledge it with ack when it still holds as written. {DECLARED} 1 unlinked mention listed in `mentions` (advisory): link each one or mark it as a plain mention."
        )
    );
    assert_eq!(
        message("impact", json!({"target": "rule-nope"})),
        "The target was refused: correct it as `result.refused.fix` says, then call impact again."
    );
    assert_eq!(
        message("requirements", json!({"target": "rule-nope"})),
        "The target was refused: correct it as `result.refused.fix` says, then call requirements again."
    );
    change_standard_term(dir.path());
    assert_eq!(
        message("stale", json!({})),
        format!(
            "Review each unresolved dependent: update it, or acknowledge it with ack when it still holds as written. {HARD}"
        )
    );
    let r = mcp_call(dir.path(), "stale", json!({}));
    assert_eq!(r["structuredContent"]["result"]["covers"], "declared-hard");
}

// --- 006 US3 (T035): the `notlink` tool and the FR-025 readers ------------------------------

/// The `notlink` tool runs `plumb notlink` (record, prune, normalize) with the CLI's JSON, exit
/// code and written files; a wrong combination of arguments is an argument error.
#[test]
fn notlink_tool_matches_the_cli() {
    let none = |_: &Path| {};
    let (from, to) = ("proc-dunning#step-2", "rule-payment-terms#standard-term");
    let r = equivalent(
        none,
        "notlink",
        json!({"from": from, "to": to, "text": to, "reason": "an example, not a dependency"}),
        &[
            "notlink",
            from,
            to,
            "--text",
            to,
            "--reason",
            "an example, not a dependency",
        ],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 0);
    assert_eq!(r["structuredContent"]["result"]["added"][0]["from"], from);
    let r = equivalent(
        none,
        "notlink",
        json!({"from": from, "to": to, "text": "standard term", "reason": "r"}),
        &[
            "notlink",
            from,
            to,
            "--text",
            "standard term",
            "--reason",
            "r",
        ],
    );
    assert_eq!(r["structuredContent"]["exit_code"], 1);
    assert_eq!(
        r["structuredContent"]["result"]["refused"]["code"],
        "notlink.no-mention"
    );
    let unsorted = |d: &Path| {
        std::fs::write(
            d.join("kb/plumb.notlinks"),
            format!(
                "{{\"plumb_notlinks\":1}}\n{{\"from\":\"{from}\",\"to\":\"{to}\",\"text\":\"{to}\",\"reason\":\"r\"}}\n{{\"from\":\"a\",\"to\":\"b\",\"text\":\"gone\",\"reason\":\"r\"}}\n"
            ),
        )
        .unwrap();
    };
    let r = equivalent(
        unsorted,
        "notlink",
        json!({"normalize": true}),
        &["notlink", "--normalize"],
    );
    assert_eq!(r["structuredContent"]["result"]["normalized"], true);
    let r = equivalent(
        unsorted,
        "notlink",
        json!({"prune": true}),
        &["notlink", "--prune"],
    );
    assert_eq!(
        r["structuredContent"]["result"]["pruned"][0]["text"],
        "gone"
    );
    // The dismissed mention is gone from the mentions tool, as from the CLI.
    let r = equivalent(unsorted, "mentions", json!({}), &["mentions"]);
    assert_eq!(r["structuredContent"]["result"]["counts"]["dismissed"], 1);
    assert_eq!(r["structuredContent"]["result"]["entries"], json!([]));
    let dir = project();
    for args in [
        json!({}),
        json!({"from": from, "to": to, "text": to}),
        json!({"prune": true, "normalize": true}),
        json!({"prune": true, "from": from}),
    ] {
        let r = mcp_call(dir.path(), "notlink", args.clone());
        assert_eq!(r["isError"], true, "{args}");
    }
}

/// FR-025 through the tools: a malformed line is an input error for `mentions` and `status`
/// (exit 5, result included), and only `complete: false` for `impact` and `requirements`.
#[test]
fn malformed_notlinks_through_the_tools() {
    let malformed = |d: &Path| {
        std::fs::write(
            d.join("kb/plumb.notlinks"),
            "{\"plumb_notlinks\":1}\nnot json\n",
        )
        .unwrap();
    };
    for (tool, args, cli_args, code) in [
        ("mentions", json!({}), &["mentions"][..], 5),
        ("status", json!({}), &["status"], 5),
        (
            "impact",
            json!({"target": "rule-payment-terms#standard-term"}),
            &["impact", "rule-payment-terms#standard-term"],
            0,
        ),
        (
            "requirements",
            json!({"target": "proc-dunning#step-2"}),
            &["requirements", "proc-dunning#step-2"],
            0,
        ),
    ] {
        let r = equivalent(malformed, tool, args, cli_args);
        let sc = &r["structuredContent"];
        assert_eq!(sc["exit_code"], code, "{tool}");
        assert_eq!(sc["complete"], false, "{tool}");
        assert_eq!(
            sc["result"]["notlinks_problems"][0]["code"], "notlinks.malformed",
            "{tool}"
        );
        assert_eq!(r["isError"], code == 5, "{tool}");
    }
}

// --- 006 US5 (T057): undefined citations through the tools ---------------------------------

/// The project's `kb` replaced by the numbering fixture (`tests/fixtures/numbering/`).
fn numbering_kb(d: &Path) {
    let kb = d.join("kb");
    std::fs::remove_dir_all(&kb).unwrap();
    mcp_session::copy_dir(&common_fixture("numbering"), &kb);
}

/// The `mentions` tool lists `undefined` and `ambiguous_keys` as the CLI does; open undefined
/// citations of advisory numberings select `link-mentions` even without unlinked mentions
/// (contracts/mcp.md "Guidance"); `notlink` refuses a strict numbering's citation as the CLI.
#[test]
fn undefined_citations_through_the_tools() {
    let r = equivalent(numbering_kb, "mentions", json!({}), &["mentions"]);
    let sc = &r["structuredContent"];
    assert_eq!(sc["result"]["undefined"].as_array().unwrap().len(), 7);
    assert_eq!(sc["guidance"]["kind"], "link-mentions");
    // Only undefined citations left: every `key` mention recorded as not a link.
    let only_undefined = |d: &Path| {
        numbering_kb(d);
        let (_, out) = cli(d, "json", &["mentions"]);
        let v: Value = serde_json::from_str(&out).unwrap();
        for m in v["result"]["entries"].as_array().unwrap() {
            let (code, out) = cli(
                d,
                "json",
                &[
                    "notlink",
                    m["source"].as_str().unwrap(),
                    m["target"].as_str().unwrap(),
                    "--text",
                    m["text"].as_str().unwrap(),
                    "--reason",
                    "an example",
                ],
            );
            // A key with several occurrences is recorded once.
            assert!(
                code == 0 || out.contains("notlink.already-dismissed"),
                "{out}"
            );
        }
    };
    let r = equivalent(only_undefined, "mentions", json!({}), &["mentions"]);
    let sc = &r["structuredContent"];
    assert_eq!(sc["result"]["counts"]["unlinked"], 0);
    assert_eq!(sc["guidance"]["kind"], "link-mentions");
    let message = sc["guidance"]["message"].as_str().unwrap();
    assert!(
        message.starts_with("For each undefined citation (`undefined`)"),
        "{message}"
    );
    let r = equivalent(
        numbering_kb,
        "notlink",
        json!({"from": "pol-retention#controls", "to": "ctl:CTL-9", "text": "CTL-9", "reason": "r"}),
        &[
            "notlink",
            "pol-retention#controls",
            "ctl:CTL-9",
            "--text",
            "CTL-9",
            "--reason",
            "r",
        ],
    );
    assert_eq!(
        r["structuredContent"]["result"]["refused"]["code"],
        "notlink.strict-numbering"
    );
    // `review` lists the `undefined` lines as the CLI; `mentions_apply` refuses an accept on one
    // and writes a reject, with the CLI's result.
    let r = equivalent(
        numbering_kb,
        "mentions",
        json!({"review": true}),
        &["mentions", "--review"],
    );
    let lines = r["structuredContent"]["result"]["lines"]
        .as_array()
        .unwrap();
    assert_eq!(lines.iter().filter(|l| l["kind"] == "undefined").count(), 5);
    assert!(
        r["structuredContent"]["guidance"]["message"]
            .as_str()
            .unwrap()
            .contains("Lines of kind `undefined`")
    );
    for (decision, code) in [
        (json!({"decision": "accept", "type": "see-also"}), 1),
        (json!({"decision": "reject", "reason": "reserved"}), 0),
    ] {
        let mut item =
            json!({"from": "pol-retention#scope", "to": "adr:ADR-100", "text": "ADR-100"});
        item.as_object_mut()
            .unwrap()
            .extend(decision.as_object().unwrap().clone());
        let (a, b) = (project(), project());
        numbering_kb(a.path());
        numbering_kb(b.path());
        let mut line = item.clone();
        line.as_object_mut()
            .unwrap()
            .insert("kind".into(), json!("undefined"));
        std::fs::write(
            a.path().join("r.jsonl"),
            format!("{{\"plumb_review\":1}}\n{line}\n"),
        )
        .unwrap();
        let (cli_code, out) = cli(a.path(), "json", &["mentions", "--apply", "r.jsonl"]);
        std::fs::remove_file(a.path().join("r.jsonl")).unwrap();
        assert_eq!(cli_code, code, "{out}");
        let r = mcp_call(b.path(), "mentions_apply", json!({"decisions": [item]}));
        let want: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(r["structuredContent"]["result"], want["result"]);
        assert_eq!(tree(a.path()), tree(b.path()));
    }
}

/// 006 US6 (T061, FR-054, contracts/mcp.md): the `link`, `impact`, `requirements`, `stale`,
/// `ack`, `escalate` and `coverage` tools take entry addresses (`<doc-id>@<key>`) and return
/// the CLI's JSON; the tool list names the entry form and offers the node kind `entry` only
/// when the schema enables entries.
#[test]
fn entry_tools_equal_the_cli() {
    fn entries_project(change: bool) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        mcp_session::copy_dir(&common::fixture_dir("entries"), &dir.path().join("kb"));
        if change {
            let p = dir.path().join("kb/docs/decisions.md");
            let t = std::fs::read_to_string(&p).unwrap();
            std::fs::write(&p, t.replace("seven years", "ten years")).unwrap();
        }
        dir
    }
    let cases: Vec<(bool, &str, Value, Vec<&str>)> = vec![
        (
            false,
            "link",
            json!({"source": "register-decisions@ADR-12", "ref_type": "requires", "target": "rule-logging#scope"}),
            vec![
                "link",
                "register-decisions@ADR-12",
                "requires",
                "rule-logging#scope",
            ],
        ),
        (
            false,
            "impact",
            json!({"target": "register-decisions@ADR-12"}),
            vec!["impact", "register-decisions@ADR-12"],
        ),
        (
            false,
            "requirements",
            json!({"target": "register-checks@CHK-2"}),
            vec!["requirements", "register-checks@CHK-2"],
        ),
        (
            false,
            "impact",
            json!({"target": "register-decisions@ADR-7"}),
            vec!["impact", "register-decisions@ADR-7"],
        ),
        (
            true,
            "stale",
            json!({"address": "register-decisions@ADR-12"}),
            vec!["stale"],
        ),
        (
            true,
            "ack",
            json!({"dependent": "pol-retention#scope", "dependency": "register-decisions@ADR-12", "reason": "ten years still covers it"}),
            vec![
                "ack",
                "pol-retention#scope",
                "--on",
                "register-decisions@ADR-12",
                "--reason",
                "ten years still covers it",
            ],
        ),
        (
            true,
            "escalate",
            json!({"dependent": "pol-retention#scope", "dependency": "register-decisions@ADR-12", "question": "Is ten years right?"}),
            vec![
                "escalate",
                "pol-retention#scope",
                "--on",
                "register-decisions@ADR-12",
                "--question",
                "Is ten years right?",
            ],
        ),
        (
            false,
            "coverage",
            json!({"from": {"doc_types": ["register"], "kind": "entry"}, "to": {"doc_types": ["rule"]}, "covered": true}),
            vec![
                "coverage",
                "--from",
                "register",
                "--from-kind",
                "entry",
                "--to",
                "rule",
                "--covered",
            ],
        ),
    ];
    for (change, tool, arguments, args) in cases {
        let (a, b) = (entries_project(change), entries_project(change));
        let (code, out) = cli(a.path(), "json", &args);
        let r = mcp_call(b.path(), tool, arguments);
        let sc = &r["structuredContent"];
        assert_eq!(sc["exit_code"], json!(code), "{tool}");
        let mut stripped = sc.clone();
        for k in ["exit_code", "guidance", "truncation"] {
            stripped.as_object_mut().unwrap().remove(k);
        }
        let want: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(stripped, want, "{tool}: structuredContent ≠ CLI JSON");
        assert_eq!(
            tree(a.path()),
            tree(b.path()),
            "{tool}: written files differ"
        );
    }
    // The tool list with entries names the entry form and offers `entry`; without, it is the
    // pre-006 list.
    let dir = entries_project(false);
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string(),
    )];
    let s = serve(&["--root", "kb"], dir.path(), steps, None, &WalkdirLister);
    let list: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    let tools = list["result"]["tools"].as_array().unwrap();
    let find = |n: &str| tools.iter().find(|t| t["name"] == n).unwrap().clone();
    assert!(
        find("impact")["inputSchema"]["properties"]["target"]["description"]
            .as_str()
            .unwrap()
            .contains("`<id>@<key>`")
    );
    assert_eq!(
        find("coverage")["inputSchema"]["properties"]["from"]["properties"]["kind"]["enum"],
        json!(["file", "section", "entry", "any"])
    );
    let plain = plumb_core::mcp_tools::tools_list(None);
    assert!(!plain.to_string().contains("`<id>@<key>`"));
}

/// 007 US2 (T018): `link` from an emphasis-line entry and `requirements` of its dependent give
/// the CLI's JSON and the same written files (the `register-precision` fixture with
/// `variants/us2.toml`).
#[test]
fn emphasis_line_entry_tools_equal_the_cli() {
    fn us2_project(linked: bool) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let kb = dir.path().join("kb");
        mcp_session::copy_dir(&common::fixture_dir("register-precision"), &kb);
        std::fs::copy(kb.join("variants/us2.toml"), kb.join("plumb.toml")).unwrap();
        if linked {
            let p = kb.join("policies/retention.md");
            let t = std::fs::read_to_string(&p).unwrap();
            std::fs::write(
                &p,
                t.replacen(
                    "type: policy\n",
                    "type: policy\nrefs:\n  requires:\n    - billing-decisions@RFC-12\n",
                    1,
                ),
            )
            .unwrap();
        }
        dir
    }
    let cases: Vec<(bool, &str, Value, Vec<&str>)> = vec![
        (
            false,
            "link",
            json!({"source": "billing-decisions@RFC-12", "ref_type": "requires", "target": "policy-retention"}),
            vec![
                "link",
                "billing-decisions@RFC-12",
                "requires",
                "policy-retention",
            ],
        ),
        (
            true,
            "requirements",
            json!({"target": "policy-retention"}),
            vec!["requirements", "policy-retention"],
        ),
    ];
    for (linked, tool, arguments, args) in cases {
        let (a, b) = (us2_project(linked), us2_project(linked));
        let (code, out) = cli(a.path(), "json", &args);
        assert_eq!(code, 0, "{tool}: {out}");
        let r = mcp_call(b.path(), tool, arguments);
        let sc = &r["structuredContent"];
        assert_eq!(sc["exit_code"], json!(code), "{tool}");
        let mut stripped = sc.clone();
        for k in ["exit_code", "guidance", "truncation"] {
            stripped.as_object_mut().unwrap().remove(k);
        }
        let want: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(stripped, want, "{tool}: structuredContent ≠ CLI JSON");
        assert_eq!(
            tree(a.path()),
            tree(b.path()),
            "{tool}: written files differ"
        );
        if tool == "requirements" {
            let direct = want["result"]["direct"].as_array().unwrap();
            assert_eq!(direct.len(), 1, "{want}");
            assert_eq!(
                direct[0]["text"],
                "*RFC-12 · accepted*\nInvoices are sent on the first working day of the month.\n\n"
            );
        } else {
            let t = std::fs::read_to_string(a.path().join("kb/services/billing/docs/decisions.md"))
                .unwrap();
            assert!(t.contains(
                "*RFC-12 · accepted* <!-- plumb:requires policy-retention -->\nInvoices"
            ));
        }
    }
}
