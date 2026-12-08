//! Codex CLI adapter contract tests (spec 005 US2, T029; contracts/hosts/codex.md "Contract
//! tests"). Payloads: `tests/hosts/codex/payloads/` (documented, see its SOURCE.md); expected
//! stdout: `tests/hosts/codex/expected/*.out`, written by hand from the contract (the texts are
//! the Claude Code hook texts of 002/003 for the invoicing corpus).
//!
//! Every run uses the global options of the generated command: `--project-dir <repository>
//! --root kb` (research R9).

mod common;

use std::path::{Path, PathBuf};

use common::hosts::{
    Hook, HookRun, HostProject, host_text, plumb, project, run_hook, run_hook_stdin,
};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hosts/codex")
}

fn payload(name: &str) -> PathBuf {
    dir().join("payloads").join(name)
}

fn expected(name: &str) -> String {
    let p = dir().join("expected").join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn root_str(p: &HostProject) -> String {
    p.root.to_str().unwrap().to_string()
}

/// `plumb [extra] --project-dir <root> --root kb hook codex <event>` with `payload_file`.
fn codex(p: &HostProject, extra: &[&str], event: &str, payload_file: &str) -> HookRun {
    codex_in(p, extra, event, payload_file, None)
}

fn codex_in(
    p: &HostProject,
    extra: &[&str],
    event: &str,
    payload_file: &str,
    cwd: Option<&Path>,
) -> HookRun {
    let root = root_str(p);
    let mut global: Vec<&str> = extra.to_vec();
    global.extend(["--project-dir", &root, "--root", "kb"]);
    let run = run_hook(
        p,
        &Hook {
            global: &global,
            host: "codex",
            event,
            cwd,
            claude_project_dir: None,
        },
        &payload(payload_file),
    );
    assert_eq!(
        run.code, 0,
        "hooks always exit 0: {}{}",
        run.stdout, run.stderr
    );
    assert_eq!(run.stderr, "", "nothing on stderr");
    run
}

/// The same edit through `plumb hook claude <event>` (Claude Code's payload for `file`).
fn claude(p: &HostProject, event: &str, file: Option<&str>) -> HookRun {
    let root = root_str(p);
    let stdin = match file {
        Some(f) => serde_json::json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "Edit",
            "tool_input": {"file_path": p.root.join(f).to_str().unwrap()}
        })
        .to_string(),
        None => r#"{"hook_event_name":"Stop"}"#.to_string(),
    };
    let run = run_hook_stdin(
        p,
        &Hook {
            global: &["--project-dir", &root, "--root", "kb"],
            host: "claude",
            event,
            cwd: None,
            claude_project_dir: None,
        },
        &stdin,
    );
    assert_eq!(run.code, 0);
    run
}

fn replace_in(path: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "{}: {from:?}", path.display());
    std::fs::write(path, text.replace(from, to)).unwrap();
}

/// `plumb <args>` in `kb/` (ack, escalate), expecting success.
fn kb(p: &HostProject, args: &[&str]) {
    let r = plumb(args, &p.kb, None, "");
    assert_eq!(r.code, 0, "{args:?}: {}{}", r.stdout, r.stderr);
}

const LOCKS: [&str; 2] = ["kb/plumb.lock", "kb/plumb.snapshot"];

// ---- post-edit ----

#[test]
fn post_edit_patch_update() {
    let p = project(Some("payment-terms-limits"));
    let run = codex(&p, &[], "post-edit", "post_tool_apply_patch_update.json");
    assert_eq!(run.stdout, expected("post_edit_patch_update.out"));
    assert!(run.written.is_empty(), "{:?}", run.written.keys());
}

/// FR-011: two updated files, the text of each in patch order (retention first), under one cap.
#[test]
fn post_edit_patch_two_files_order() {
    let p = project(Some("two-files"));
    let run = codex(&p, &[], "post-edit", "post_tool_apply_patch_two_files.json");
    assert_eq!(run.stdout, expected("post_edit_patch_two_files.out"));
}

/// An added file and a moved file: each gets its text, the move under its target path.
#[test]
fn post_edit_patch_add_and_move() {
    let p = project(Some("new-file"));
    let rules = p.kb.join("rules");
    replace_in(&rules.join("retention.md"), "for 7 years", "for 5 years");
    std::fs::rename(rules.join("retention.md"), rules.join("retention-moved.md")).unwrap();
    let run = codex(
        &p,
        &[],
        "post-edit",
        "post_tool_apply_patch_add_and_move.json",
    );
    assert_eq!(run.stdout, expected("post_edit_patch_add_and_move.out"));
}

#[test]
fn post_edit_patch_delete_only_silent() {
    let p = project(Some("delete-file"));
    let run = codex(
        &p,
        &[],
        "post-edit",
        "post_tool_apply_patch_delete_only.json",
    );
    assert_eq!(run.stdout, expected("silent.out"));
    assert_eq!(run.stdout, "{}\n");
}

#[test]
fn post_edit_patch_outside_corpus_silent() {
    let p = project(Some("outside-corpus"));
    let run = codex(
        &p,
        &[],
        "post-edit",
        "post_tool_apply_patch_outside_corpus.json",
    );
    assert_eq!(run.stdout, "{}\n");
}

#[test]
fn post_edit_command_not_string_silent() {
    let p = project(Some("payment-terms-limits"));
    let run = codex(
        &p,
        &[],
        "post-edit",
        "post_tool_apply_patch_command_not_string.json",
    );
    assert_eq!(run.stdout, "{}\n");
}

#[test]
fn post_edit_no_header_silent() {
    let p = project(Some("payment-terms-limits"));
    let run = codex(&p, &[], "post-edit", "post_tool_apply_patch_no_header.json");
    assert_eq!(run.stdout, "{}\n");
}

/// FR-009: stdin that is not JSON (or not an object) is reported to the agent as context.
#[test]
fn post_edit_input_errors() {
    let p = project(Some("payment-terms-limits"));
    let run = codex(&p, &[], "post-edit", "not_json.txt");
    assert_eq!(run.stdout, expected("post_edit_not_json.out"));
    let root = root_str(&p);
    let h = Hook {
        global: &["--project-dir", &root, "--root", "kb"],
        host: "codex",
        event: "post-edit",
        cwd: None,
        claude_project_dir: None,
    };
    let run = run_hook_stdin(&p, &h, "[1, 2]");
    assert_eq!(run.stdout, expected("post_edit_not_object.out"));
    // No `tool_input` at all: a documented field missing, nothing to say.
    let run = run_hook_stdin(&p, &h, r#"{"hook_event_name":"PostToolUse"}"#);
    assert_eq!(run.stdout, "{}\n");
}

// ---- stop ----

#[test]
fn stop_blocks_unresolved() {
    let p = project(Some("payment-terms-limits"));
    let run = codex(&p, &[], "stop", "stop.json");
    assert_eq!(run.stdout, expected("stop_blocks_unresolved.out"));
    assert!(run.written.is_empty(), "a blocked stop writes nothing");
}

#[test]
fn stop_blocks_unescalated_finding() {
    let p = project(None);
    std::fs::write(
        p.kb.join("procedures/disputes.md"),
        "---\nid: proc-disputes\ntype: procedure\ntitle: Handle a disputed invoice\n---\n\n# Disputes\n\nCall the customer.\n",
    )
    .unwrap();
    let run = codex(&p, &[], "stop", "stop.json");
    let reason = host_text("codex", &run.stdout).agent.expect("a block");
    let mut lines = reason.lines();
    assert_eq!(lines.next(), Some("plumb: you cannot finish yet."));
    assert_eq!(
        lines.next(),
        Some(
            "For each validation finding below: (1) fix it; or (2) if only the user can decide, escalate it with the question for the user: plumb escalate --finding <path> --rule <rule> --value <value> --question \"…\"."
        )
    );
    assert_eq!(
        lines.next(),
        Some("Fix the 1 validation finding in files you changed:")
    );
    let finding = lines.next().unwrap();
    assert!(
        finding.starts_with("- fix: procedures/disputes.md:1: constraint.min: ")
            && finding.ends_with(
                " | plumb escalate --finding procedures/disputes.md --rule constraint.min --value 0 --question \"…\""
            ),
        "{finding}"
    );
    assert_eq!(lines.next(), None);
    assert!(run.written.is_empty());
    assert_eq!(run.stdout, claude(&p, "stop", None).stdout);
}

/// Complete: the lock and snapshot are written, nothing to say (`{}`).
#[test]
fn stop_allows_complete_writes_lock() {
    let p = project(None);
    // An edit without dependents: complete.
    replace_in(
        &p.kb.join("rules/payment-terms.md"),
        "by the finance lead",
        "by the finance director",
    );
    let run = codex(&p, &[], "stop", "stop.json");
    assert_eq!(run.stdout, expected("silent.out"));
    // The snapshot keeps the texts of dependencies only; this edit changes none of them.
    assert_eq!(
        run.written.keys().map(String::as_str).collect::<Vec<_>>(),
        ["kb/plumb.lock"]
    );
    let lock = plumb(&["lock", "--check"], &p.kb, None, "");
    assert_eq!(lock.code, 0, "{}{}", lock.stdout, lock.stderr);
}

/// The retention edit with its one dependent escalated: the user message, no block, no lock.
#[test]
fn stop_waiting_on_user() {
    let p = project(None);
    replace_in(
        &p.kb.join("rules/retention.md"),
        "for 7 years",
        "for 5 years",
    );
    kb(
        &p,
        &[
            "escalate",
            "proc-archiving#step-1",
            "--on",
            "rule-retention#period",
            "--question",
            "Keep 5 years or go back to the 7 the decree requires?",
        ],
    );
    let run = codex(&p, &[], "stop", "stop.json");
    assert_eq!(run.stdout, expected("stop_waiting_on_user.out"));
    assert!(run.written.is_empty(), "{:?}", run.written.keys());
}

/// Complete with a new acknowledgement's caveat: the user message, the lock written.
#[test]
fn stop_caveat() {
    let p = project(None);
    replace_in(
        &p.kb.join("rules/retention.md"),
        "for 7 years",
        "for 5 years",
    );
    kb(
        &p,
        &[
            "ack",
            "proc-archiving#step-1",
            "--on",
            "rule-retention#period",
            "--reason",
            "The archive keeps records longer than the rule asks.",
            "--caveat",
            "the decree still says 7 years; needs a legal review.",
        ],
    );
    let run = codex(&p, &[], "stop", "stop.json");
    assert_eq!(run.stdout, expected("stop_caveat.out"));
    assert_eq!(
        run.written.keys().map(String::as_str).collect::<Vec<_>>(),
        LOCKS
    );
}

/// FR-012: `stop_hook_active: true` is not read; the check blocks again.
#[test]
fn stop_continued_still_blocks() {
    let p = project(Some("payment-terms-limits"));
    let run = codex(&p, &[], "stop", "stop_continued.json");
    assert_eq!(run.stdout, expected("stop_blocks_unresolved.out"));
    assert!(run.written.is_empty());
}

/// Never fail open: unreadable stdin blocks with the error.
#[test]
fn stop_input_error_blocks() {
    let p = project(None);
    let run = codex(&p, &[], "stop", "not_json.txt");
    assert_eq!(run.stdout, expected("stop_input_error.out"));
    assert!(run.written.is_empty());
}

// ---- version notice ----

#[test]
fn version_mismatch_post_edit() {
    let p = project(Some("payment-terms-limits"));
    let v = ["--expect-version", "9.9.9"];
    let run = codex(&p, &v, "post-edit", "post_tool_apply_patch_update.json");
    assert_eq!(run.stdout, expected("version_mismatch_post_edit.out"));
    // Nothing else to say: the notice alone, as context.
    let run = codex(
        &p,
        &v,
        "post-edit",
        "post_tool_apply_patch_outside_corpus.json",
    );
    assert_eq!(
        run.stdout,
        expected("version_mismatch_post_edit_silent.out")
    );
}

/// A complete stop with no caveats: the notice as `systemMessage`; the lock is still written.
#[test]
fn version_mismatch_stop_silent() {
    let p = project(None);
    replace_in(
        &p.kb.join("rules/payment-terms.md"),
        "by the finance lead",
        "by the finance director",
    );
    let run = codex(&p, &["--expect-version", "9.9.9"], "stop", "stop.json");
    assert_eq!(run.stdout, expected("version_mismatch_stop_silent.out"));
    assert_eq!(
        run.written.keys().map(String::as_str).collect::<Vec<_>>(),
        ["kb/plumb.lock"]
    );
}

// ---- working directory, identity, cap, envelope ----

/// FR-014: Codex runs the hook in the session's working directory (`kb/rules` here); the
/// generated `--project-dir` and the relative `--root kb` find the corpus, and the patch path is
/// relative to the payload `cwd`.
#[test]
fn root_from_project_dir_option() {
    let p = project(Some("payment-terms-limits"));
    let sub = p.kb.join("rules");
    let root = root_str(&p);
    let global = ["--project-dir", root.as_str(), "--root", "kb"];
    let h = |event| Hook {
        global: &global,
        host: "codex",
        event,
        cwd: Some(&sub),
        claude_project_dir: None,
    };
    let stdin = common::hosts::payload(&payload("post_tool_apply_patch_update.json"), &p, &sub)
        .replace("kb/rules/payment-terms.md", "payment-terms.md");
    let run = run_hook_stdin(&p, &h("post-edit"), &stdin);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    assert_eq!(run.stdout, expected("post_edit_patch_update.out"));
    let run = codex_in(&p, &[], "stop", "stop.json", Some(&sub));
    assert_eq!(run.stdout, expected("stop_blocks_unresolved.out"));
}

/// FR-005: the texts are Claude Code's; two files give Claude Code's two texts joined by one
/// line break, in patch order.
#[test]
fn text_identical_to_claude() {
    let p = project(Some("two-files"));
    let text = |run: &HookRun, host| host_text(host, &run.stdout).agent.unwrap();
    let pt = text(
        &claude(&p, "post-edit", Some("kb/rules/payment-terms.md")),
        "claude",
    );
    let rt = text(
        &claude(&p, "post-edit", Some("kb/rules/retention.md")),
        "claude",
    );
    let two = codex(&p, &[], "post-edit", "post_tool_apply_patch_two_files.json");
    // 010 FR-027: each text ends with its document's pointer line; the joined text keeps the
    // pointer lines together at its end, in patch order.
    let pointer =
        |id: &str| format!("Semantic candidates: `plumb related {id}` (skill `discover`).");
    let (rp, pp) = (pointer("rule-retention"), pointer("rule-payment-terms"));
    let rt = rt.strip_suffix(&format!("\n{rp}")).unwrap();
    let pt = pt.strip_suffix(&format!("\n{pp}")).unwrap();
    assert_eq!(text(&two, "codex"), format!("{rt}\n{pt}\n{rp}\n{pp}"));
    let stop = codex(&p, &[], "stop", "stop.json");
    assert_eq!(
        host_text("codex", &stop.stdout),
        host_text("claude", &claude(&p, "stop", None).stdout)
    );
    let p = project(Some("payment-terms-limits"));
    let one = codex(&p, &[], "post-edit", "post_tool_apply_patch_update.json");
    // One file: Claude Code's stdout byte for byte (the same envelope shape).
    assert_eq!(
        one.stdout,
        claude(&p, "post-edit", Some("kb/rules/payment-terms.md")).stdout
    );
}

/// FR-007, FR-011: one cap for the whole patch. With many dependents the joined text stays
/// within 9,000 characters, keeps both files' fixed lines, and ends with the truncation line.
#[test]
fn truncation_cap() {
    let p = project(None);
    for i in 0..200 {
        std::fs::write(
            p.kb.join(format!("procedures/check-{i:03}.md")),
            format!(
                "---\nid: proc-check-{i:03}\ntype: procedure\ntitle: Check {i}\nrefs:\n  requires:\n    - rule-payment-terms#standard-term\n    - rule-retention#period\n---\n\n# Check {i}\n\nCheck the terms.\n"
            ),
        )
        .unwrap();
    }
    kb(&p, &["lock"]);
    common::hosts::apply_edit(&p, "two-files");
    let run = codex(&p, &[], "post-edit", "post_tool_apply_patch_two_files.json");
    let v: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let text = v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(text.chars().count() <= 9_000, "{}", text.chars().count());
    // 010 FR-027: the pointer lines of both documents follow the truncation line.
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[lines.len() - 2..],
        [
            "Semantic candidates: `plumb related rule-retention` (skill `discover`).",
            "Semantic candidates: `plumb related rule-payment-terms` (skill `discover`)."
        ]
    );
    let last = lines[lines.len() - 3];
    assert!(
        last.starts_with("plumb: list truncated, ")
            && last.ends_with(
                " omitted. Full list: plumb impact --changed rules/retention.md; plumb requirements rules/retention.md; plumb stale --format json; plumb impact --changed rules/payment-terms.md; plumb requirements rules/payment-terms.md; plumb mentions"
            ),
        "{last}"
    );
    // The retention text comes first; the payment-terms impact line is kept although the
    // retention dependents filled the cap.
    assert!(text.starts_with("plumb: what changed in rules/retention.md since the last lock"));
    assert!(text.contains(
        "\nplumb: the edit to rules/payment-terms.md changed rule-payment-terms, rule-payment-terms#standard-term. 204 direct dependents and 1 transitive dependent to review; update each one that depends on what changed:\n"
    ));
    let root = root_str(&p);
    let json = run_hook(
        &p,
        &Hook {
            global: &["--project-dir", &root, "--root", "kb", "--format", "json"],
            host: "codex",
            event: "post-edit",
            cwd: None,
            claude_project_dir: None,
        },
        &payload("post_tool_apply_patch_two_files.json"),
    );
    let v: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    assert_eq!(v["result"]["truncated"], true);
    assert!(v["result"]["omitted"].as_u64().unwrap() > 0);
}

/// `--format json`: the hook envelope with the Codex payload in `result.output`.
#[test]
fn json_envelope() {
    let p = project(Some("payment-terms-limits"));
    let run = codex(
        &p,
        &["--format", "json"],
        "post-edit",
        "post_tool_apply_patch_update.json",
    );
    let v: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let want: serde_json::Value =
        serde_json::from_str(&expected("post_edit_patch_update.out")).unwrap();
    assert_eq!(
        v,
        serde_json::json!({
            "plumb_format": 1,
            "command": "hook codex post-edit",
            "complete": true,
            "result": {"output": want, "truncated": false, "omitted": 0},
            "errors": []
        })
    );
    let run = codex(&p, &["--format", "json"], "stop", "stop.json");
    let v: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let want: serde_json::Value =
        serde_json::from_str(&expected("stop_blocks_unresolved.out")).unwrap();
    assert_eq!(
        v,
        serde_json::json!({
            "plumb_format": 1,
            "command": "hook codex stop",
            "complete": true,
            "result": {"output": want, "truncated": false, "omitted": 0, "outcome": "blocked"},
            "errors": []
        })
    );
    // Silent: `{}` in `output`.
    let p = project(Some("outside-corpus"));
    let run = codex(
        &p,
        &["--format", "json"],
        "post-edit",
        "post_tool_apply_patch_outside_corpus.json",
    );
    let v: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(v["result"]["output"], serde_json::json!({}));
}
