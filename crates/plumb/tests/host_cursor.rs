//! Contract tests of `plumb hook cursor stop` (spec 005 T044, contracts/hosts/cursor.md): the
//! documented payloads in `hosts/cursor/payloads/` (SOURCE.md), the hand-written outputs in
//! `hosts/cursor/expected/`. The texts are the Claude Code adapter's for the same state
//! (FR-005): a block reason is compared with `plumb hook claude stop`'s, whose bytes are pinned
//! by `claude_guard.rs`.

mod common;

use std::path::{Path, PathBuf};

use common::fixture_dir;
use common::hosts::{Hook, HookRun, HostProject, host_text, plumb, project, run_hook};

fn payload(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/hosts/cursor/payloads")
        .join(name)
}

fn expected(name: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/hosts/cursor/expected")
        .join(name);
    std::fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        .replace("{VERSION}", env!("CARGO_PKG_VERSION"))
}

const KB: &[&str] = &["--root", "kb"];

fn hook<'a>(host: &'a str, global: &'a [&'a str]) -> Hook<'a> {
    Hook {
        global,
        host,
        event: "stop",
        cwd: None,
        claude_project_dir: None,
    }
}

fn cursor(p: &HostProject, name: &str) -> HookRun {
    run_hook(p, &hook("cursor", KB), &payload(name))
}

/// Claude Code's stop on the same state (its documented input).
fn claude(p: &HostProject) -> HookRun {
    common::hosts::run_hook_stdin(p, &hook("claude", KB), "{\"hook_event_name\":\"Stop\"}")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

/// A repository with `layers` (fixture directories, in order) copied to `kb/`.
fn project_of(layers: &[PathBuf]) -> HostProject {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let kb = root.join("kb");
    for l in layers {
        copy_dir(l, &kb);
    }
    HostProject { tmp, root, kb }
}

fn s5(variant: &str) -> HostProject {
    project_of(&[
        fixture_dir("escalate-s5/base"),
        fixture_dir("escalate-s5").join(variant),
    ])
}

/// Exactly one JSON object with `followup_message` only, the Claude Code block reason; the lock
/// untouched.
fn assert_blocks_like_claude(p: &HostProject, run: &HookRun) {
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    let text = host_text("cursor", &run.stdout);
    let reason = text.agent.expect("a follow-up message");
    assert!(
        reason.starts_with(expected("block_first_line.txt").as_str()),
        "{reason}"
    );
    assert_eq!(text.user, None);
    assert!(run.written.is_empty(), "{:?}", run.written.keys());
    let c = claude(p);
    assert_eq!(host_text("claude", &c.stdout).agent, Some(reason));
}

#[test]
fn stop_blocks_unresolved() {
    let p = project(Some("payment-terms-limits"));
    let run = cursor(&p, "stop_completed.json");
    assert_blocks_like_claude(&p, &run);
    let reason = host_text("cursor", &run.stdout).agent.unwrap();
    assert!(
        reason.contains("unresolved stale dependents")
            && reason.contains("- proc-customer-onboarding#terms depends on rule-payment-terms#standard-term (changed)"),
        "{reason}"
    );
}

#[test]
fn stop_blocks_unescalated_finding() {
    let p = project_of(&[
        fixture_dir("hooks-broken/base"),
        fixture_dir("hooks-broken/changes/edit-with-findings/files"),
    ]);
    let run = cursor(&p, "stop_completed.json");
    assert_blocks_like_claude(&p, &run);
    let reason = host_text("cursor", &run.stdout).agent.unwrap();
    assert!(reason.contains("finding"), "{reason}");
}

/// Complete: `{}`, and the lock and snapshot written (as `plumb lock`).
#[test]
fn stop_allows_complete_writes_lock() {
    let p = project(Some("payment-terms-limits"));
    for (dependent, dependency) in [
        (
            "proc-customer-onboarding#terms",
            "rule-payment-terms#standard-term",
        ),
        (
            "proc-invoice-approval#step-1",
            "rule-payment-terms#standard-term",
        ),
        (
            "proc-invoice-approval#step-2",
            "rule-payment-terms#standard-term",
        ),
        (
            "rule-reminders#first-reminder",
            "rule-payment-terms#standard-term",
        ),
    ] {
        let r = plumb(
            &["ack", dependent, "--on", dependency, "--reason", "Holds."],
            &p.kb,
            None,
            "",
        );
        assert_eq!(r.code, 0, "{}{}", r.stdout, r.stderr);
    }
    // The dependent passed on through the acknowledged reminder rule (002 FR-020).
    let r = plumb(
        &[
            "ack",
            "proc-dunning#step-1",
            "--on",
            "rule-reminders#first-reminder",
            "--origin",
            "rule-payment-terms#standard-term",
            "--reason",
            "Holds.",
        ],
        &p.kb,
        None,
        "",
    );
    assert_eq!(r.code, 0, "{}{}", r.stdout, r.stderr);
    let run = cursor(&p, "stop_completed.json");
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (0, expected("silent.out").as_str())
    );
    let written: Vec<&str> = run.written.keys().map(String::as_str).collect();
    assert_eq!(written, ["kb/plumb.lock", "kb/plumb.snapshot"]);
    // Nothing left to check: a second stop changes nothing.
    let again = cursor(&p, "stop_completed.json");
    assert_eq!(again.stdout, "{}\n");
    assert!(again.written.is_empty());
}

/// Waiting on the user: Claude Code shows the questions in `systemMessage`; Cursor has no route
/// to the user (C3 gap): `{}`, no lock.
#[test]
fn stop_waiting_on_user_silent() {
    let p = s5("finding-escalated");
    let run = cursor(&p, "stop_completed.json");
    assert_eq!(run.stdout, expected("silent.out"));
    assert!(run.written.is_empty(), "{:?}", run.written.keys());
    let c = claude(&p);
    let user = host_text("claude", &c.stdout)
        .user
        .expect("Claude Code's user text");
    assert!(
        user.starts_with("plumb: waiting on your decision"),
        "{user}"
    );
}

/// Caveats of a complete stop: not shown (C3 gap); the lock is written as for Claude Code.
#[test]
fn stop_caveat_silent() {
    let p = s5("complete-caveat");
    let run = cursor(&p, "stop_completed.json");
    assert_eq!(run.stdout, expected("silent.out"));
    assert!(
        run.written.contains_key("kb/plumb.lock"),
        "{:?}",
        run.written.keys()
    );
    let p = s5("complete-caveat");
    let c = claude(&p);
    let user = host_text("claude", &c.stdout)
        .user
        .expect("Claude Code's user text");
    assert!(user.contains("caveats"), "{user}");
}

/// `loop_count` is not read (FR-012): after two follow-ups the same block.
#[test]
fn stop_loop_count_positive_still_blocks() {
    let p = project(Some("payment-terms-limits"));
    let first = cursor(&p, "stop_completed.json");
    let again = cursor(&p, "stop_continued.json");
    assert_blocks_like_claude(&p, &again);
    assert_eq!(again.stdout, first.stdout);
}

/// `status` is not read: an aborted turn gets the same output.
#[test]
fn stop_aborted_same_output() {
    let p = project(Some("payment-terms-limits"));
    let completed = cursor(&p, "stop_completed.json");
    let aborted = cursor(&p, "stop_aborted.json");
    assert_eq!(aborted.stdout, completed.stdout);
    assert_eq!(aborted.written, completed.written);
    let p = project(None);
    assert_eq!(cursor(&p, "stop_aborted.json").stdout, "{}\n");
}

/// Stdin that is not a JSON object: the stop stays blocked with 002's error text.
#[test]
fn stop_input_error_blocks() {
    let p = project(None);
    let run = cursor(&p, "not_json.txt");
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (0, expected("stop_input_error.out").as_str())
    );
    assert!(run.written.is_empty());
    for stdin in ["[]", "\"stop\"", ""] {
        let run = common::hosts::run_hook_stdin(&p, &hook("cursor", KB), stdin);
        assert_eq!(run.stdout, expected("stop_input_error.out"), "{stdin:?}");
    }
}

/// The hook runs in the project root in Cursor, but the relative `--root` resolves against
/// `CLAUDE_PROJECT_DIR` (Cursor's documented alias) from any working directory.
#[test]
fn root_from_claude_project_dir_in_subdirectory() {
    let p = project(Some("payment-terms-limits"));
    let rules = p.kb.join("rules");
    let h = Hook {
        cwd: Some(&rules),
        claude_project_dir: Some(&p.root),
        ..hook("cursor", KB)
    };
    let run = run_hook(&p, &h, &payload("stop_completed.json"));
    assert_blocks_like_claude(&p, &run);
}

/// The version notice is the first line of the follow-up.
#[test]
fn version_mismatch_block() {
    let p = project(Some("payment-terms-limits"));
    let g = ["--expect-version", "9.9.9", "--root", "kb"];
    let run = run_hook(&p, &hook("cursor", &g), &payload("stop_completed.json"));
    let reason = host_text("cursor", &run.stdout).agent.unwrap();
    assert!(
        reason.starts_with(&expected("version_mismatch_block_head.txt")),
        "{reason}"
    );
    let c = common::hosts::run_hook_stdin(&p, &hook("claude", &g), "{}");
    assert_eq!(host_text("claude", &c.stdout).agent, Some(reason));
}

/// On a silent stop the notice has no route (C7 gap): `{}`.
#[test]
fn version_mismatch_silent_not_shown() {
    let p = project(None);
    let g = ["--expect-version", "9.9.9", "--root", "kb"];
    let run = run_hook(&p, &hook("cursor", &g), &payload("stop_completed.json"));
    assert_eq!(run.stdout, expected("silent.out"));
    // Waiting on the user: the notice goes in front of the user text, which is not shown.
    let p = s5("finding-escalated");
    let run = run_hook(&p, &hook("cursor", &g), &payload("stop_completed.json"));
    assert_eq!(run.stdout, expected("silent.out"));
}

/// FR-005: the agent text equals Claude Code's for every blocking state of these tests, and
/// Cursor's output never carries a user text.
#[test]
fn text_identical_to_claude() {
    let cases: Vec<HostProject> = vec![
        project(Some("payment-terms-limits")),
        project(Some("two-files")),
        project(Some("new-file")),
        project(Some("delete-file")),
        s5("blocked-mixed"),
    ];
    for p in &cases {
        let run = cursor(p, "stop_completed.json");
        let c = claude(p);
        let (cur, cla) = (
            host_text("cursor", &run.stdout),
            host_text("claude", &c.stdout),
        );
        assert_eq!(cur.user, None);
        if c.stdout.contains("\"decision\":\"block\"") {
            assert_eq!(cur.agent, cla.agent);
        } else {
            assert_eq!(run.stdout, "{}\n");
        }
    }
}

/// `--format json`: the hook envelope with the payload in `result.output`.
#[test]
fn json_envelope() {
    let g = ["--format", "json", "--root", "kb"];
    let p = project(None);
    let run = run_hook(&p, &hook("cursor", &g), &payload("stop_completed.json"));
    assert_eq!(run.stdout, expected("json_envelope_complete.out"));
    let run = run_hook(&p, &hook("cursor", &g), &payload("not_json.txt"));
    assert_eq!(run.stdout, expected("json_envelope_input_error.out"));
    let p = project(Some("payment-terms-limits"));
    let run = run_hook(&p, &hook("cursor", &g), &payload("stop_completed.json"));
    let v: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(v["command"], "hook cursor stop");
    assert_eq!(v["result"]["outcome"], "blocked");
    assert!(v["result"].get("claude").is_none());
    assert!(
        v["result"]["output"]["followup_message"]
            .as_str()
            .is_some_and(|t| t.starts_with("plumb: you cannot finish yet.\n")),
        "{v}"
    );
}

/// No post-edit event for Cursor (C1 gap): usage error.
#[test]
fn no_post_edit_event() {
    let p = project(None);
    let run = common::hosts::run_hook_stdin(
        &p,
        &Hook {
            event: "post-edit",
            ..hook("cursor", KB)
        },
        "{}",
    );
    assert_eq!(run.code, 2, "{}{}", run.stdout, run.stderr);
    assert_eq!(run.stdout, "");
}
