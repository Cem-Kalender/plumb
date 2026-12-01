//! GitHub Copilot adapter contract tests (spec 005 T036, contracts/hosts/copilot.md, research
//! R3): `plumb hook copilot stop` fed the documented payloads (`hosts/copilot/payloads/`,
//! SOURCE.md) and compared byte for byte with the hand-written `hosts/copilot/expected/*.out`.
//! The block reason is the Claude Code block reason (`text_identical_to_claude`); every other
//! outcome prints `{}` (C3 and the notice on a silent stop are stated gaps).

mod common;

use std::path::{Path, PathBuf};

use common::hosts::{Hook, HookRun, HostProject, host_text, project, run_hook, run_hook_stdin};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hosts/copilot")
}

fn payload(name: &str) -> PathBuf {
    dir().join("payloads").join(name)
}

fn expected(name: &str) -> String {
    std::fs::read_to_string(dir().join("expected").join(format!("{name}.out"))).unwrap()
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

/// `plumb --root kb hook copilot stop` with `agent_stop.json`.
fn copilot_stop(p: &HostProject) -> HookRun {
    run_hook(p, &hook("copilot", KB), &payload("agent_stop.json"))
}

fn replace_in(path: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "{}: {from:?}", path.display());
    std::fs::write(path, text.replace(from, to)).unwrap();
}

/// A finding in the edited file: `rules/payment-terms.md` names a term that does not exist.
fn finding_project() -> HostProject {
    let p = project(None);
    replace_in(
        &p.kb.join("rules/payment-terms.md"),
        "    - def-due-date",
        "    - def-no-such-term",
    );
    p
}

/// `plumb <args>` in the corpus directory (setup steps); must succeed.
fn cli_ok(p: &HostProject, args: &[&str]) {
    let out = common::hosts::plumb(args, &p.kb, None, "");
    assert_eq!(out.code, 0, "{args:?}: {}{}", out.stdout, out.stderr);
}

/// The four unresolved dependents of the payment-terms edit.
const DEPENDENTS: [&str; 4] = [
    "proc-customer-onboarding#terms",
    "proc-invoice-approval#step-1",
    "proc-invoice-approval#step-2",
    "rule-reminders#first-reminder",
];

fn assert_run(run: &HookRun, want: &str) {
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stderr, "");
    assert_eq!(run.stdout, want);
}

#[test]
fn stop_blocks_unresolved() {
    let p = project(Some("payment-terms-limits"));
    let run = copilot_stop(&p);
    assert_run(&run, &expected("stop_blocks_unresolved"));
    assert!(run.written.is_empty(), "a block writes nothing");
}

#[test]
fn stop_blocks_unescalated_finding() {
    let p = finding_project();
    let run = copilot_stop(&p);
    assert_run(&run, &expected("stop_blocks_unescalated_finding"));
    assert!(run.written.is_empty(), "a block writes nothing");
}

/// Complete: `{}`, the lock written (the snapshot keeps its bytes: the new file has no
/// dependents).
#[test]
fn stop_allows_complete_writes_lock() {
    let p = project(Some("new-file"));
    let run = copilot_stop(&p);
    assert_run(&run, &expected("silent"));
    let written: Vec<&str> = run.written.keys().map(String::as_str).collect();
    assert_eq!(written, ["kb/plumb.lock"]);
    let lock = std::fs::read_to_string(p.kb.join("plumb.lock")).unwrap();
    assert!(lock.contains("rules/new-rule.md"), "{lock}");
}

/// Waiting on the user: Claude Code shows the questions in `systemMessage`; Copilot has no
/// route to the user (gap), so `{}`, and no lock (as Claude Code).
#[test]
fn stop_waiting_on_user_silent() {
    let p = finding_project();
    cli_ok(
        &p,
        &[
            "escalate",
            "--finding",
            "rules/payment-terms.md",
            "--rule",
            "ref.unknown-target",
            "--value",
            "def-no-such-term",
            "--question",
            "Which term is meant?",
        ],
    );
    let run = copilot_stop(&p);
    assert_run(&run, &expected("silent"));
    assert!(run.written.is_empty(), "{:?}", run.written.keys());
    // The same state under Claude Code: a message for the user, which Copilot cannot show.
    let claude = run_hook(&p, &hook("claude", KB), &payload("claude_stop.json"));
    let t = host_text("claude", &claude.stdout);
    assert!(
        t.user
            .as_deref()
            .is_some_and(|u| u.contains("Which term is meant?")),
        "{t:?}"
    );
    assert_eq!(t.agent, None);
}

/// Complete with a caveat: Claude Code shows it in `systemMessage`; Copilot prints `{}` (gap)
/// and the lock is written.
#[test]
fn stop_caveat_silent() {
    let p = project(Some("payment-terms-limits"));
    for (i, d) in DEPENDENTS.iter().enumerate() {
        let mut args = vec![
            "ack",
            d,
            "--on",
            "rule-payment-terms#standard-term",
            "--reason",
            "the shorter term is still within the dependent's wording",
        ];
        if i == 0 {
            args.extend(["--caveat", "customers on old contracts keep 30 days"]);
        }
        cli_ok(&p, &args);
    }
    // The pair passed on through rule-reminders#first-reminder.
    cli_ok(
        &p,
        &[
            "ack",
            "proc-dunning#step-1",
            "--on",
            "rule-reminders#first-reminder",
            "--origin",
            "rule-payment-terms#standard-term",
            "--reason",
            "the reminder schedule does not depend on the term length",
        ],
    );
    let run = copilot_stop(&p);
    assert_run(&run, &expected("silent"));
    let written: Vec<&str> = run.written.keys().map(String::as_str).collect();
    assert_eq!(written, ["kb/plumb.lock", "kb/plumb.snapshot"]);
}

/// `stop_hook_active: true` is not read (FR-012): the same block.
#[test]
fn stop_continued_still_blocks() {
    let p = project(Some("payment-terms-limits"));
    let run = run_hook(
        &p,
        &hook("copilot", KB),
        &payload("agent_stop_continued.json"),
    );
    assert_run(&run, &expected("stop_blocks_unresolved"));
}

#[test]
fn stop_pascal_case_payload() {
    let p = project(Some("payment-terms-limits"));
    let run = run_hook(&p, &hook("copilot", KB), &payload("stop_pascal.json"));
    assert_run(&run, &expected("stop_blocks_unresolved"));
    let p = project(Some("new-file"));
    let run = run_hook(&p, &hook("copilot", KB), &payload("stop_pascal.json"));
    assert_run(&run, &expected("silent"));
}

/// Not JSON, or JSON that is not an object: the error block (never fail open).
#[test]
fn stop_input_error_blocks() {
    let p = project(Some("new-file"));
    let run = run_hook(&p, &hook("copilot", KB), &payload("not_json.txt"));
    assert_run(&run, &expected("stop_input_error_blocks"));
    assert!(run.written.is_empty(), "an error writes nothing");
    for stdin in ["", "[]", "\"x\"", "{"] {
        let run = run_hook_stdin(&p, &hook("copilot", KB), stdin);
        assert_run(&run, &expected("stop_input_error_blocks"));
    }
}

/// The generated command's form: `--project-dir <repository> --root kb` from any working
/// directory (R9).
#[test]
fn root_from_project_dir_option() {
    let p = project(Some("payment-terms-limits"));
    let root = p.root.to_string_lossy().into_owned();
    let global = ["--project-dir", root.as_str(), "--root", "kb"];
    let rules = p.kb.join("rules");
    let h = Hook {
        cwd: Some(&rules),
        ..hook("copilot", &global)
    };
    let run = run_hook(&p, &h, &payload("agent_stop.json"));
    assert_run(&run, &expected("stop_blocks_unresolved"));
    // Without --project-dir the relative root is resolved against the working directory and
    // the error names it (002 FR-030), as a block.
    let h = Hook {
        cwd: Some(&rules),
        ..hook("copilot", KB)
    };
    let run = run_hook(&p, &h, &payload("agent_stop.json"));
    let t = host_text("copilot", &run.stdout);
    assert!(
        t.agent.as_deref().is_some_and(|a| a.starts_with(
            "plumb could not check completion: error (no-corpus): no plumb.toml in --root `kb`, resolved against the working directory"
        )),
        "{t:?}"
    );
    // 009 FR-001: the setup pointer ends the error's own message, before the hook's text.
    assert!(
        t.agent.as_deref().is_some_and(|a| a.contains(
            "(MCP: the `skill` tool). Fix the error; the stop stays blocked until plumb can check completion."
        )),
        "{t:?}"
    );
}

const MISMATCH: &[&str] = &["--expect-version", "9.9.9", "--root", "kb"];

/// The version notice is the first line of the block reason.
#[test]
fn version_mismatch_block() {
    let p = project(Some("payment-terms-limits"));
    let run = run_hook(&p, &hook("copilot", MISMATCH), &payload("agent_stop.json"));
    assert_run(&run, &expected("version_mismatch_block"));
}

/// On a silent outcome the notice has no route (gap): `{}`.
#[test]
fn version_mismatch_silent_not_shown() {
    let p = project(Some("new-file"));
    let run = run_hook(&p, &hook("copilot", MISMATCH), &payload("agent_stop.json"));
    assert_run(&run, &expected("silent"));
}

/// FR-005: the agent text equals Claude Code's for the same state; the user text Claude Code
/// would show has no route on Copilot.
#[test]
fn text_identical_to_claude() {
    for (edit, finding) in [(Some("payment-terms-limits"), false), (None, true)] {
        let mk = || {
            if finding {
                finding_project()
            } else {
                project(edit)
            }
        };
        let (a, b) = (mk(), mk());
        let copilot = host_text("copilot", &copilot_stop(&a).stdout);
        let claude = host_text(
            "claude",
            &run_hook(&b, &hook("claude", KB), &payload("claude_stop.json")).stdout,
        );
        assert!(claude.agent.is_some(), "{claude:?}");
        assert_eq!(copilot.agent, claude.agent);
        assert_eq!(copilot.user, None);
    }
}

/// `--format json`: 002's hook envelope with the Copilot payload in `result.output`.
#[test]
fn json_envelope() {
    let p = project(Some("payment-terms-limits"));
    let run = run_hook(
        &p,
        &hook("copilot", &["--root", "kb", "--format", "json"]),
        &payload("agent_stop.json"),
    );
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    let v: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let block: serde_json::Value =
        serde_json::from_str(&expected("stop_blocks_unresolved")).unwrap();
    assert_eq!(
        v,
        serde_json::json!({
            "plumb_format": 1,
            "command": "hook copilot stop",
            "complete": true,
            "result": {
                "output": block,
                "truncated": false,
                "omitted": 0,
                "outcome": "blocked"
            },
            "errors": []
        })
    );
    let p = project(Some("new-file"));
    let run = run_hook(
        &p,
        &hook("copilot", &["--root", "kb", "--format", "json"]),
        &payload("agent_stop.json"),
    );
    let v: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(v["result"]["output"], serde_json::json!({}));
    assert_eq!(v["result"]["outcome"], "complete");
}

/// Copilot has no plumb post-edit hook (C1 gap, R8): `hook copilot post-edit` is a usage error.
#[test]
fn post_edit_is_not_an_event() {
    let p = project(None);
    let h = Hook {
        event: "post-edit",
        ..hook("copilot", KB)
    };
    let run = run_hook(&p, &h, &payload("agent_stop.json"));
    assert_eq!(run.code, 2, "{}{}", run.stdout, run.stderr);
    assert_eq!(run.stdout, "");
}
