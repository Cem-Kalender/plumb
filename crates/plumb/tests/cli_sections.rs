//! 010 T023 (spec US4, FR-040, FR-041, FR-061, SC-004; contracts/cli.md, contracts/json.md):
//! `plumb sections` through the CLI and MCP on `tests/fixtures/semantic-related/`.
//!
//! - JSON and text goldens of one document, written by hand from contracts/cli.md and the file;
//! - narrowing by ID and path; X6 `skipped`; X9 `sections.unknown` (exit 1);
//! - X10: MCP `sections` equals the CLI JSON, and cuts `segments` with `truncation` on a corpus
//!   too large for one result;
//! - SC-004: every listed `anchor_command` succeeds on a copy, and an `anchor_name_required`
//!   entry succeeds once `--anchor <name>` is added;
//! - `sections` writes nothing and changes no deterministic result.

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

fn no_signals() -> Value {
    json!({"refs_out": [], "refs_in": [], "mentions": [], "keys": [], "terms": []})
}

#[test]
fn json_golden_of_one_document() {
    let (_t, kb) = project();
    let o = plumb(&kb, true, &["sections", "policy-retention"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let seg = |lines: [u32; 2], heading: &str, cmd: &str, prose: &str| {
        json!({
            "path": "policies/retention.md", "id": "policy-retention", "type": "policy",
            "address": null, "within": "policy-retention", "level": 2,
            "heading": heading, "heading_path": [heading], "lines": lines,
            "anchor_command": cmd, "prose": prose, "signals": no_signals()
        })
    };
    let want = json!({
        "plumb_format": 1,
        "command": "sections",
        "complete": true,
        "result": {
            "segments": [
                {
                    "path": "policies/retention.md", "id": "policy-retention", "type": "policy",
                    "address": "policy-retention", "level": 0, "heading": null,
                    "heading_path": [], "lines": [1, 8],
                    "prose": "Retention rules for tape media. See cold storage guidance.",
                    "signals": no_signals()
                },
                {
                    "path": "policies/retention.md", "id": "policy-retention", "type": "policy",
                    "address": "policy-retention#retention-periods", "level": 2,
                    "heading": "Retention periods", "heading_path": ["Retention periods"],
                    "lines": [9, 13],
                    "prose": "Retention periods\nKeep every tape in cold storage seven years.",
                    "signals": no_signals()
                },
                seg([14, 17], "Offsite copies",
                    "plumb anchor -- policy-retention 'Offsite copies'",
                    "Offsite copies\nDuplicate tape sets leave site weekly; courier stores them cold."),
                seg([18, 21], "Exceptions",
                    "plumb anchor --line 18 -- policy-retention Exceptions",
                    "Exceptions\nLitigation hold pauses deletion."),
                seg([22, 25], "Exceptions",
                    "plumb anchor --line 22 -- policy-retention Exceptions",
                    "Exceptions\nRegulator request pauses deletion."),
                seg([26, 28], "Document history",
                    "plumb anchor -- policy-retention 'Document history'",
                    "Document history\nReviewed yearly by records office.")
            ],
            "skipped": []
        },
        "errors": []
    });
    assert_eq!(json_of(&o), want);
}

#[test]
fn text_golden_of_one_document() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["sections", "policies/retention.md"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let want = String::new()
        + "policies/retention.md:1  policy-retention  9 words\n"
        + "policies/retention.md:9  policy-retention#retention-periods  10 words\n"
        + "policies/retention.md:14  (policy-retention › Offsite copies)  12 words\n"
        + "policies/retention.md:18  (policy-retention › Exceptions)  5 words\n"
        + "policies/retention.md:22  (policy-retention › Exceptions)  5 words\n"
        + "policies/retention.md:26  (policy-retention › Document history)  7 words\n";
    assert_eq!(o.stdout, want);
}

/// X6 through the CLI: the file without an ID is not listed and is named as skipped.
#[test]
fn x06_skipped_file_text_and_json() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["sections", "notes/scratch.md"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        o.stdout,
        "plumb sections: no segments\nskipped: notes/scratch.md (no usable ID)\n"
    );
    let v = json_of(&plumb(&kb, true, &["sections"]));
    assert_eq!(v["result"]["skipped"], json!(["notes/scratch.md"]));
    let o = plumb(&kb, false, &["sections"]);
    assert!(
        o.stdout
            .ends_with("\nskipped: notes/scratch.md (no usable ID)\n"),
        "{}",
        o.stdout
    );
    // One line per segment, then the skipped line.
    let n = v["result"]["segments"].as_array().unwrap().len();
    assert_eq!(o.stdout.lines().count(), n + 1);
}

/// Narrowing: several arguments, IDs and paths, each document once, by (path, line).
#[test]
fn narrowing_by_ids_and_paths() {
    let (_t, kb) = project();
    let v = json_of(&plumb(
        &kb,
        true,
        &[
            "sections",
            "policies/retention.md",
            "note-quay",
            "policy-retention",
        ],
    ));
    let got: Vec<(String, u64)> = v["result"]["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["path"].as_str().unwrap().to_string(),
                s["lines"][0].as_u64().unwrap(),
            )
        })
        .collect();
    let want: Vec<(String, u64)> = [
        ("notes/quay.md", 1),
        ("notes/quay.md", 9),
        ("notes/quay.md", 14),
        ("notes/quay.md", 18),
        ("notes/quay.md", 28),
        ("policies/retention.md", 1),
        ("policies/retention.md", 9),
        ("policies/retention.md", 14),
        ("policies/retention.md", 18),
        ("policies/retention.md", 22),
        ("policies/retention.md", 26),
    ]
    .iter()
    .map(|(p, l)| (p.to_string(), *l))
    .collect();
    assert_eq!(got, want);
}

/// X9: an argument naming nothing is refused with exit 1, nothing listed.
#[test]
fn x09_unknown_argument_exits_1() {
    let (_t, kb) = project();
    let o = plumb(
        &kb,
        false,
        &["sections", "policy-retention", "nothing-here"],
    );
    assert_eq!(o.code, 1);
    assert_eq!(
        o.stdout,
        "refused: sections.unknown \"nothing-here\"\n  `nothing-here` names no document with an ID or corpus file; pass a document ID or a corpus file path\n"
    );
    let v = json_of(&plumb(&kb, true, &["sections", "nothing-here"]));
    assert_eq!(
        v["result"],
        json!({
            "segments": [],
            "skipped": [],
            "refused": {
                "rule": "sections.unknown",
                "value": "nothing-here",
                "hint": "`nothing-here` names no document with an ID or corpus file; pass a document ID or a corpus file path"
            }
        })
    );
}

/// One `tools/call` of `sections` in a fresh MCP session on the corpus `kb`.
fn mcp_sections(kb: &Path, arguments: Value) -> Value {
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "sections", "arguments": arguments}})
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

/// X10: MCP `sections` equals the CLI (JSON, exit code, text), with and without targets and
/// when refused.
#[test]
fn x10_mcp_sections_equals_the_cli() {
    let (_t, kb) = project();
    for (args, cli) in [
        (json!({}), vec!["sections"]),
        (
            json!({"targets": ["policy-retention", "notes/quay.md"]}),
            vec!["sections", "policy-retention", "notes/quay.md"],
        ),
        (
            json!({"targets": ["nothing-here"]}),
            vec!["sections", "nothing-here"],
        ),
    ] {
        let o = plumb(&kb, true, &cli);
        let r = mcp_sections(&kb, args.clone());
        let sc = &r["structuredContent"];
        assert_eq!(sc["exit_code"], json!(o.code), "{args}");
        assert_eq!(strip(sc), json_of(&o), "{args}");
        assert!(sc.get("truncation").is_none(), "{args}");
        assert_eq!(r["isError"], false, "{args}");
        let kind = sc["guidance"]["kind"].as_str().unwrap();
        assert_eq!(
            kind,
            if o.code == 1 { "fix-error" } else { "none" },
            "{args}"
        );
        // The text content is the CLI text, then the next step.
        let text = plumb(&kb, false, &cli).stdout;
        let got = r["content"][0]["text"].as_str().unwrap();
        assert!(got.starts_with(&text), "{args}: {got}");
    }
}

/// X10 with the MCP list limit: a corpus whose export exceeds one result is cut at whole
/// segments, in order, with `truncation` and the full command.
#[test]
fn x10_mcp_sections_cuts_segments_with_truncation() {
    let (_t, kb) = project();
    // 120 extra notes of about 600 characters of prose each: far above the 40,000-character cap.
    let filler = "Tidewater ledger entries describe berth fees and pilot dues. ".repeat(10);
    for i in 0..120 {
        std::fs::write(
            kb.join(format!("notes/bulk-{i:03}.md")),
            format!("---\nid: note-bulk-{i:03}\ntype: note\ntitle: Bulk {i}\n---\n\n{filler}\n"),
        )
        .unwrap();
    }
    let full = json_of(&plumb(&kb, true, &["sections"]));
    let all = full["result"]["segments"].as_array().unwrap();
    let r = mcp_sections(&kb, json!({}));
    let sc = &r["structuredContent"];
    assert_eq!(sc["exit_code"], 0);
    let kept = sc["result"]["segments"].as_array().unwrap();
    assert!(!kept.is_empty() && kept.len() < all.len());
    assert_eq!(kept[..], all[..kept.len()]);
    assert_eq!(sc["result"]["skipped"], full["result"]["skipped"]);
    assert_eq!(
        sc["result"]["omitted"]["segments"],
        json!(all.len() - kept.len())
    );
    assert_eq!(sc["truncation"]["truncated"], true);
    assert_eq!(sc["truncation"]["omitted"], json!(all.len() - kept.len()));
    assert_eq!(sc["truncation"]["full_command"], "plumb sections");
    assert!(sc.to_string().chars().count() <= 40_000);
    // With targets, the full command ends its options with `--` (US4 review), as the argv it
    // runs does, so a target is never read as an option.
    let targets: Vec<String> = (0..100).map(|i| format!("note-bulk-{i:03}")).collect();
    let r = mcp_sections(&kb, json!({ "targets": targets }));
    let sc = &r["structuredContent"];
    assert_eq!(sc["truncation"]["truncated"], true);
    assert_eq!(
        sc["truncation"]["full_command"],
        format!("plumb sections -- {}", targets.join(" "))
    );
    let r = mcp_sections(
        &kb,
        json!({"targets": ["note-bulk-000", "policy-retention"]}),
    );
    let sc = &r["structuredContent"];
    assert!(sc.get("truncation").is_none());
    assert_eq!(sc["result"]["segments"].as_array().unwrap().len(), 7);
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

/// SC-004: every `anchor_command` of the export succeeds on its own copy of the fixture and
/// gives the segment an address; an `anchor_name_required` segment succeeds once a valid
/// `--anchor <name>` is added.
#[test]
fn sc004_every_anchor_command_succeeds_on_a_copy() {
    let (_t, kb) = project();
    let v = json_of(&plumb(&kb, true, &["sections"]));
    let segments = v["result"]["segments"].as_array().unwrap().clone();
    let (mut commands, mut named) = (0, 0);
    for s in &segments {
        if !s["address"].is_null() {
            assert!(s.get("anchor_command").is_none(), "{s}");
            continue;
        }
        let words: Vec<String> = match s["anchor_command"].as_str() {
            Some(c) => {
                commands += 1;
                shell_words(c.strip_prefix("plumb ").unwrap())
            }
            None => {
                assert_eq!(s["anchor_name_required"], true, "{s}");
                named += 1;
                vec![
                    "anchor".into(),
                    "--anchor".into(),
                    "named-section".into(),
                    "--".into(),
                    s["within"].as_str().unwrap().into(),
                    s["heading"].as_str().unwrap().into(),
                ]
            }
        };
        let (_t2, kb2) = project();
        let args: Vec<&str> = words.iter().map(String::as_str).collect();
        let o = plumb(&kb2, false, &args);
        assert_eq!(o.code, 0, "{words:?}: {}{}", o.stdout, o.stderr);
        // The segment now has an address.
        let after = json_of(&plumb(
            &kb2,
            true,
            &["sections", s["path"].as_str().unwrap()],
        ));
        let again = after["result"]["segments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["lines"][0] == s["lines"][0])
            .unwrap_or_else(|| panic!("{s}"))
            .clone();
        assert!(again["address"].is_string(), "{words:?}: {again}");
    }
    // X2, X3 (twice), X5, X8 and the rest of the fixture's unanchored headings; R30's one.
    assert!(commands >= 25, "{commands}");
    assert_eq!(named, 1);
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

/// SC-003 for `sections`: it writes nothing; `validate`, `graph` and `lock --check` are
/// byte-identical before and after.
#[test]
fn sections_changes_no_deterministic_result() {
    let (_t, kb) = project();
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
        &["sections"][..],
        &["--format", "json", "sections"][..],
        &["sections", "note-quay"][..],
    ] {
        let o = run_cli(a, &kb, &WalkdirLister, Some(1));
        assert_eq!(o.code, 0, "{a:?}: {}", o.stderr);
    }
    assert_eq!(snapshot(&kb), files, "sections wrote a file");
    assert_eq!(outputs(&kb), before);
}
