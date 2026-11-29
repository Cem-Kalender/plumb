//! 006 US4 (T044; spec FR-040–FR-046, US4 scenarios 1, 3, 6, 7; contracts/files.md "Review
//! file", contracts/cli.md, contracts/mcp.md): `plumb mentions --review` and `--apply` through
//! the CLI and the MCP tools. Every bad review is refused with exit 1, writes nothing and lists
//! every bad line sorted (expectations hand-written in
//! `tests/fixtures/review-apply/bad-reviews/expected.json`).

mod common;
mod mcp_session;

use std::collections::BTreeMap;
use std::path::Path;

use common::{assert_deterministic, fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

fn corpus() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    mcp_session::copy_dir(&fixture_dir("review-apply"), dir.path());
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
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

/// (line, code, rule) of every refused line.
fn refused(v: &Value) -> Vec<(u64, String, Option<String>)> {
    v["result"]["refused"]["lines"]
        .as_array()
        .unwrap_or_else(|| panic!("not refused: {v}"))
        .iter()
        .map(|l| {
            (
                l["line"].as_u64().unwrap(),
                l["code"].as_str().unwrap().to_string(),
                l["rule"].as_str().map(str::to_string),
            )
        })
        .collect()
}

fn expected() -> BTreeMap<String, Vec<(u64, String, Option<String>)>> {
    let v: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("review-apply").join("bad-reviews/expected.json"))
            .unwrap(),
    )
    .unwrap();
    v.as_object()
        .unwrap()
        .iter()
        .map(|(k, lines)| {
            let lines = lines
                .as_array()
                .unwrap()
                .iter()
                .map(|l| {
                    (
                        l[0].as_u64().unwrap(),
                        l[1].as_str().unwrap().to_string(),
                        l.get(2).and_then(Value::as_str).map(str::to_string),
                    )
                })
                .collect();
            (k.clone(), lines)
        })
        .collect()
}

/// Scenario 1: one line per key with context and a null decision, sorted by key; the review
/// file is the text output, `result.lines` the JSON one; deterministic.
#[test]
fn review_lines() {
    let dir = corpus();
    let out = assert_deterministic(&["mentions", "--review"], dir.path());
    assert_eq!(out.code, 0);
    let want =
        std::fs::read_to_string(fixture_dir("review-apply").join("expected-review.jsonl")).unwrap();
    assert_eq!(out.stdout, want);
    let j = assert_deterministic(&["--format", "json", "mentions", "--review"], dir.path());
    let v = json_of(&j);
    assert_eq!(v["command"], "mentions");
    let lines: Vec<String> = v["result"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| serde_json::to_string(l).unwrap())
        .collect();
    assert_eq!(lines, want.lines().skip(1).collect::<Vec<_>>());
    // Sorted by key, each key once; every decision null.
    let keys: Vec<(String, String, String)> = v["result"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            assert_eq!(l["decision"], Value::Null);
            (
                l["from"].as_str().unwrap().into(),
                l["to"].as_str().unwrap().into(),
                l["text"].as_str().unwrap().into(),
            )
        })
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(keys, sorted);
    // Two occurrences of one key are one line with both locations.
    assert!(want.contains("\"locations\":[{\"path\":\"policies/retention.md\",\"line\":11,\"column\":5},{\"path\":\"policies/retention.md\",\"line\":11,\"column\":61}]"));
    // Nothing from plumb's managed block in CLAUDE.md.
    assert!(!want.contains("\"text\":\"policies/backup.md\""));
    assert!(!want.contains("\"from\":\"agent-claude\",\"to\":\"def-ledger\""));
    // Narrowing as `plumb mentions`.
    let n = plumb(
        &["mentions", "--review", "policies/retention.md"],
        dir.path(),
    );
    assert_eq!(n.code, 0);
    assert_eq!(n.stdout.lines().count(), 4, "{}", n.stdout);
    assert!(
        n.stdout
            .lines()
            .skip(1)
            .all(|l| l.contains("policies-retention"))
    );
    let bad = plumb(&["mentions", "--review", "nowhere"], dir.path());
    assert_eq!(bad.code, 1, "{}", bad.stdout);
    assert!(!bad.stdout.contains("plumb_review"));
    assert_eq!(tree(dir.path()), tree(&fixture_dir("review-apply")));
}

/// `--review`, `--apply` and `--all` are exclusive; `--apply` takes no targets (exit 2).
#[test]
fn mutual_exclusion() {
    let dir = corpus();
    for args in [
        &["mentions", "--review", "--all"][..],
        &["mentions", "--apply", "review.jsonl", "--all"],
        &["mentions", "--apply", "review.jsonl", "--review"],
        &["mentions", "--apply", "review.jsonl", "policies/access.md"],
        &["mentions", "--apply", "review.jsonl", "--touched"],
    ] {
        let out = plumb(args, dir.path());
        assert_eq!(out.code, 2, "{args:?}: {}", out.stdout);
    }
    assert_eq!(tree(dir.path()), tree(&fixture_dir("review-apply")));
}

/// Scenarios 3 and 7: every bad review → exit 1, nothing written, every bad line listed once,
/// sorted, with the expected code (precedence per contracts/files.md).
#[test]
fn bad_reviews_are_refused_and_write_nothing() {
    let want = expected();
    let files: Vec<String> = std::fs::read_dir(fixture_dir("review-apply").join("bad-reviews"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".jsonl"))
        .collect();
    let mut names: Vec<&String> = want.keys().collect();
    names.sort();
    let mut have: Vec<&String> = files.iter().collect();
    have.sort();
    assert_eq!(have, names, "every bad review has an expectation");
    for name in names {
        let dir = corpus();
        let before = tree(dir.path());
        let file = format!("bad-reviews/{name}");
        let out = plumb(
            &["--format", "json", "mentions", "--apply", &file],
            dir.path(),
        );
        assert_eq!(out.code, 1, "{name}: {}", out.stdout);
        let v = json_of(&out);
        assert_eq!(refused(&v), want[name], "{name}: {}", out.stdout);
        assert_eq!(v["result"]["edits"], json!([]), "{name}");
        assert_eq!(tree(dir.path()), before, "{name}: something was written");
        // The text output lists the same lines.
        let t = plumb(&["mentions", "--apply", &file], dir.path());
        assert_eq!(t.code, 1);
        assert!(
            t.stdout
                .starts_with("plumb mentions --apply: refused, nothing written")
        );
        for (line, code, _) in &want[name] {
            assert!(
                t.stdout.contains(&format!("line {line}: {code}")),
                "{name}: {}",
                t.stdout
            );
        }
    }
}

/// Scenario 7 in detail: both accepts name the `constraint.max` finding.
#[test]
fn combined_max_names_the_finding_on_both_lines() {
    let dir = corpus();
    let out = plumb(
        &[
            "--format",
            "json",
            "mentions",
            "--apply",
            "bad-reviews/link-refused-combined.jsonl",
        ],
        dir.path(),
    );
    let v = json_of(&out);
    for l in v["result"]["refused"]["lines"].as_array().unwrap() {
        assert_eq!(l["rule"], "constraint.max");
        assert_eq!(l["path"], "policies/payments.md");
        assert_eq!(l["value"], "2");
    }
    // Each accept alone is fine.
    for line in [1, 2] {
        let d = corpus();
        let text =
            std::fs::read_to_string(d.path().join("bad-reviews/link-refused-combined.jsonl"))
                .unwrap();
        let one: Vec<&str> = text
            .lines()
            .enumerate()
            .filter(|(i, _)| *i == 0 || *i == line)
            .map(|(_, l)| l)
            .collect();
        std::fs::write(d.path().join("one.jsonl"), one.join("\n")).unwrap();
        assert_eq!(
            plumb(&["mentions", "--apply", "one.jsonl"], d.path()).code,
            0
        );
    }
}

/// Scenario 3, second half: re-applying an applied file (with rejects) counts every key as
/// already linked or dismissed and writes nothing; rejections in an existing plumb.notlinks.
#[test]
fn reapply_counts_and_writes_nothing() {
    let dir = corpus();
    assert_eq!(
        plumb(&["mentions", "--apply", "review.jsonl"], dir.path()).code,
        0
    );
    let before = tree(dir.path());
    let out = plumb(
        &["--format", "json", "mentions", "--apply", "review.jsonl"],
        dir.path(),
    );
    assert_eq!(out.code, 0);
    let r = &json_of(&out)["result"];
    assert_eq!(r["edits"], json!([]));
    assert_eq!(
        (
            &r["accepted"],
            &r["rejected"],
            &r["already_linked"],
            &r["already_dismissed"]
        ),
        (&json!(0), &json!(0), &json!(10), &json!(4))
    );
    assert_eq!(tree(dir.path()), before);
    let t = plumb(&["mentions", "--apply", "review.jsonl"], dir.path());
    assert_eq!(
        t.stdout,
        "plumb mentions --apply: nothing to change\n0 accepted, 0 rejected, 10 already linked, 4 already dismissed, 0 undecided\n"
    );
}

/// plumb.notlinks: a malformed line is an input error (exit 5) and a conflict refuses the
/// rejections (exit 1); both write nothing. A missing review file is an input error.
#[test]
fn notlinks_problems_and_unreadable_review() {
    let h = "{\"plumb_notlinks\":1}";
    let dir = corpus();
    std::fs::write(dir.path().join("plumb.notlinks"), format!("{h}\nbroken\n")).unwrap();
    let before = tree(dir.path());
    let out = plumb(
        &["--format", "json", "mentions", "--apply", "review.jsonl"],
        dir.path(),
    );
    assert_eq!(out.code, 5, "{}", out.stdout);
    assert_eq!(json_of(&out)["errors"][0]["kind"], "notlinks");
    assert_eq!(tree(dir.path()), before);

    let dir = corpus();
    let a = "{\"from\":\"policies-access#scope\",\"to\":\"def-glossary\",\"text\":\"Glossary\",\"reason\":\"one\"}";
    let b = "{\"from\":\"policies-access#scope\",\"to\":\"def-glossary\",\"text\":\"Glossary\",\"reason\":\"two\"}";
    std::fs::write(
        dir.path().join("plumb.notlinks"),
        format!("{h}\n{a}\n{b}\n"),
    )
    .unwrap();
    let before = tree(dir.path());
    let out = plumb(
        &["--format", "json", "mentions", "--apply", "review.jsonl"],
        dir.path(),
    );
    assert_eq!(out.code, 1, "{}", out.stdout);
    let codes: Vec<String> = refused(&json_of(&out))
        .into_iter()
        .map(|(_, c, _)| c)
        .collect();
    assert!(
        !codes.is_empty() && codes.iter().all(|c| c == "notlinks.conflict"),
        "{codes:?}"
    );
    assert_eq!(tree(dir.path()), before);
    // Without rejects the conflict does not matter.
    assert_eq!(
        plumb(&["mentions", "--apply", "review-partial.jsonl"], dir.path()).code,
        0
    );

    let dir = corpus();
    let out = plumb(
        &["--format", "json", "mentions", "--apply", "missing.jsonl"],
        dir.path(),
    );
    assert_eq!(out.code, 5);
    assert_eq!(json_of(&out)["errors"][0]["path"], "missing.jsonl");
}

// --- MCP (scenario 6) --------------------------------------------------------------------------

/// One `tools/call` in a fresh session on `dir` (the corpus root); the `result` object.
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

fn without_mcp_fields(sc: &Value) -> Value {
    let mut v = sc.clone();
    for k in ["exit_code", "guidance", "truncation"] {
        v.as_object_mut().unwrap().remove(k);
    }
    v
}

/// The items of a review file that the tool's input schema can carry (the key, the decision,
/// `type` and `reason` when strings).
fn items(review: &str) -> Option<Vec<Value>> {
    review
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let v: Value = serde_json::from_str(l).ok()?;
            let mut o = serde_json::Map::new();
            for k in ["from", "to", "text", "decision", "type", "reason"] {
                match v.get(k) {
                    Some(Value::String(s)) => {
                        o.insert(k.into(), json!(s));
                    }
                    None => {}
                    Some(Value::Null) if k == "type" || k == "reason" => {}
                    Some(_) => return None,
                }
            }
            for k in ["from", "to", "text", "decision"] {
                o.get(k)?;
            }
            Some(Value::Object(o))
        })
        .collect()
}

/// `mentions_apply` gives the CLI's result on the same review file (header + items), writes the
/// same files, and refuses the same lines; `mentions` with `review` gives `--review`'s lines.
#[test]
fn mcp_equals_the_cli() {
    let mut cases = vec![
        "review.jsonl".to_string(),
        "review-partial.jsonl".to_string(),
    ];
    let mut bad: Vec<String> = expected()
        .into_keys()
        .map(|k| format!("bad-reviews/{k}"))
        .collect();
    bad.sort();
    cases.extend(bad);
    let mut compared = 0;
    for case in cases {
        let text = std::fs::read_to_string(fixture_dir("review-apply").join(&case)).unwrap();
        let Some(items) = items(&text) else { continue };
        if !text.starts_with("{\"plumb_review\":1}\n") {
            continue;
        }
        compared += 1;
        let (a, b) = (corpus(), corpus());
        // The CLI on exactly the file the tool builds.
        let mut file = String::from("{\"plumb_review\":1}\n");
        for i in &items {
            file.push_str(&i.to_string());
            file.push('\n');
        }
        std::fs::write(a.path().join("built.jsonl"), &file).unwrap();
        std::fs::write(b.path().join("built.jsonl"), &file).unwrap();
        let cli = plumb(
            &["--format", "json", "mentions", "--apply", "built.jsonl"],
            a.path(),
        );
        let r = mcp_call(b.path(), "mentions_apply", json!({"decisions": items}));
        let sc = &r["structuredContent"];
        assert_eq!(sc["exit_code"], json!(cli.code), "{case}");
        assert_eq!(without_mcp_fields(sc), json_of(&cli), "{case}");
        assert_eq!(
            tree(a.path()),
            tree(b.path()),
            "{case}: written files differ"
        );
        let kind = sc["guidance"]["kind"].as_str().unwrap();
        assert_eq!(
            kind,
            if cli.code == 1 { "fix-review" } else { "none" },
            "{case}"
        );
        assert_eq!(r["isError"], json!(false), "{case}");
        // The text block is the CLI's text plus the guidance line.
        let c = corpus();
        std::fs::write(c.path().join("built.jsonl"), &file).unwrap();
        let t = plumb(&["mentions", "--apply", "built.jsonl"], c.path());
        let text = r["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with(t.stdout.trim_end()), "{case}: {text}");
    }
    assert!(compared >= 8, "{compared}");
    // `review: true` gives `--review`'s result.
    let dir = corpus();
    let cli = plumb(&["--format", "json", "mentions", "--review"], dir.path());
    let r = mcp_call(dir.path(), "mentions", json!({"review": true}));
    assert_eq!(without_mcp_fields(&r["structuredContent"]), json_of(&cli));
    assert_eq!(r["structuredContent"]["guidance"]["kind"], "link-mentions");
    let want =
        std::fs::read_to_string(fixture_dir("review-apply").join("expected-review.jsonl")).unwrap();
    assert!(
        r["content"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with(want.trim_end())
    );
    // With `limit`, the review lines are cut whole and the header stays first.
    let r = mcp_call(dir.path(), "mentions", json!({"review": true, "limit": 2}));
    assert_eq!(
        r["structuredContent"]["result"]["lines"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(r["structuredContent"]["result"]["omitted"]["lines"], 10);
    let text = r["content"][0]["text"].as_str().unwrap();
    assert_eq!(text.lines().next().unwrap(), "{\"plumb_review\":1}");
    assert_eq!(
        text.lines().filter(|l| l.starts_with("{\"from\"")).count(),
        2,
        "{text}"
    );
}

/// The input schema forbids a null or missing decision (an argument error, nothing written);
/// `review` with `all` is an argument error, as the CLI's exit 2.
#[test]
fn mcp_argument_errors() {
    let dir = corpus();
    let before = tree(dir.path());
    let key = json!({"from": "policies-payments", "to": "def-ledger", "text": "def-ledger"});
    let with = |extra: Value| {
        let mut o = key.clone();
        o.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        o
    };
    for decisions in [
        json!([with(json!({"decision": null}))]),
        json!([key.clone()]),
        json!([with(json!({"decision": "maybe"}))]),
        json!([with(
            json!({"decision": "accept", "type": "requires", "kind": "address"})
        )]),
        json!([]),
        json!("not a list"),
    ] {
        let r = mcp_call(
            dir.path(),
            "mentions_apply",
            json!({"decisions": decisions}),
        );
        assert_eq!(r["isError"], json!(true), "{decisions}");
        assert_eq!(r["structuredContent"]["exit_code"], 2, "{decisions}");
    }
    let r = mcp_call(dir.path(), "mentions", json!({"review": true, "all": true}));
    assert_eq!(r["isError"], json!(true));
    assert_eq!(r["structuredContent"]["exit_code"], 2);
    assert_eq!(tree(dir.path()), before);
}

/// FR-035: a line naming an undefined citation of a numbering with `undefined = "finding"` is
/// `review.strict-numbering`, also for an accept (which would also be `review.accept-undefined`)
/// and before `review.unknown-key`. (`review.accept-undefined` is tested with US5's citations
/// in `onboarding_numbering.rs`, `review_and_apply_of_citations`.)
#[test]
fn strict_numbering_lines_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    mcp_session::copy_dir(&fixture_dir("numbering"), dir.path());
    let before = tree(dir.path());
    let lines = [
        "{\"plumb_review\":1}",
        "{\"from\":\"policies-any\",\"to\":\"ctl:CTL-999\",\"text\":\"CTL-999\",\"decision\":\"accept\"}",
        "{\"from\":\"policies-any\",\"to\":\"ctl:CTL-998\",\"text\":\"CTL-998\",\"decision\":\"reject\",\"reason\":\"r\"}",
        "{\"from\":\"policies-any\",\"to\":\"ctl:CTL-997\",\"text\":\"CTL-997\",\"decision\":null}",
    ];
    std::fs::write(dir.path().join("strict.jsonl"), lines.join("\n")).unwrap();
    let out = plumb(
        &["--format", "json", "mentions", "--apply", "strict.jsonl"],
        dir.path(),
    );
    assert_eq!(out.code, 1, "{}", out.stdout);
    let codes: Vec<(u64, String)> = refused(&json_of(&out))
        .into_iter()
        .map(|(l, c, _)| (l, c))
        .collect();
    assert_eq!(
        codes,
        [2, 3, 4].map(|l| (l, "review.strict-numbering".to_string()))
    );
    std::fs::remove_file(dir.path().join("strict.jsonl")).unwrap();
    assert_eq!(tree(dir.path()), before);
}
