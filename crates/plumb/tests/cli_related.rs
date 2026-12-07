//! 010 T016, T036 (spec US3, FR-030–FR-037, FR-061; contracts/cli.md, contracts/json.md):
//! `plumb related` through the CLI and MCP on `tests/fixtures/semantic-related/`.
//!
//! - text goldens of two subjects and of `--all`, JSON golden of one subject, written by hand
//!   from contracts/cli.md and the fixture (scores are Σ 1/(60 + rank): 1/61 = 0.016393,
//!   1/62 = 0.016129, 1/63 = 0.015873, 1/64 = 0.015625, 2/61 = 0.032787,
//!   1/61 + 1/62 = 0.032522);
//! - `--limit` and `omitted`; `related.no-subject` (exit 1); row R28 `related.usage` (exit 2);
//! - MCP `related` equals the CLI JSON (`all: true` too, with `truncation` on `pairs`);
//! - `validate`, `graph` and `lock --check` are byte-identical before and after, and with or
//!   without the `related` records of `plumb.notlinks` (US3 scenario 5); `related` writes
//!   nothing.

mod common;
mod mcp_session;

use std::path::{Path, PathBuf};

use common::{fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

/// A temporary directory with the fixture at `kb/`.
fn project() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let kb = tmp.path().join("kb");
    mcp_session::copy_dir(&fixture_dir("semantic-related"), &kb);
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
    serde_json::from_str(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}", o.stdout))
}

const LINK: &str = "link:    plumb link <source> <reference type> <target>\n";

#[test]
fn text_golden_of_a_document_subject() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["related", "proc-archive"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let want = String::new()
        + "1  0.016393  notes/brief.md  (unanchored \"Pallet\" in note-brief, line 9)\n"
        + "   anchor: plumb anchor -- note-brief Pallet\n"
        + "   lexical #1: quarterly, barcode\n"
        + "2  0.016129  policies/retention.md  policy-retention#retention-periods\n"
        + "   lexical #2: every, storage, cold, tape\n"
        + "3  0.015873  policies/retention.md  policy-retention\n"
        + "   lexical #3: storage, cold, tape\n"
        + "4  0.015625  policies/retention.md  (unanchored \"Offsite copies\" in policy-retention, line 14)\n"
        + "   anchor: plumb anchor -- policy-retention 'Offsite copies'\n"
        + "   lexical #4: cold, tape\n"
        + "excluded: 2 linked, 1 not related   omitted: 0\n"
        + LINK
        + "reject:  plumb notlink proc-archive <candidate> --related --reason <why>\n";
    assert_eq!(o.stdout, want);
}

#[test]
fn text_golden_of_a_subject_with_several_families() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["related", "notes/invoices.md"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let want = String::new()
        + "1  0.032787  notes/dunning.md  note-dunning\n"
        + "   lexical #1: a, fee, late   vocabulary #1: E4\n"
        + "2  0.032522  policies/exceptions.md  policy-exceptions\n"
        + "   mention #1: key \"E4\" at notes/invoices.md:7   vocabulary #2: E4\n"
        + "3  0.016129  rules/payment-terms.md  rule-payment-terms\n"
        + "   mention #2: address \"rule-payment-terms\" at notes/invoices.md:7\n"
        + "excluded: 0 linked, 0 not related   omitted: 0\n"
        + LINK
        + "reject:  plumb notlink note-invoices <candidate> --related --reason <why>\n";
    assert_eq!(o.stdout, want);
}

#[test]
fn json_golden_of_an_unanchored_entry() {
    let (_t, kb) = project();
    let o = plumb(&kb, true, &["related", "note-hold"]);
    assert_eq!(o.code, 0);
    let mut v = json_of(&o);
    // The family's own score is BM25 (checked for format here, by value in the library tests).
    let score = v["result"]["entries"][0]["families"]["lexical"]["score"]
        .as_str()
        .unwrap()
        .to_string();
    let (int, frac) = score.split_once('.').unwrap();
    assert!(!int.is_empty() && frac.len() == 6, "{score}");
    v["result"]["entries"][0]["families"]["lexical"]["score"] = json!("<bm25>");
    let want = json!({
        "plumb_format": 1,
        "command": "related",
        "complete": true,
        "result": {
            "subject": {"address": "note-hold", "path": "notes/hold.md"},
            "entries": [{
                "path": "policies/retention.md",
                "id": "policy-retention",
                "type": "policy",
                "address": null,
                "within": "policy-retention",
                "level": 2,
                "heading": "Exceptions",
                "heading_path": ["Exceptions"],
                "lines": [18, 21],
                "anchor_command": "plumb anchor --line 18 -- policy-retention Exceptions",
                "score": "0.016393",
                "families": {
                    "lexical": {"score": "<bm25>", "rank": 1, "reasons": ["hold", "litigation"]}
                }
            }],
            "excluded": {"linked": 0, "notlinked": 0},
            "omitted": 0,
            "link_hint": {
                "link": "plumb link <source> <reference type> <target>",
                "notlink": "plumb notlink note-hold <candidate> --related --reason <why>"
            }
        },
        "errors": []
    });
    assert_eq!(v, want);
}

#[test]
fn limit_cuts_and_counts_omitted() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["related", "proc-archive", "--limit", "1"]);
    assert_eq!(o.code, 0);
    assert!(
        o.stdout.starts_with("1  0.016393  notes/brief.md"),
        "{}",
        o.stdout
    );
    assert!(!o.stdout.contains("\n2  "), "{}", o.stdout);
    assert!(
        o.stdout
            .contains("excluded: 2 linked, 1 not related   omitted: 3\n")
    );
    let v = json_of(&plumb(
        &kb,
        true,
        &["related", "proc-archive", "--limit", "1"],
    ));
    assert_eq!(v["result"]["entries"].as_array().unwrap().len(), 1);
    assert_eq!(v["result"]["omitted"], 3);
    // `--limit 0` is a usage error.
    assert_eq!(
        plumb(&kb, false, &["related", "proc-archive", "--limit", "0"]).code,
        2
    );
}

#[test]
fn no_subject_is_refused_with_exit_1() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["related", "proc-archiv"]);
    assert_eq!(o.code, 1);
    assert_eq!(
        o.stdout,
        "refused: related.no-subject \"proc-archiv\"\n  `proc-archiv` names no document or section with a usable ID; did you mean `proc-archive`? Pass a document ID, a section address `<id>#<anchor>` or a corpus file path\n"
    );
    // R24: a file without a usable ID is no subject, exit 1.
    let o = plumb(&kb, true, &["related", "notes/scratch.md"]);
    assert_eq!(o.code, 1);
    let v = json_of(&o);
    assert_eq!(v["result"]["refused"]["rule"], "related.no-subject");
    assert_eq!(v["result"]["refused"]["value"], "notes/scratch.md");
    assert_eq!(v["result"]["entries"], json!([]));
    assert!(v["result"].get("subject").is_none());
}

#[test]
fn r28_subject_with_all_or_neither_is_a_usage_error() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["related", "proc-archive", "--all"]);
    assert_eq!((o.code, o.stdout.as_str()), (2, ""));
    assert_eq!(o.stderr, "plumb: --all takes no subject\n");
    let o = plumb(&kb, false, &["related"]);
    assert_eq!((o.code, o.stdout.as_str()), (2, ""));
    assert_eq!(o.stderr, "plumb: related needs a subject or --all\n");
    for args in [json!({"subject": "proc-archive", "all": true}), json!({})] {
        let r = mcp_related(&kb, args.clone());
        let sc = &r["structuredContent"];
        assert_eq!(sc["exit_code"], 2, "{args}");
        assert_eq!(r["isError"], true);
        assert_eq!(sc["result"], Value::Null);
        assert_eq!(sc["errors"][0]["kind"], "usage");
    }
}

#[test]
fn all_text_golden() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["related", "--all", "--limit", "3"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    // 1 and 2: equal scores (2/61); the lower ends `notes/dunning.md` (line 1) in both, then the
    // higher ends `notes/invoices.md` < `policies/exceptions.md`.
    let want = String::new()
        + "1  0.032787  notes/dunning.md (note-dunning) → notes/invoices.md  note-invoices\n"
        + "   lexical #1: a, fee, late   vocabulary #1: E4\n"
        + "2  0.032787  policies/exceptions.md (policy-exceptions) → notes/dunning.md  note-dunning\n"
        + "   mention #1: key \"E4\" at notes/dunning.md:7   vocabulary #1: E4\n"
        + "3  0.032522  notes/invoices.md (note-invoices) → policies/exceptions.md  policy-exceptions\n"
        + "   mention #1: key \"E4\" at notes/invoices.md:7   vocabulary #2: E4\n"
        + "excluded: 4 linked, 2 not related   omitted: 18\n"
        + LINK
        + "reject:  plumb notlink <subject> <candidate> --related --reason <why>\n";
    assert_eq!(o.stdout, want);
}

#[test]
fn all_json_shape_and_default_limit() {
    let (_t, kb) = project();
    let v = json_of(&plumb(&kb, true, &["related", "--all"]));
    let r = &v["result"];
    assert_eq!(r["all"], true);
    // 21 pairs (expected/related-all.json).
    assert_eq!(r["pairs"].as_array().unwrap().len(), 21);
    assert_eq!(r["omitted"], 0);
    assert!(r.get("subject").is_none() && r.get("entries").is_none());
    assert_eq!(
        r["pairs"][0]["subject"],
        json!({"path": "notes/dunning.md", "id": "note-dunning", "type": "note",
               "address": "note-dunning", "lines": [1, 11]})
    );
    assert_eq!(r["pairs"][0]["candidate"]["address"], "note-invoices");
    assert_eq!(r["pairs"][0]["score"], "0.032787");
    assert_eq!(
        r["link_hint"]["notlink"],
        "plumb notlink <subject> <candidate> --related --reason <why>"
    );
    // The default limit is 50: a generated corpus of 300 files has more pairs.
    let g = common::generated_corpus(7, 300);
    let v = json_of(&run_cli(
        &["--format", "json", "related", "--all"],
        g.path(),
        &WalkdirLister,
        Some(1),
    ));
    let pairs = v["result"]["pairs"].as_array().unwrap().len();
    let omitted = v["result"]["omitted"].as_u64().unwrap();
    assert_eq!(pairs, 50, "{omitted} omitted");
    assert!(omitted > 0);
    let v = json_of(&run_cli(
        &["--format", "json", "related", "--all", "--limit", "1000000"],
        g.path(),
        &WalkdirLister,
        Some(1),
    ));
    assert_eq!(
        v["result"]["pairs"].as_array().unwrap().len() as u64,
        50 + omitted
    );
}

/// One `tools/call` of `related` in a fresh MCP session on the corpus `kb`.
fn mcp_related(kb: &Path, arguments: Value) -> Value {
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "related", "arguments": arguments}})
        .to_string(),
    )];
    let s = serve(
        &["--root", "kb"],
        kb.parent().unwrap(),
        steps,
        None,
        &WalkdirLister,
    );
    assert_eq!(s.code, 0, "{}", s.stderr);
    let v: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    v["result"].clone()
}

fn strip(sc: &Value) -> Value {
    let mut v = sc.clone();
    for k in ["exit_code", "guidance", "truncation"] {
        v.as_object_mut().unwrap().remove(k);
    }
    v
}

#[test]
fn mcp_related_equals_the_cli() {
    let (_t, kb) = project();
    for (args, cli) in [
        (
            json!({"subject": "proc-archive"}),
            vec!["related", "proc-archive"],
        ),
        (
            json!({"subject": "policy-retention#retention-periods"}),
            vec!["related", "policy-retention#retention-periods"],
        ),
        (
            json!({"subject": "nothing-here"}),
            vec!["related", "nothing-here"],
        ),
        (json!({"all": true}), vec!["related", "--all"]),
    ] {
        let o = plumb(&kb, true, &cli);
        let r = mcp_related(&kb, args.clone());
        let sc = &r["structuredContent"];
        assert_eq!(sc["exit_code"], json!(o.code), "{args}");
        assert_eq!(strip(sc), json_of(&o), "{args}");
        assert!(sc.get("truncation").is_none(), "{args}");
        let kind = sc["guidance"]["kind"].as_str().unwrap();
        assert_eq!(
            kind,
            if o.code == 1 { "fix-error" } else { "review" },
            "{args}"
        );
        // The text content is the CLI text, then the next step.
        let text = plumb(&kb, false, &cli).stdout;
        let got = r["content"][0]["text"].as_str().unwrap();
        assert!(got.starts_with(&text), "{args}: {got}");
    }
    // An empty list: nothing to judge.
    let r = mcp_related(&kb, json!({"subject": "note-empty"}));
    assert_eq!(r["structuredContent"]["guidance"]["kind"], "none");
}

#[test]
fn mcp_related_all_limit_truncates_pairs() {
    let (_t, kb) = project();
    let r = mcp_related(&kb, json!({"all": true, "limit": 2}));
    let sc = &r["structuredContent"];
    let full = json_of(&plumb(&kb, true, &["related", "--all"]));
    assert_eq!(
        sc["result"]["pairs"],
        json!(full["result"]["pairs"].as_array().unwrap()[..2])
    );
    assert_eq!(sc["truncation"]["truncated"], true);
    assert_eq!(sc["truncation"]["omitted"], 19);
    assert_eq!(sc["truncation"]["full_command"], "plumb related --all");
    let r = mcp_related(&kb, json!({"subject": "proc-archive", "limit": 1}));
    let sc = &r["structuredContent"];
    assert_eq!(sc["result"]["entries"].as_array().unwrap().len(), 1);
    assert_eq!(sc["truncation"]["omitted"], 3);
    assert_eq!(
        sc["truncation"]["full_command"],
        "plumb related proc-archive"
    );
}

/// Every file under `dir` with its bytes, sorted.
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// US3 scenario 5: `related` never changes `validate`, `graph` or `lock --check`, writes
/// nothing, and its `related` records change none of them either.
#[test]
fn related_changes_no_deterministic_result() {
    let (_t, kb) = project();
    // A lockable corpus: the two planted findings fixed (R21, R24 are not under test here).
    let onboarding = kb.join("checklists/onboarding.md");
    let text = std::fs::read_to_string(&onboarding).unwrap();
    let text = text.replace(
        "title: Onboarding checklist\n",
        "title: Onboarding checklist\nrefs:\n  implements:\n    - std-security\n",
    );
    std::fs::write(&onboarding, text).unwrap();
    std::fs::remove_file(kb.join("notes/scratch.md")).unwrap();
    let o = plumb(&kb, false, &["lock"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let outputs = |kb: &Path| -> Vec<(i32, String)> {
        [&["validate"][..], &["graph"][..], &["lock", "--check"][..]]
            .iter()
            .flat_map(|a| [plumb(kb, false, a), plumb(kb, true, a)])
            .map(|o| (o.code, o.stdout))
            .collect()
    };
    let before = outputs(&kb);
    let files = snapshot(&kb);
    for a in [
        &["related", "proc-archive"][..],
        &["related", "--all"][..],
        &["--format", "json", "related", "note-invoices"][..],
    ] {
        run_cli(a, &kb, &WalkdirLister, Some(1));
    }
    assert_eq!(snapshot(&kb), files, "related wrote a file");
    assert_eq!(outputs(&kb), before);
    // Without the `related` record (an empty plumb.notlinks): the same results.
    std::fs::write(kb.join("plumb.notlinks"), "{\"plumb_notlinks\":1}\n").unwrap();
    assert_eq!(outputs(&kb), before);
}

/// One `tools/call` of `notlink` in a fresh MCP session on the corpus `kb`.
fn mcp_notlink(kb: &Path, arguments: Value) -> Value {
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "notlink", "arguments": arguments}})
        .to_string(),
    )];
    let s = serve(
        &["--root", "kb"],
        kb.parent().unwrap(),
        steps,
        None,
        &WalkdirLister,
    );
    assert_eq!(s.code, 0, "{}", s.stderr);
    let v: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    v["result"].clone()
}

/// T018: MCP `notlink` with `related: true` equals `plumb notlink --related` (same result,
/// same bytes written); `text` with `related: true`, or a missing `reason`, is a bad argument.
#[test]
fn mcp_notlink_related_equals_the_cli() {
    let (_ta, kb_a) = project();
    let (_tb, kb_b) = project();
    let o = plumb(
        &kb_a,
        true,
        &[
            "notlink",
            "--related",
            "--reason",
            "different books",
            "--",
            "note-vault-log",
            "proc-vault",
        ],
    );
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let r = mcp_notlink(
        &kb_b,
        json!({"from": "note-vault-log", "to": "proc-vault", "reason": "different books", "related": true}),
    );
    let sc = &r["structuredContent"];
    assert_eq!(sc["exit_code"], 0);
    assert_eq!(strip(sc), json_of(&o));
    let read = |kb: &Path| std::fs::read(kb.join("plumb.notlinks")).unwrap();
    assert_eq!(read(&kb_a), read(&kb_b));
    // The new record excludes the pair from `related`.
    let before = json_of(&plumb(&kb_a, true, &["related", "note-vault-log"]));
    assert_eq!(before["result"]["entries"], json!([]));
    assert_eq!(
        before["result"]["excluded"],
        json!({"linked": 0, "notlinked": 1})
    );
    for args in [
        json!({"from": "note-vault-log", "to": "proc-vault", "reason": "x", "text": "y", "related": true}),
        json!({"from": "note-vault-log", "to": "proc-vault", "related": true}),
    ] {
        let r = mcp_notlink(&kb_b, args.clone());
        assert_eq!(r["structuredContent"]["exit_code"], 2, "{args}");
        assert_eq!(r["isError"], true, "{args}");
    }
}

/// R30 through the CLI: the text names `--anchor <name>` and why; the JSON has no command; the
/// command with a chosen `--anchor` succeeds on a copy and gives the section its address.
#[test]
fn r30_name_required_text_and_anchor_with_a_name_succeeds() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["related", "note-kranich"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let mut lines = o.stdout.lines();
    assert!(
        lines
            .next()
            .unwrap()
            .ends_with("  notes/archiv.md  (unanchored \"Übersicht\" in note-archiv, line 9)"),
        "{}",
        o.stdout
    );
    assert_eq!(
        lines.next().unwrap(),
        "   anchor: plumb anchor --anchor <name> -- note-archiv 'Übersicht'  (choose a name: the heading has no ASCII name)"
    );
    let v = json_of(&plumb(&kb, true, &["related", "note-kranich"]));
    assert_eq!(v["result"]["entries"][0]["anchor_command"], Value::Null);
    assert_eq!(v["result"]["entries"][0]["anchor_name_required"], true);
    // Without a name `plumb anchor` refuses; with one it succeeds.
    let o = plumb(&kb, false, &["anchor", "--", "note-archiv", "Übersicht"]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    let o = plumb(
        &kb,
        false,
        &[
            "anchor",
            "--anchor",
            "uebersicht",
            "--",
            "note-archiv",
            "Übersicht",
        ],
    );
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let v = json_of(&plumb(&kb, true, &["related", "note-kranich"]));
    assert_eq!(
        v["result"]["entries"][0]["address"],
        "note-archiv#uebersicht"
    );
}

/// SC-004 on this fixture: every listed `anchor_command` succeeds on a copy (each on its own).
#[test]
fn every_listed_anchor_command_succeeds() {
    let (_t, kb) = project();
    let all = json_of(&plumb(&kb, true, &["related", "--all", "--limit", "1000"]));
    let mut commands: Vec<String> = Vec::new();
    for sub in ["proc-archive", "note-hold", "policy-backup", "note-kranich"] {
        let v = json_of(&plumb(&kb, true, &["related", sub]));
        for e in v["result"]["entries"].as_array().unwrap() {
            if let Some(c) = e["anchor_command"].as_str() {
                commands.push(c.to_string());
            }
        }
    }
    for p in all["result"]["pairs"].as_array().unwrap() {
        if let Some(c) = p["candidate"]["anchor_command"].as_str() {
            commands.push(c.to_string());
        }
    }
    commands.sort();
    commands.dedup();
    assert!(commands.len() >= 3, "{commands:?}");
    for c in commands {
        // The printed form: `plumb anchor [--line n] -- <scope> <heading>`, words single-quoted.
        let words = shell_words(c.strip_prefix("plumb ").unwrap());
        let (_t2, kb2) = project();
        let args: Vec<&str> = words.iter().map(String::as_str).collect();
        let o = plumb(&kb2, false, &args);
        assert_eq!(o.code, 0, "{c}: {}{}", o.stdout, o.stderr);
    }
}

/// Split a command printed by plumb (plain words and single-quoted words, `'\''` inside).
fn shell_words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut any = false;
    for c in s.chars() {
        match (c, quoted) {
            ('\'', _) => {
                quoted = !quoted;
                any = true;
            }
            ('\\', false) => {}
            (' ', false) => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            (c, _) => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// R22 through the CLI: a subject with no prose and no structure: an empty list, exit 0.
#[test]
fn r22_empty_list_exits_0() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["related", "note-empty"]);
    assert_eq!(o.code, 0);
    assert_eq!(
        o.stdout,
        String::from("plumb related: no candidates for note-empty\n")
            + "excluded: 0 linked, 0 not related   omitted: 0\n"
            + LINK
            + "reject:  plumb notlink note-empty <candidate> --related --reason <why>\n"
    );
}
