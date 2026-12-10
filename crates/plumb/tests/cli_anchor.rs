//! 010 T007 (spec US1, FR-001–FR-008, SC-001): `plumb anchor` through the CLI and MCP on
//! `tests/fixtures/semantic-anchor/` (each test on its own temporary copy).
//!
//! - text and JSON outputs of rows A1, A2, A6 and A12, written by hand from contracts/cli.md
//!   and contracts/json.md; exit codes 0 (anchored or already anchored) and 1 (refused);
//! - MCP `anchor` equals the CLI JSON (and writes the same bytes);
//! - `plumb validate` after each success reports no new finding (SC-001);
//! - an anchor created by the command is renamed by `rename-id` like any other (FR-008);
//! - row A19 on disk: the inserted line ends with the file's CRLF.
//!
//! 012 T014: every success now ends with the mention report (spec FR-004, FR-006); on this
//! fixture no anchored heading is mentioned, so it is the zero count line and empty lists.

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
    mcp_session::copy_dir(&fixture_dir("semantic-anchor"), &kb);
    (tmp, kb)
}

/// `plumb [--format json] <args>` in the corpus `kb`.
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

/// The envelope of an `anchor` run with `result`.
fn envelope(result: Value) -> Value {
    json!({"plumb_format": 1, "command": "anchor", "complete": true, "result": result, "errors": []})
}

/// 012 FR-004: the `mention_changes` of an anchor nobody mentions (or an existing one).
fn no_changes() -> Value {
    json!({"added": [], "removed": [], "changed": [],
        "counts": {"added": {"unlinked": 0, "linked": 0, "marked": 0, "dismissed": 0, "other": 0},
                   "removed": 0, "changed": 0, "moved": 0}})
}

/// The validation findings of `kb` as (rule, path, value), sorted.
fn findings(kb: &Path) -> Vec<(String, String, String)> {
    let v = json_of(&plumb(kb, true, &["validate"]));
    let mut f: Vec<(String, String, String)> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["rule"].as_str().unwrap().to_string(),
                f["path"].as_str().unwrap().to_string(),
                f["value"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    f.sort();
    f
}

/// Every finding of `after` is one of `before` (SC-001: no new finding).
fn no_new_finding(before: &[(String, String, String)], after: &[(String, String, String)]) {
    let mut left = before.to_vec();
    for f in after {
        let i = left
            .iter()
            .position(|b| b == f)
            .unwrap_or_else(|| panic!("new finding {f:?}"));
        left.remove(i);
    }
}

const RETENTION: &str = "policies/retention.md";

fn read(kb: &Path, rel: &str) -> Vec<u8> {
    std::fs::read(kb.join(rel)).unwrap()
}

#[test]
fn a01_text_and_json() {
    let (_t, kb) = project();
    let before = findings(&kb);
    let o = plumb(
        &kb,
        false,
        &["anchor", "policy-retention", "Retention periods"],
    );
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        o.stdout,
        "anchored policy-retention#retention-periods (policies/retention.md:12)\nMention changes: 0 added, 0 removed, 0 changed\n"
    );
    assert_eq!(o.stderr, "");
    let text = String::from_utf8(read(&kb, RETENTION)).unwrap();
    assert_eq!(
        text.lines().nth(11),
        Some("<!-- plumb:anchor retention-periods -->")
    );
    no_new_finding(&before, &findings(&kb));

    let (_t, kb) = project();
    let o = plumb(
        &kb,
        true,
        &["anchor", "policy-retention", "Retention periods"],
    );
    assert_eq!(o.code, 0);
    assert_eq!(
        json_of(&o),
        envelope(json!({"address": "policy-retention#retention-periods",
            "path": "policies/retention.md", "line": 12, "created": true, "already_anchored": false, "mention_changes": no_changes()}))
    );
}

#[test]
fn a02_text_and_json() {
    let (_t, kb) = project();
    let original = read(&kb, RETENTION);
    let o = plumb(&kb, false, &["anchor", "policy-retention", "Retention"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        o.stdout,
        "already anchored: policy-retention#retention\nMention changes: 0 added, 0 removed, 0 changed\n"
    );
    let o = plumb(&kb, true, &["anchor", "policy-retention", "Retention"]);
    assert_eq!(o.code, 0);
    assert_eq!(
        json_of(&o),
        envelope(json!({"address": "policy-retention#retention",
            "path": "policies/retention.md", "line": 16, "created": false, "already_anchored": true, "mention_changes": no_changes()}))
    );
    assert_eq!(read(&kb, RETENTION), original, "nothing written");
}

#[test]
fn a06_text_and_json() {
    let (_t, kb) = project();
    let original = read(&kb, RETENTION);
    let o = plumb(&kb, false, &["anchor", "policy-retention", "Exceptions"]);
    assert_eq!(o.code, 1, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        o.stdout,
        "refused: anchor.ambiguous-heading policies/retention.md:25 \"Exceptions\"\n\
         \x20 plumb anchor --line 25 -- policy-retention Exceptions\n\
         \x20 plumb anchor --line 29 -- policy-retention Exceptions\n"
    );
    let o = plumb(&kb, true, &["anchor", "policy-retention", "Exceptions"]);
    assert_eq!(o.code, 1);
    let v = json_of(&o);
    let hint = v["result"]["refused"]["hint"].clone();
    assert!(hint.as_str().is_some_and(|h| !h.is_empty()));
    assert_eq!(
        v,
        envelope(
            json!({"address": null, "created": false, "already_anchored": false, "refused": {
            "rule": "anchor.ambiguous-heading", "path": "policies/retention.md", "line": 25,
            "value": "Exceptions", "hint": hint, "candidates": [
                {"line": 25, "command": "plumb anchor --line 25 -- policy-retention Exceptions"},
                {"line": 29, "command": "plumb anchor --line 29 -- policy-retention Exceptions"}]}})
        )
    );
    assert_eq!(read(&kb, RETENTION), original, "nothing written");
}

#[test]
fn a12_text_and_json() {
    let (_t, kb) = project();
    let original = read(&kb, RETENTION);
    let hint = "the heading has a letter or digit outside ASCII, so no anchor name is derived \
                from it: rerun with `--anchor <name>` (lowercase ASCII letters, digits and \
                hyphens)";
    let o = plumb(&kb, false, &["anchor", "policy-retention", "Überprüfung"]);
    assert_eq!(o.code, 1, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        o.stdout,
        format!(
            "refused: anchor.name-required policies/retention.md:46 \"Überprüfung\"\n  {hint}\n"
        )
    );
    let o = plumb(&kb, true, &["anchor", "policy-retention", "Überprüfung"]);
    assert_eq!(o.code, 1);
    assert_eq!(
        json_of(&o),
        envelope(
            json!({"address": null, "created": false, "already_anchored": false, "refused": {
            "rule": "anchor.name-required", "path": "policies/retention.md", "line": 46,
            "value": "Überprüfung", "hint": hint, "candidates": []}})
        )
    );
    assert_eq!(read(&kb, RETENTION), original, "nothing written");

    let before = findings(&kb);
    let o = plumb(
        &kb,
        false,
        &[
            "anchor",
            "policy-retention",
            "Überprüfung",
            "--anchor",
            "ueberpruefung",
        ],
    );
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        o.stdout,
        "anchored policy-retention#ueberpruefung (policies/retention.md:47)\nMention changes: 0 added, 0 removed, 0 changed\n"
    );
    no_new_finding(&before, &findings(&kb));
}

/// Exit codes: 0 anchored or already anchored, 1 for every refusal (FR-002, FR-003).
#[test]
fn exit_codes() {
    let cases: [(&[&str], i32); 8] = [
        (&["policy-retention", "Retention periods"], 0),
        (&["policy-retention", "Retention"], 0),
        (&["policy-retention", "Retention", "--anchor", "keep"], 1),
        (&["policy-retention", "Quoted"], 1),
        (&["policy-retention", "Retention policy"], 1),
        (&["policy-retention", "Notes"], 1),
        (&["notes/scratch.md", "Ideas"], 1),
        (&["policy-unknown", "Ideas"], 1),
    ];
    for (args, code) in cases {
        let (_t, kb) = project();
        let mut full = vec!["anchor"];
        full.extend_from_slice(args);
        let o = plumb(&kb, true, &full);
        assert_eq!(o.code, code, "{args:?}: {}", o.stdout);
    }
}

/// SC-001: `plumb validate` after each successful run reports no new finding.
#[test]
fn validate_after_every_success_has_no_new_finding() {
    let runs: [&[&str]; 9] = [
        &["policy-retention", "Retention periods"],
        &["policy-retention", "Exceptions", "--line", "25"],
        &["policy-retention", "Exceptions", "--line", "29"],
        &["policy-retention#archive", "Exceptions"],
        &[
            "policy-retention",
            "Retention schedule for scanned paper records held offsite by the storage vendors",
        ],
        &["policy-retention", "The ttl field"],
        &["policy-retention", "Storage tiers"],
        &["policy-retention", "Legal basis"],
        &["policies/crlf.md", "Scope"],
    ];
    for args in runs {
        let (_t, kb) = project();
        let before = findings(&kb);
        let mut full = vec!["anchor"];
        full.extend_from_slice(args);
        let o = plumb(&kb, false, &full);
        assert_eq!(o.code, 0, "{args:?}: {}", o.stdout);
        assert!(o.stdout.starts_with("anchored "), "{args:?}: {}", o.stdout);
        no_new_finding(&before, &findings(&kb));
    }
}

/// Row A19 on disk: the marker line ends with the file's CRLF; no other byte changes.
#[test]
fn a19_crlf_file_keeps_crlf() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["anchor", "policy-crlf", "Scope"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        o.stdout,
        "anchored policy-crlf#scope (policies/crlf.md:10)\nMention changes: 0 added, 0 removed, 0 changed\n"
    );
    let want = "---\r\nid: policy-crlf\r\ntype: policy\r\ntitle: Line endings\r\n---\r\n\r\n\
                # Line endings\r\n\r\n## Scope\r\n<!-- plumb:anchor scope -->\r\n\r\n\
                This file uses CRLF line endings.\r\n";
    assert_eq!(
        String::from_utf8(read(&kb, "policies/crlf.md")).unwrap(),
        want
    );
}

/// FR-008: an anchor created by the command is renamed by `rename-id` like any other.
#[test]
fn rename_id_renames_a_created_anchor() {
    let (_t, kb) = project();
    let o = plumb(&kb, false, &["anchor", "policy-retention", "Legal basis"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    let o = plumb(
        &kb,
        false,
        &[
            "rename-id",
            "policy-retention#legal-basis",
            "policy-retention#legal-grounds",
        ],
    );
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let text = String::from_utf8(read(&kb, RETENTION)).unwrap();
    assert!(text.contains("## Legal basis\n<!-- plumb:anchor legal-grounds -->\n<!-- plumb:implements reg-storage-act -->\n"), "{text}");
    // The renamed anchor is reported as already anchored.
    let o = plumb(&kb, false, &["anchor", "policy-retention", "Legal basis"]);
    assert_eq!(
        o.stdout,
        "already anchored: policy-retention#legal-grounds\nMention changes: 0 added, 0 removed, 0 changed\n"
    );
}

/// One `tools/call` of `anchor` in a fresh MCP session on `dir` (the corpus at `kb/`).
fn mcp_anchor(dir: &Path, arguments: Value) -> Value {
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "anchor", "arguments": arguments}})
        .to_string(),
    )];
    let s = serve(&["--root", "kb"], dir, steps, None, &WalkdirLister);
    assert_eq!(s.code, 0, "{}", s.stderr);
    let v: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    v["result"].clone()
}

/// MCP `anchor` equals the CLI: the structured content is the CLI's JSON envelope plus
/// `exit_code` and `guidance`, and the files written are the same bytes.
#[test]
fn mcp_anchor_equals_the_cli() {
    let cases: [(Value, &[&str]); 4] = [
        (
            json!({"scope": "policy-retention", "heading": "Retention periods"}),
            &["policy-retention", "Retention periods"],
        ),
        (
            json!({"scope": "policy-retention", "heading": "Retention"}),
            &["policy-retention", "Retention"],
        ),
        (
            json!({"scope": "policy-retention", "heading": "Exceptions"}),
            &["policy-retention", "Exceptions"],
        ),
        (
            json!({"scope": "policy-retention", "heading": "Exceptions", "line": 29,
                   "anchor": "under-review"}),
            &[
                "policy-retention",
                "Exceptions",
                "--line",
                "29",
                "--anchor",
                "under-review",
            ],
        ),
    ];
    for (arguments, args) in cases {
        let (ta, kb_a) = project();
        let (tb, kb_b) = project();
        let mut full = vec!["anchor"];
        full.extend_from_slice(args);
        let cli = plumb(&kb_a, true, &full);
        let r = mcp_anchor(tb.path(), arguments.clone());
        let sc = &r["structuredContent"];
        assert_eq!(sc["exit_code"], json!(cli.code), "{arguments}");
        let mut stripped = sc.clone();
        for k in ["exit_code", "guidance", "truncation"] {
            stripped.as_object_mut().unwrap().remove(k);
        }
        assert_eq!(
            serde_json::to_string(&stripped).unwrap(),
            serde_json::to_string(&json_of(&cli)).unwrap(),
            "{arguments}"
        );
        assert!(sc["guidance"]["kind"].is_string(), "{arguments}");
        assert_eq!(r["isError"], json!(false), "{arguments}");
        assert_eq!(
            read(&kb_a, RETENTION),
            read(&kb_b, RETENTION),
            "{arguments}"
        );
        drop((ta, tb));
    }
}

/// The shells the printed commands are run in: `sh` always, `bash` and `zsh` when present
/// (zsh is the macOS default and expands a word starting with `=`).
fn shells() -> Vec<&'static str> {
    let shells: Vec<&str> = ["sh", "bash", "zsh"]
        .into_iter()
        .filter(|s| {
            std::process::Command::new(s)
                .args(["-c", "true"])
                .output()
                .is_ok_and(|o| o.status.success())
        })
        .collect();
    assert!(shells.contains(&"sh"));
    eprintln!("printed commands run in: {}", shells.join(", "));
    shells
}

/// `<shell> -c <command>` in `kb` with the built `plumb` first on `PATH`.
fn run_in(shell: &str, kb: &Path, command: &str) -> std::process::Output {
    let bin = Path::new(env!("CARGO_BIN_EXE_plumb")).parent().unwrap();
    let path = std::env::join_paths(std::iter::once(bin.to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    std::process::Command::new(shell)
        .arg("-c")
        .arg(command)
        .current_dir(kb)
        .env("PATH", path)
        .output()
        .unwrap()
}

/// Review 010-us1-1 item 1 and 010-us1-2 item 1: every printed `plumb anchor` command runs as
/// printed, whatever the heading text: options, then `--`, then scope and heading, a word
/// plain only when it starts with an ASCII letter or digit, `.` or `/`. Two headings each of
/// `-v`, `#tags`, `=x`, `~x`, `!x` and one with a quote and a space give candidate commands
/// (text and JSON equal); each runs in every present shell (sh, bash, zsh) on the file as
/// printed and anchors its heading.
#[test]
fn printed_commands_run_as_printed() {
    let shells = shells();
    for (heading, first) in [
        ("-v", "plumb anchor --line 9 -- policy-odd '-v'"),
        ("#tags", "plumb anchor --line 9 -- policy-odd '#tags'"),
        ("=x", "plumb anchor --line 9 -- policy-odd '=x'"),
        ("~x", "plumb anchor --line 9 -- policy-odd '~x'"),
        ("!x", "plumb anchor --line 9 -- policy-odd '!x'"),
        (
            "it's -x",
            "plumb anchor --line 9 -- policy-odd 'it'\\''s -x'",
        ),
    ] {
        let (_t, kb) = project();
        let odd = format!(
            "---\nid: policy-odd\ntype: policy\ntitle: Odd headings\n---\n\n# Odd headings\n\n\
             ## {heading}\n\nFirst.\n\n## {heading}\n\nSecond.\n"
        );
        std::fs::write(kb.join("policies/odd.md"), &odd).unwrap();
        let o = plumb(&kb, false, &["anchor", "--", "policy-odd", heading]);
        assert_eq!(o.code, 1, "{heading}: {}{}", o.stdout, o.stderr);
        let text: Vec<&str> = o.stdout.lines().skip(1).map(str::trim).collect();
        let v = json_of(&plumb(&kb, true, &["anchor", "--", "policy-odd", heading]));
        let json: Vec<&str> = v["result"]["refused"]["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["command"].as_str().unwrap())
            .collect();
        assert_eq!(text, json, "{heading}");
        assert_eq!(text[0], first, "{heading}");
        assert_eq!(text.len(), 2, "{heading}");
        for shell in &shells {
            for (c, line) in text.iter().zip([10, 14]) {
                // Each candidate as printed, on the file as it was printed for.
                std::fs::write(kb.join("policies/odd.md"), &odd).unwrap();
                let out = run_in(shell, &kb, c);
                let stdout = String::from_utf8_lossy(&out.stdout);
                assert!(
                    out.status.success(),
                    "{shell}: {c}: {stdout}{}",
                    String::from_utf8_lossy(&out.stderr)
                );
                assert!(
                    stdout.starts_with("anchored policy-odd#"),
                    "{shell}: {c}: {stdout}"
                );
                assert!(
                    stdout.contains(&format!("(policies/odd.md:{line})")),
                    "{shell}: {c}: {stdout}"
                );
            }
        }
    }
}

/// The closest-heading hint of `anchor.no-heading` names a command that runs as printed.
#[test]
fn no_heading_hint_runs_as_printed() {
    let (_t, kb) = project();
    std::fs::write(
        kb.join("policies/odd.md"),
        "---\nid: policy-odd\ntype: policy\ntitle: Odd headings\n---\n\n# Odd headings\n\n\
         ## -verbose mode\n\nText.\n",
    )
    .unwrap();
    let v = json_of(&plumb(
        &kb,
        true,
        &["anchor", "--", "policy-odd", "-verbose mod"],
    ));
    assert_eq!(v["result"]["refused"]["rule"], "anchor.no-heading");
    let hint = v["result"]["refused"]["hint"].as_str().unwrap();
    let c = &hint[hint
        .find("plumb anchor")
        .unwrap_or_else(|| panic!("no command in {hint}"))..];
    assert_eq!(c, "plumb anchor -- policy-odd '-verbose mode'");
    for shell in shells() {
        let out = run_in(shell, &kb, c);
        assert!(
            out.status.success(),
            "{shell}: {c}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        std::fs::write(
            kb.join("policies/odd.md"),
            "---\nid: policy-odd\ntype: policy\ntitle: Odd headings\n---\n\n# Odd headings\n\n\
             ## -verbose mode\n\nText.\n",
        )
        .unwrap();
    }
}

/// Row A15 with `[anchor] max_len = 10` (below FR-004's 48): the long heading's name is cut to
/// 10 bytes at a hyphen (`retention`), which is taken, and the suffixed name is cut again so
/// that it fits (`retentio-2`); `validate` reports no new finding.
#[test]
fn a15_small_max_len_cuts_the_name_and_its_suffix() {
    let (_t, kb) = project();
    let toml = std::fs::read_to_string(kb.join("plumb.toml")).unwrap();
    assert!(toml.contains("max_len = 60\n"));
    std::fs::write(
        kb.join("plumb.toml"),
        toml.replace("max_len = 60\n", "max_len = 10\n"),
    )
    .unwrap();
    let before = findings(&kb);
    let heading =
        "Retention schedule for scanned paper records held offsite by the storage vendors";
    let o = plumb(&kb, false, &["anchor", "policy-retention", heading]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        o.stdout,
        "anchored policy-retention#retentio-2 (policies/retention.md:51)\nMention changes: 0 added, 0 removed, 0 changed\n"
    );
    assert_eq!(
        String::from_utf8(read(&kb, RETENTION))
            .unwrap()
            .lines()
            .nth(50),
        Some("<!-- plumb:anchor retentio-2 -->")
    );
    no_new_finding(&before, &findings(&kb));
}
