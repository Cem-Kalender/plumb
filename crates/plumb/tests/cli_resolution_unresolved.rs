//! 008 T012 (US2; spec FR-010–FR-014, US2 acceptance scenarios, US1 acceptance scenario 6;
//! contracts/cli.md "US2: unresolved paths", "US1 and US2: `status` and post-edit hook",
//! "Findings", "Guide text"): unresolved paths through the CLI, the MCP tool and the post-edit
//! hook on the synthetic fixture `tests/fixtures/resolution-paths/` (its `README.md` locates the
//! U rows). Expectations are written by hand from the spec and the contracts.

mod common;
mod mcp_session;

use std::path::Path;

use common::{assert_deterministic, fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::Env;
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const M: &str = "docs/missing.md";
const F: &str = "services/billing/docs/guide/invoicing.md";
const B: &str = "services/billing/CLAUDE.md";

/// A copy of the fixture; with `strict`, its schema is `variants/strict.toml`.
fn corpus(strict: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    mcp_session::copy_dir(&fixture_dir("resolution-paths"), dir.path());
    if strict {
        std::fs::copy(
            dir.path().join("variants/strict.toml"),
            dir.path().join("plumb.toml"),
        )
        .unwrap();
    }
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

/// The unresolved paths of a `mentions` result as `path:line:column text source status hint`.
fn unresolved(v: &Value) -> Vec<String> {
    v["result"]["unresolved_paths"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    format!(
                        "{}:{}:{} {} {} {} {}",
                        x["path"].as_str().unwrap(),
                        x["line"],
                        x["column"],
                        x["text"].as_str().unwrap(),
                        x["source"].as_str().unwrap(),
                        x["status"].as_str().unwrap(),
                        x["hint"].as_str().unwrap_or("-")
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The open unresolved paths of the fixture, sorted (rows U1, U5, U6, U10, U9 twice, U8).
fn all_open() -> Vec<String> {
    [
        "docs/missing.md:11:18 docs/retired.md doc-missing#retired open -",
        "docs/missing.md:15:17 Docs/Decisions.md doc-missing#retired open docs/decisions.md",
        "docs/missing.md:16:13 100%25.md doc-missing#retired open -",
        "docs/missing.md:19:12 docs/retired.md doc-missing#retired open -",
        "docs/missing.md:24:8 docs/retired.md doc-missing#twice open -",
        "docs/missing.md:24:32 docs/retired.md doc-missing#twice open -",
        "services/billing/docs/guide/invoicing.md:44:29 ./docs/policies.md doc-billing-invoicing#missing open docs/policies.md",
    ]
    .map(String::from)
    .to_vec()
}

/// Scenarios 1 and 2: `mentions` lists exactly the planted dangling paths (none of the paths
/// to excluded, non-corpus or out-of-root files), in every listing mode, with the not-a-link
/// command; the text output has one line each.
#[test]
fn mentions_lists_unresolved_paths() {
    let dir = fixture_dir("resolution-paths");
    for args in [
        &["--format", "json", "mentions"][..],
        &["--format", "json", "mentions", "--all"][..],
    ] {
        let v = json_of(&assert_deterministic(args, &dir));
        assert_eq!(unresolved(&v), all_open(), "{args:?}");
        assert_eq!(v["result"]["counts"]["unresolved_paths"], 7);
        assert!(v["result"]["counts"].get("unresolved_dismissed").is_none());
    }
    let v = json_of(&plumb(&["--format", "json", "mentions"], &dir));
    assert_eq!(
        v["result"]["unresolved_paths"][1],
        json!({"path": M, "line": 15, "column": 17, "source": "doc-missing#retired",
               "text": "Docs/Decisions.md", "status": "open", "hint": "docs/decisions.md",
               "notlink_command": "plumb notlink doc-missing#retired path: --text Docs/Decisions.md --reason '<why>'"})
    );
    let out = plumb(&["mentions"], &dir);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let lines: Vec<&str> = out
        .stdout
        .lines()
        .filter(|l| l.starts_with("Unresolved path"))
        .collect();
    assert_eq!(
        lines,
        [
            "Unresolved path docs/missing.md:11:18 docs/retired.md (doc-missing#retired)",
            "Unresolved path docs/missing.md:15:17 Docs/Decisions.md (doc-missing#retired); closest: docs/decisions.md",
            "Unresolved path docs/missing.md:16:13 100%25.md (doc-missing#retired)",
            "Unresolved path docs/missing.md:19:12 docs/retired.md (doc-missing#retired)",
            "Unresolved path docs/missing.md:24:8 docs/retired.md (doc-missing#twice)",
            "Unresolved path docs/missing.md:24:32 docs/retired.md (doc-missing#twice)",
            "Unresolved path services/billing/docs/guide/invoicing.md:44:29 ./docs/policies.md (doc-billing-invoicing#missing); closest: docs/policies.md",
        ]
    );
}

/// FR-012: narrowing by mentioning item; counts follow the scope; an empty list is omitted.
#[test]
fn narrowing_by_mentioning_item() {
    let dir = fixture_dir("resolution-paths");
    let narrowed = |targets: &[&str]| {
        let mut args = vec!["--format", "json", "mentions"];
        args.extend_from_slice(targets);
        json_of(&plumb(&args, &dir))
    };
    let v = narrowed(&["doc-missing#twice"]);
    assert_eq!(unresolved(&v), all_open()[4..6].to_vec());
    assert_eq!(v["result"]["counts"]["unresolved_paths"], 2);
    let v = narrowed(&[F]);
    assert_eq!(unresolved(&v), all_open()[6..].to_vec());
    // `doc-policies` is the hint of U8, not its mentioning item.
    let v = narrowed(&["doc-policies"]);
    assert!(v["result"].get("unresolved_paths").is_none(), "{v}");
    assert!(v["result"]["counts"].get("unresolved_paths").is_none());
}

/// FR-012: `impact` and `requirements` mention lists never include unresolved paths.
#[test]
fn never_in_impact_or_requirements() {
    let dir = fixture_dir("resolution-paths");
    for args in [
        &["--format", "json", "requirements", "doc-missing"][..],
        &["--format", "json", "impact", "doc-missing"][..],
        &["--format", "json", "impact", "doc-policies"][..],
    ] {
        let out = plumb(args, &dir);
        assert!(!out.stdout.contains("docs/retired.md"), "{args:?}");
        assert!(!out.stdout.contains("unresolved"), "{args:?}");
        assert!(!out.stdout.contains("./docs/policies.md"), "{args:?}");
    }
}

/// The MCP `mentions` tool gives the CLI's result, unresolved paths included.
#[test]
fn mcp_mentions_equals_the_cli() {
    let dir = corpus(false);
    for (args, arguments) in [
        (vec!["--format", "json", "mentions"], json!({})),
        (
            vec!["--format", "json", "mentions", "--all"],
            json!({"all": true}),
        ),
        (
            vec!["--format", "json", "mentions", "doc-missing"],
            json!({"targets": ["doc-missing"]}),
        ),
    ] {
        let cli = json_of(&plumb(&args, dir.path()));
        let r = mcp_call(dir.path(), "mentions", arguments);
        let mut sc = r["structuredContent"].clone();
        // The guidance names the unresolved paths and how to resolve them.
        assert!(
            sc["guidance"]
                .to_string()
                .contains("For each unresolved path"),
            "{}",
            sc["guidance"]
        );
        for k in ["exit_code", "guidance", "truncation"] {
            sc.as_object_mut().unwrap().remove(k);
        }
        assert_eq!(sc, cli, "{args:?}");
        assert!(unresolved(&sc).len() >= 6);
        let text = r["content"][0]["text"].as_str().unwrap();
        // 012: over the 9,000-character MCP text cap (the `another reading names …` lines of
        // FR-030 push the unnarrowed lists past it), the advisory mention entries are dropped
        // first: every unresolved path stays in the text, and so do the counts line and the
        // `not-a-candidate` marker lines.
        for u in unresolved(&sc) {
            let at: Vec<&str> = u.split(' ').take(2).collect();
            assert!(
                text.contains(&format!("Unresolved path {} {}", at[0], at[1])),
                "{u}: {text}"
            );
        }
        assert!(text.contains(" unlinked mention"), "{text}");
        assert!(
            text.contains("Marker <!-- plumb:mention doc-policies --> at docs/missing.md:19"),
            "{text}"
        );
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

/// Scenario 3, FR-013: the listed not-a-link command dismisses every occurrence with its key
/// (U9: one record, two occurrences); repeating it is `notlink.already-dismissed`; a key with
/// no unresolved path is `notlink.no-mention`; `--prune` keeps the record in use.
#[test]
fn notlink_path_dismisses_every_occurrence_with_the_key() {
    let dir = corpus(false);
    let add = |text: &str| {
        json_of(&plumb(
            &[
                "--format",
                "json",
                "notlink",
                "--text",
                text,
                "--reason",
                "the log was retired on purpose",
                "--",
                "doc-missing#twice",
                "path:",
            ],
            dir.path(),
        ))
    };
    let v = add("docs/retired.md");
    assert!(v["result"]["refused"].is_null(), "{v}");
    assert_eq!(
        v["result"]["added"],
        json!([{"from": "doc-missing#twice", "to": "path:", "text": "docs/retired.md",
                "reason": "the log was retired on purpose"}])
    );
    let m = json_of(&plumb(&["--format", "json", "mentions"], dir.path()));
    let mut want = all_open();
    want.drain(4..6);
    assert_eq!(unresolved(&m), want);
    assert_eq!(m["result"]["counts"]["unresolved_dismissed"], 2);
    let m = json_of(&plumb(
        &["--format", "json", "mentions", "--all"],
        dir.path(),
    ));
    assert!(unresolved(&m).contains(
        &"docs/missing.md:24:32 docs/retired.md doc-missing#twice dismissed -".to_string()
    ));
    assert_eq!(m["result"]["unused_notlinks"], json!([]));
    let again = add("docs/retired.md");
    assert_eq!(
        again["result"]["refused"]["code"],
        "notlink.already-dismissed"
    );
    let none = add("docs/never.md");
    assert_eq!(none["result"]["refused"]["code"], "notlink.no-mention");
    let pruned = json_of(&plumb(
        &["--format", "json", "notlink", "--prune"],
        dir.path(),
    ));
    assert_eq!(pruned["result"]["pruned"], json!([]));
    // The status counts follow: 5 open left.
    let s = json_of(&plumb(&["--format", "json", "status"], dir.path()));
    assert_eq!(
        s["result"]["mentions"]["unresolved_paths"],
        json!({"touched": 5, "corpus": 5})
    );
}

/// Scenario 3, FR-013: `--review` writes one reject-only `unresolved` line per open key, and
/// `--apply` records a reject exactly as `plumb notlink`.
#[test]
fn review_lines_and_reject() {
    let dir = corpus(false);
    let out = plumb(&["mentions", "--review"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    let lines: Vec<Value> = out
        .stdout
        .lines()
        .skip(1)
        .map(|l| serde_json::from_str(l).unwrap())
        .filter(|v: &Value| v["kind"] == "unresolved")
        .collect();
    let keys: Vec<(String, String, String, usize)> = lines
        .iter()
        .map(|l| {
            assert_eq!(l["suggested_type"], Value::Null);
            assert_eq!(l["decision"], Value::Null);
            (
                l["from"].as_str().unwrap().into(),
                l["to"].as_str().unwrap().into(),
                l["text"].as_str().unwrap().into(),
                l["locations"].as_array().unwrap().len(),
            )
        })
        .collect();
    let k = |f: &str, t: &str, n: usize| (f.to_string(), "path:".to_string(), t.to_string(), n);
    assert_eq!(
        keys,
        [
            k("doc-billing-invoicing#missing", "./docs/policies.md", 1),
            k("doc-missing#retired", "100%25.md", 1),
            k("doc-missing#retired", "Docs/Decisions.md", 1),
            k("doc-missing#retired", "docs/retired.md", 2),
            k("doc-missing#twice", "docs/retired.md", 2),
        ]
    );
    let review = "{\"plumb_review\":1}\n{\"from\":\"doc-missing#twice\",\"to\":\"path:\",\"text\":\"docs/retired.md\",\"decision\":\"reject\",\"reason\":\"retired\"}\n";
    std::fs::write(dir.path().join("r.jsonl"), review).unwrap();
    let v = json_of(&plumb(
        &["--format", "json", "mentions", "--apply", "r.jsonl"],
        dir.path(),
    ));
    assert!(v["result"]["refused"].is_null(), "{v}");
    assert_eq!(v["result"]["rejected"], 1);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.notlinks")).unwrap(),
        "{\"plumb_notlinks\":1}\n{\"from\":\"doc-missing#twice\",\"to\":\"path:\",\"text\":\"docs/retired.md\",\"reason\":\"retired\"}\n"
    );
}

/// Scenario 5 (must fail): an accept of an `unresolved` line is `review.accept-unresolved`
/// and nothing is recorded; under `"finding"` `plumb notlink … path:` is
/// `notlink.strict-paths` and no record is written.
#[test]
fn accept_unresolved_and_strict_notlink_are_refused() {
    let dir = corpus(false);
    let review = "{\"plumb_review\":1}\n{\"from\":\"doc-missing#retired\",\"to\":\"path:\",\"text\":\"docs/retired.md\",\"decision\":\"accept\",\"type\":\"see-also\"}\n";
    std::fs::write(dir.path().join("r.jsonl"), review).unwrap();
    let out = plumb(
        &["--format", "json", "mentions", "--apply", "r.jsonl"],
        dir.path(),
    );
    assert_eq!(out.code, 1, "{}", out.stdout);
    let v = json_of(&out);
    assert_eq!(
        v["result"]["refused"]["lines"],
        json!([{"line": 2, "code": "review.accept-unresolved",
                "message": v["result"]["refused"]["lines"][0]["message"]}])
    );
    assert!(!dir.path().join("plumb.notlinks").exists());

    let dir = corpus(true);
    let out = plumb(
        &[
            "--format",
            "json",
            "notlink",
            "--text",
            "docs/retired.md",
            "--reason",
            "kept",
            "--",
            "doc-missing#retired",
            "path:",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"]["refused"]["code"],
        "notlink.strict-paths"
    );
    assert!(!dir.path().join("plumb.notlinks").exists());
    // MCP `notlink` likewise.
    let r = mcp_call(
        dir.path(),
        "notlink",
        json!({"from": "doc-missing#retired", "to": "path:", "text": "docs/retired.md", "reason": "kept"}),
    );
    assert_eq!(
        r["structuredContent"]["result"]["refused"]["code"],
        "notlink.strict-paths"
    );
    assert!(!dir.path().join("plumb.notlinks").exists());
}

/// Scenario 4: under `"finding"` the review writes no `unresolved` line, `--apply` refuses
/// one with `review.strict-paths` (before `review.unknown-key`), `mentions` lists the paths
/// without a not-a-link command.
#[test]
fn strict_review_and_listing() {
    let dir = corpus(true);
    let out = plumb(&["mentions", "--review"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        !out.stdout.contains("\"kind\":\"unresolved\""),
        "{}",
        out.stdout
    );
    let review = "{\"plumb_review\":1}\n{\"from\":\"doc-missing#retired\",\"to\":\"path:\",\"text\":\"docs/retired.md\",\"decision\":\"reject\",\"reason\":\"r\"}\n{\"from\":\"doc-missing#retired\",\"to\":\"path:\",\"text\":\"no/such.md\",\"decision\":\"reject\",\"reason\":\"r\"}\n";
    std::fs::write(dir.path().join("r.jsonl"), review).unwrap();
    let v = json_of(&plumb(
        &["--format", "json", "mentions", "--apply", "r.jsonl"],
        dir.path(),
    ));
    let codes: Vec<(u64, &str)> = v["result"]["refused"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (l["line"].as_u64().unwrap(), l["code"].as_str().unwrap()))
        .collect();
    assert_eq!(
        codes,
        [(2, "review.strict-paths"), (3, "review.strict-paths")]
    );
    assert!(!dir.path().join("plumb.notlinks").exists());
    let m = json_of(&plumb(&["--format", "json", "mentions"], dir.path()));
    assert_eq!(unresolved(&m), all_open());
    assert!(
        m["result"]["unresolved_paths"]
            .as_array()
            .unwrap()
            .iter()
            .all(|u| u["notlink_command"].is_null())
    );
}

/// Scenario 4 and SC-002: under `"finding"` `validate` reports exactly the unresolved paths
/// (`path.unresolved`) and the self ties (`path.ambiguous`) as errors, at the occurrence, value
/// the path as written; `lock` refuses naming them. The main schema has none of them.
#[test]
fn strict_validate_and_lock() {
    let path_findings = |v: &Value| -> Vec<String> {
        v["result"]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["rule"].as_str().unwrap().starts_with("path."))
            .map(|f| {
                format!(
                    "{} {}:{} {}",
                    f["rule"].as_str().unwrap(),
                    f["path"].as_str().unwrap(),
                    f["line"],
                    f["value"].as_str().unwrap()
                )
            })
            .collect()
    };
    let want = [
        "path.unresolved docs/missing.md:11 docs/retired.md",
        "path.unresolved docs/missing.md:15 Docs/Decisions.md",
        "path.unresolved docs/missing.md:16 100%25.md",
        "path.unresolved docs/missing.md:19 docs/retired.md",
        "path.unresolved docs/missing.md:24 docs/retired.md",
        "path.unresolved docs/missing.md:24 docs/retired.md",
        "path.ambiguous services/billing/CLAUDE.md:11 CLAUDE.md",
        "path.ambiguous services/billing/CLAUDE.md:13 CLAUDE.md",
        "path.ambiguous services/billing/docs/guide/invoicing.md:16 docs/guide/invoicing.md",
        "path.unresolved services/billing/docs/guide/invoicing.md:44 ./docs/policies.md",
    ];
    let dir = corpus(true);
    let v = json_of(&plumb(&["--format", "json", "validate"], dir.path()));
    assert_eq!(path_findings(&v), want);
    let f = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule"] == "path.ambiguous")
        .unwrap();
    assert_eq!(
        f["message"],
        "`CLAUDE.md` names this file first and another file further out: CLAUDE.md"
    );
    let lock = plumb(&["--format", "json", "lock"], dir.path());
    assert_ne!(lock.code, 0);
    let l = json_of(&lock);
    let refused = json!({"result": {"findings": l["result"]["refused_by"]["findings"]}});
    assert_eq!(path_findings(&refused), want);
    assert!(!dir.path().join("plumb.lock").exists());
    let v = json_of(&plumb(
        &["--format", "json", "validate"],
        &fixture_dir("resolution-paths"),
    ));
    assert!(path_findings(&v).is_empty());
}

/// US1 acceptance scenario 6 (must fail): a sub-project `CLAUDE.md` naming `CLAUDE.md` (a self
/// tie) under `"finding"`: `plumb lock` is refused with exactly `path.ambiguous` at the
/// occurrence and writes nothing; the same corpus locks under the default schema (the
/// ambiguity is never silently resolved to either file).
#[test]
fn us1_scenario_6_self_tie_refuses_lock_under_finding() {
    let make = |schema: &str| {
        let dir = tempfile::tempdir().unwrap();
        let src = fixture_dir("resolution-paths");
        std::fs::copy(src.join(schema), dir.path().join("plumb.toml")).unwrap();
        std::fs::copy(src.join("CLAUDE.md"), dir.path().join("CLAUDE.md")).unwrap();
        std::fs::create_dir_all(dir.path().join("services/billing")).unwrap();
        std::fs::write(
            dir.path().join(B),
            "---\nid: agent-billing\ntype: instructions\ntitle: Billing service instructions\n---\n# Billing service instructions\n\nRead `CLAUDE.md` before every change.\n",
        )
        .unwrap();
        dir
    };
    let dir = make("variants/strict.toml");
    let out = plumb(&["--format", "json", "lock"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    let v = json_of(&out);
    let findings: Vec<(String, String, u64, String)> = v["result"]["refused_by"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["rule"].as_str().unwrap().into(),
                f["path"].as_str().unwrap().into(),
                f["line"].as_u64().unwrap(),
                f["value"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        findings,
        [("path.ambiguous".into(), B.into(), 8, "CLAUDE.md".into())]
    );
    assert!(!dir.path().join("plumb.lock").exists());
    // The default schema: advisory, the corpus locks, and the path stays listed as ambiguous.
    let dir = make("plumb.toml");
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    let m = json_of(&plumb(&["--format", "json", "mentions"], dir.path()));
    assert_eq!(m["result"]["ambiguous_paths"][0]["path"], B);
    assert!(m["result"]["entries"].as_array().unwrap().is_empty());
}

/// FR-005, FR-046 (final review): an ambiguous path alone (no unlinked mention, undefined
/// citation or unresolved path) still selects the `link-mentions` guidance of the MCP
/// `mentions` tool, which says how to resolve it and never points at `review: true` (ambiguous
/// paths are no review lines).
#[test]
fn mcp_guidance_for_ambiguous_paths_only() {
    let dir = tempfile::tempdir().unwrap();
    let src = fixture_dir("resolution-paths");
    std::fs::copy(src.join("plumb.toml"), dir.path().join("plumb.toml")).unwrap();
    std::fs::copy(src.join("CLAUDE.md"), dir.path().join("CLAUDE.md")).unwrap();
    std::fs::create_dir_all(dir.path().join("services/billing")).unwrap();
    std::fs::write(
        dir.path().join(B),
        "---\nid: agent-billing\ntype: instructions\ntitle: Billing service instructions\n---\n# Billing service instructions\n\nRead `CLAUDE.md` before every change.\n",
    )
    .unwrap();
    let r = mcp_call(dir.path(), "mentions", json!({}));
    let sc = &r["structuredContent"];
    assert_eq!(sc["result"]["counts"]["ambiguous_paths"], 1, "{sc}");
    assert_eq!(sc["result"]["counts"]["unlinked"], 0, "{sc}");
    // Zero counts of unresolved paths are omitted.
    assert_eq!(
        sc["result"]["counts"]["unresolved_paths"]
            .as_u64()
            .unwrap_or(0),
        0,
        "{sc}"
    );
    assert_eq!(
        sc["guidance"]["kind"], "link-mentions",
        "{}",
        sc["guidance"]
    );
    let message = sc["guidance"]["message"].as_str().unwrap();
    assert!(message.starts_with("For each ambiguous path"), "{message}");
    assert!(
        message.contains("`/`") && message.contains("`./`"),
        "{message}"
    );
    assert!(!message.contains("review: true"), "{message}");
}

/// contracts/cli.md: `status` counts open unresolved paths (touched and corpus) next to the
/// ambiguous ones, in its `Paths:` line; never the next step (checked on a locked copy, where
/// nothing else is left to do).
#[test]
fn status_counts_unresolved_paths() {
    let dir = fixture_dir("resolution-paths");
    let v = json_of(&plumb(&["--format", "json", "status"], &dir));
    assert_eq!(
        v["result"]["mentions"]["unresolved_paths"],
        json!({"touched": 7, "corpus": 7})
    );
    let out = plumb(&["status"], &dir);
    let lines: Vec<&str> = out
        .stdout
        .lines()
        .filter(|l| l.starts_with("Paths:"))
        .collect();
    assert_eq!(
        lines,
        ["Paths: 7 unresolved and 3 ambiguous in touched files, 7 and 3 in the corpus"]
    );
    // A locked copy without the ID-less file (whose finding blocks the lock): nothing is
    // touched; the unresolved paths count in the corpus only and are never the next step.
    // U11 names that file, so with it gone U11 is unresolved too (8).
    let copy = corpus(false);
    std::fs::remove_file(copy.path().join("services/billing/docs/notes.md")).unwrap();
    assert_eq!(plumb(&["lock"], copy.path()).code, 0);
    let v = json_of(&plumb(&["--format", "json", "status"], copy.path()));
    assert_eq!(
        v["result"]["mentions"]["unresolved_paths"],
        json!({"touched": 0, "corpus": 8})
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

/// The post-edit hook lists the open unresolved paths of the edited file only, before its
/// ambiguous paths.
#[test]
fn post_edit_hook_lists_the_edited_files_unresolved_paths() {
    let dir = corpus(false);
    let entries = |ctx: &str| -> Vec<String> {
        ctx.lines()
            .filter(|l| l.starts_with("- ") && l.contains(" unresolved path "))
            .map(str::to_string)
            .collect()
    };
    let ctx = post_edit(dir.path(), F);
    assert_eq!(
        entries(&ctx),
        [
            "- services/billing/docs/guide/invoicing.md:44 unresolved path ./docs/policies.md (doc-billing-invoicing#missing); closest: docs/policies.md"
        ]
    );
    assert!(
        ctx.contains("  or not a link: plumb notlink doc-billing-invoicing#missing path: --text ./docs/policies.md --reason '<why>'"),
        "{ctx}"
    );
    let unresolved_at = ctx.find("Paths that name no file").unwrap();
    let ambiguous_at = ctx.find("Paths that name this file first").unwrap();
    assert!(unresolved_at < ambiguous_at, "{ctx}");
    assert_eq!(entries(&post_edit(dir.path(), M)).len(), 6);
    // `docs/policies.md` is U8's hint, not its file.
    let ctx = post_edit(dir.path(), "docs/policies.md");
    assert!(
        entries(&ctx).is_empty() && !ctx.contains("Paths that name no file"),
        "{ctx}"
    );
}

/// FR-014, contracts/cli.md "Guide text": `## File paths` only under `"finding"`, directly
/// after "Unlinked mentions" and before "Paths in sub-projects", for the CLI and the MCP guide;
/// the default schema's guide is unchanged by US2.
#[test]
fn guide_file_paths_section() {
    use plumb_core::guide::{Access, CorpusRoot, generate_for};
    let read = |rel: &str| {
        plumb_core::schema::parse_schema(
            &std::fs::read_to_string(fixture_dir("resolution-paths").join(rel)).unwrap(),
        )
        .unwrap()
    };
    // 012 FR-034: the section adds how other candidates are shown and how a marker selects.
    let text = "## File paths\n\nA file path that names no file of the knowledge base (`path.unresolved`), or that names this file itself first and another file further out (`path.ambiguous`), is a validation error. Correct the path, write it from the root with `/` or relative to the file with `./`, or name the meant document with a mention marker in the same block: `<!-- plumb:mention <id> -->`. A path mention lists the other files its readings name (`other_candidates`); a mention marker in the same block naming one of them, or any file whose path ends with the written path, selects it (this also resolves an unresolved path).\n\n";
    for access in [Access::Cli, Access::Mcp] {
        let strict = generate_for(
            &read("variants/strict.toml"),
            &CorpusRoot::default_location(),
            access,
        );
        let at = strict.find(text).expect("the File paths section");
        let unlinked = strict.find("## Unlinked mentions").unwrap();
        let next = strict[unlinked + 1..].find("\n## ").unwrap() + unlinked + 2;
        assert_eq!(next, at, "directly after Unlinked mentions");
        assert!(at < strict.find("## Paths in sub-projects").unwrap());
        let plain = generate_for(&read("plumb.toml"), &CorpusRoot::default_location(), access);
        assert!(!plain.contains("## File paths"));
        assert_eq!(strict.replacen(text, "", 1), plain);
    }
    // Through the CLI: `plumb guide` writes the section.
    let dir = corpus(true);
    assert_eq!(plumb(&["guide"], dir.path()).code, 0);
    let skill = std::fs::read_to_string(dir.path().join(".claude/skills/plumb/SKILL.md")).unwrap();
    assert!(skill.contains(text));
}

/// T013 (FR-010): the corpus patterns agree with discovery on every pre-008 fixture: a file
/// below a fixture root is loaded exactly when it lies in the corpus domain.
#[test]
fn corpus_patterns_agree_with_discovery() {
    fn roots(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        if dir.join("plumb.toml").is_file() {
            out.push(dir.to_path_buf());
        }
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                roots(&p, out);
            }
        }
    }
    let mut all = Vec::new();
    roots(&fixture_dir(""), &mut all);
    all.sort();
    let mut checked = 0;
    for root in all {
        if root.to_string_lossy().contains("resolution-") {
            continue;
        }
        let Ok(corpus) = plumb::fs::load_corpus_files(&root, &WalkdirLister) else {
            continue;
        };
        let patterns = plumb_core::scope::CorpusPatterns::compile(&corpus.schema.corpus).unwrap();
        for e in walkdir::WalkDir::new(&root) {
            let e = e.unwrap();
            if !e.file_type().is_file() {
                continue;
            }
            let rel: Vec<String> = e
                .path()
                .strip_prefix(&root)
                .unwrap()
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            let rel = rel.join("/");
            let loaded = corpus.files().keys().any(|p| p.as_str() == rel);
            assert_eq!(loaded, patterns.contains(&rel), "{}: {rel}", root.display());
        }
        checked += 1;
    }
    assert!(checked > 50, "{checked} fixtures");
}

/// FR-014: under `"finding"` the `mentions` text footer names unresolved and ambiguous paths as
/// validation errors; under the default schema it keeps the advisory sentence unchanged.
#[test]
fn mentions_footer_names_strict_paths() {
    const ADVISORY: &str = "Mentions are advisory: they never fail validate, check, lock or CI.";
    let out = plumb(&["mentions"], &fixture_dir("resolution-paths"));
    // 012 FR-033 (contracts/cli.md): the `not-a-candidate` marker lines (P17, U10) follow the
    // counts line, so the footer is the counts line, no longer the last line.
    let last = out
        .stdout
        .lines()
        .find(|l| l.contains("Mentions are advisory"))
        .unwrap()
        .to_string();
    assert!(last.ends_with(ADVISORY), "{last}");
    let dir = corpus(true);
    let out = plumb(&["mentions"], dir.path());
    let summary = out
        .stdout
        .lines()
        .find(|l| l.contains("Mentions are advisory"))
        .unwrap();
    assert!(!summary.ends_with(ADVISORY), "{summary}");
    assert!(
        summary.ends_with("Mentions are advisory: they never fail validate, check, lock or CI, except unresolved and ambiguous paths, which are validation errors under this schema (`unresolved_paths = \"finding\"`: `path.unresolved`, `path.ambiguous`)."),
        "{summary}"
    );
}
