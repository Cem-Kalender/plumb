//! Gemini CLI contract tests (spec 005 US1, T021; contracts/hosts/gemini.md "Contract tests").
//! Payloads in `tests/hosts/gemini/payloads/` (documented schema, `SOURCE.md`); expected stdout
//! in `tests/hosts/gemini/expected/` (hand-checked against the contract: the Gemini output
//! shape around the Claude Code text of the same change).

mod common;

use std::path::{Path, PathBuf};

use common::fixture_dir;
use common::hosts::{
    Hook, HookRun, HostProject, HostText, host_text, plumb, project, run_hook, run_hook_stdin,
};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hosts/gemini")
}

fn payload(name: &str) -> PathBuf {
    dir().join("payloads").join(name)
}

fn expected(name: &str) -> String {
    let p = dir().join("expected").join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

const KB: &[&str] = &["--root", "kb"];

fn hook<'a>(global: &'a [&'a str], host: &'a str, event: &'a str) -> Hook<'a> {
    Hook {
        global,
        host,
        event,
        cwd: None,
        claude_project_dir: None,
    }
}

/// `plumb <global> hook gemini <event>` with a payload file; hooks always exit 0 and print
/// nothing on stderr.
fn gemini(p: &HostProject, global: &[&str], event: &str, file: &str) -> HookRun {
    let run = run_hook(p, &hook(global, "gemini", event), &payload(file));
    assert_eq!((run.code, run.stderr.as_str()), (0, ""), "{}", run.stdout);
    run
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

/// A corpus at the repository root from `escalate-s5/base` with `variant` laid over it.
fn s5(variant: &str) -> HostProject {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    copy_dir(&fixture_dir("escalate-s5/base"), &root);
    copy_dir(&fixture_dir("escalate-s5").join(variant), &root);
    HostProject {
        tmp,
        kb: root.clone(),
        root,
    }
}

#[test]
fn post_edit_changed_section() {
    let p = project(Some("payment-terms-limits"));
    for file in ["after_tool_replace.json", "after_tool_write_file.json"] {
        let run = gemini(&p, KB, "post-edit", file);
        assert_eq!(
            run.stdout,
            expected("post_edit_changed_section.out"),
            "{file}"
        );
        assert!(run.written.is_empty(), "{:?}", run.written.keys());
    }
}

#[test]
fn post_edit_outside_corpus() {
    let p = project(Some("outside-corpus"));
    let run = gemini(&p, KB, "post-edit", "after_tool_outside_corpus.json");
    assert_eq!(run.stdout, "{}\n");
    assert_eq!(run.stdout, expected("silent.out"));
}

#[test]
fn post_edit_no_lock_yet() {
    let p = project(Some("payment-terms-limits"));
    std::fs::remove_file(p.kb.join("plumb.lock")).unwrap();
    let run = gemini(&p, KB, "post-edit", "after_tool_replace.json");
    assert_eq!(run.stdout, expected("post_edit_no_lock_yet.out"));
    assert!(
        run.stdout.contains(
            "\"additionalContext\":\"plumb: no lock yet — showing all dependents of this file.\\n"
        ),
        "{}",
        run.stdout
    );
}

#[test]
fn post_edit_input_errors() {
    let p = project(Some("payment-terms-limits"));
    let run = gemini(&p, KB, "post-edit", "not_json.txt");
    assert_eq!(run.stdout, expected("post_edit_not_json.out"));
    let run = gemini(&p, KB, "post-edit", "after_tool_no_file_path.json");
    assert_eq!(run.stdout, expected("post_edit_no_file_path.out"));
    // `tool_input.file_path` not a string: the same input error.
    let h = hook(KB, "gemini", "post-edit");
    let run = run_hook_stdin(
        &p,
        &h,
        r#"{"tool_name":"replace","tool_input":{"file_path":7}}"#,
    );
    assert_eq!(run.stdout, expected("post_edit_no_file_path.out"));
}

#[test]
fn stop_blocks_unresolved() {
    let p = project(Some("payment-terms-limits"));
    let run = gemini(&p, KB, "stop", "after_agent.json");
    assert_eq!(run.stdout, expected("stop_blocks_unresolved.out"));
    assert!(run.written.is_empty(), "a blocked stop writes nothing");
}

#[test]
fn stop_blocks_unescalated_finding() {
    let p = s5("blocked-mixed");
    let run = gemini(&p, &[], "stop", "after_agent.json");
    assert_eq!(run.stdout, expected("stop_blocks_unescalated_finding.out"));
    assert!(
        run.stdout
            .contains("plumb escalate --finding procedures/refunds.md")
    );
    assert!(run.written.is_empty());
}

#[test]
fn stop_allows_complete_writes_lock() {
    let p = project(Some("payment-terms-limits"));
    let changed = "rule-payment-terms#standard-term";
    for (dependent, on, origin) in [
        ("proc-customer-onboarding#terms", changed, None),
        ("proc-invoice-approval#step-1", changed, None),
        ("proc-invoice-approval#step-2", changed, None),
        ("rule-reminders#first-reminder", changed, None),
        // Passed on by the acknowledgement above.
        (
            "proc-dunning#step-1",
            "rule-reminders#first-reminder",
            Some(changed),
        ),
    ] {
        let mut args = vec!["ack", dependent, "--on", on, "--reason", "Reviewed."];
        if let Some(o) = origin {
            args.extend(["--origin", o]);
        }
        let ack = plumb(&args, &p.kb, None, "");
        assert_eq!(ack.code, 0, "{}{}", ack.stdout, ack.stderr);
    }
    let run = gemini(&p, KB, "stop", "after_agent.json");
    assert_eq!(run.stdout, expected("silent.out"));
    assert_eq!(
        run.written.keys().collect::<Vec<_>>(),
        ["kb/plumb.lock", "kb/plumb.snapshot"]
    );
    let check = plumb(&["lock", "--check"], &p.kb, None, "");
    assert_eq!(check.code, 0, "{}", check.stdout);
}

#[test]
fn stop_waiting_on_user() {
    let p = s5("finding-escalated");
    let run = gemini(&p, &[], "stop", "after_agent.json");
    assert_eq!(run.stdout, expected("stop_waiting_on_user.out"));
    assert!(run.written.is_empty(), "waiting on the user writes no lock");
}

#[test]
fn stop_caveat() {
    let p = s5("complete-caveat");
    let run = gemini(&p, &[], "stop", "after_agent.json");
    assert_eq!(run.stdout, expected("stop_caveat.out"));
    assert_eq!(
        run.written.keys().collect::<Vec<_>>(),
        ["plumb.lock", "plumb.snapshot"]
    );
    // Locked now: the caveat is no longer new.
    let run = gemini(&p, &[], "stop", "after_agent.json");
    assert_eq!(run.stdout, "{}\n");
}

/// `stop_hook_active: true` is not read: the existing check decides alone (FR-012).
#[test]
fn stop_continued_still_blocks() {
    let p = project(Some("payment-terms-limits"));
    let run = gemini(&p, KB, "stop", "after_agent_continued.json");
    assert_eq!(run.stdout, expected("stop_blocks_unresolved.out"));
    assert!(run.written.is_empty());
}

#[test]
fn stop_input_error_blocks() {
    let p = project(None);
    let run = gemini(&p, KB, "stop", "not_json.txt");
    assert_eq!(run.stdout, expected("stop_input_error_blocks.out"));
    let run = run_hook_stdin(&p, &hook(KB, "gemini", "stop"), "[]");
    assert_eq!(run.stdout, expected("stop_input_error_blocks.out"));
    assert!(run.written.is_empty());
}

const OLD: &[&str] = &["--root", "kb", "--expect-version", "0.0.1"];
const NOTICE: &str = "plumb: version mismatch — plugin generated for 0.0.1, running 0.1.10; install 0.0.1 or run plumb plugin again.";

#[test]
fn version_mismatch_post_edit() {
    // Silent outcome: the notice alone in `additionalContext`.
    let p = project(Some("outside-corpus"));
    let run = gemini(&p, OLD, "post-edit", "after_tool_outside_corpus.json");
    assert_eq!(run.stdout, expected("version_mismatch_post_edit.out"));
    // With a text: the notice is its first line.
    let p = project(Some("payment-terms-limits"));
    let run = gemini(&p, OLD, "post-edit", "after_tool_replace.json");
    let agent = host_text("gemini", &run.stdout).agent.unwrap();
    let want = host_text("gemini", &expected("post_edit_changed_section.out"))
        .agent
        .unwrap();
    assert_eq!(agent, format!("{NOTICE}\n{want}"));
}

#[test]
fn version_mismatch_stop_silent() {
    let p = project(None);
    let run = gemini(&p, OLD, "stop", "after_agent.json");
    assert_eq!(run.stdout, expected("version_mismatch_stop_silent.out"));
    // A block: the notice is the reason's first line.
    let p = project(Some("payment-terms-limits"));
    let run = gemini(&p, OLD, "stop", "after_agent.json");
    let agent = host_text("gemini", &run.stdout).agent.unwrap();
    let want = host_text("gemini", &expected("stop_blocks_unresolved.out"))
        .agent
        .unwrap();
    assert_eq!(agent, format!("{NOTICE}\n{want}"));
}

/// Working directory `kb/rules` (the payload `cwd` and the process), `CLAUDE_PROJECT_DIR` the
/// repository, relative `--root kb`: the root resolves against `CLAUDE_PROJECT_DIR` (R9).
#[test]
fn root_from_claude_project_dir_in_subdirectory() {
    let p = project(Some("payment-terms-limits"));
    let cwd = p.kb.join("rules");
    let h = |event| Hook {
        global: KB,
        host: "gemini",
        event,
        cwd: Some(&cwd),
        claude_project_dir: Some(&p.root),
    };
    let run = run_hook(&p, &h("post-edit"), &payload("after_tool_replace.json"));
    assert_eq!(run.stdout, expected("post_edit_changed_section.out"));
    let run = run_hook(&p, &h("stop"), &payload("after_agent.json"));
    assert_eq!(run.stdout, expected("stop_blocks_unresolved.out"));
    // A relative `file_path` resolves against the payload `cwd`.
    let stdin = format!(
        "{{\"cwd\":{},\"tool_name\":\"replace\",\"tool_input\":{{\"file_path\":\"payment-terms.md\"}}}}",
        serde_json::to_string(&cwd.to_string_lossy()).unwrap()
    );
    let run = run_hook_stdin(&p, &h("post-edit"), &stdin);
    assert_eq!(run.stdout, expected("post_edit_changed_section.out"));
    // The payload `cwd` decides, not the process working directory (data-model.md HookInput).
    let run = run_hook_stdin(
        &p,
        &Hook {
            cwd: Some(&p.root),
            ..h("post-edit")
        },
        &stdin,
    );
    assert_eq!(run.stdout, expected("post_edit_changed_section.out"));
    // Without `CLAUDE_PROJECT_DIR` the relative root is looked up from `kb/rules` and the
    // error names it.
    let run = run_hook(
        &p,
        &Hook {
            claude_project_dir: None,
            ..h("post-edit")
        },
        &payload("after_tool_replace.json"),
    );
    let agent = host_text("gemini", &run.stdout).agent.unwrap();
    assert!(
        agent.starts_with("plumb: ERROR — impact could not be computed: "),
        "{agent}"
    );
}

/// FR-005: for every outcome the texts Gemini receives equal Claude Code's for the same change
/// and payload (each run on a fresh project).
#[test]
fn text_identical_to_claude() {
    type Setup = fn() -> HostProject;
    let cases: [(&str, Setup, &[&str], &str, &str); 12] = [
        (
            "changed",
            || project(Some("payment-terms-limits")),
            KB,
            "post-edit",
            "after_tool_replace.json",
        ),
        (
            "no lock",
            || {
                let p = project(Some("payment-terms-limits"));
                std::fs::remove_file(p.kb.join("plumb.lock")).unwrap();
                p
            },
            KB,
            "post-edit",
            "after_tool_replace.json",
        ),
        (
            "outside",
            || project(Some("outside-corpus")),
            KB,
            "post-edit",
            "after_tool_outside_corpus.json",
        ),
        (
            "not json",
            || project(None),
            KB,
            "post-edit",
            "not_json.txt",
        ),
        (
            "no file_path",
            || project(None),
            KB,
            "post-edit",
            "after_tool_no_file_path.json",
        ),
        (
            "notice",
            || project(Some("payment-terms-limits")),
            OLD,
            "post-edit",
            "after_tool_replace.json",
        ),
        (
            "blocked",
            || project(Some("payment-terms-limits")),
            KB,
            "stop",
            "after_agent.json",
        ),
        (
            "finding",
            || s5("blocked-mixed"),
            &[],
            "stop",
            "after_agent.json",
        ),
        (
            "waiting",
            || s5("finding-escalated"),
            &[],
            "stop",
            "after_agent.json",
        ),
        (
            "caveat",
            || s5("complete-caveat"),
            &[],
            "stop",
            "after_agent.json",
        ),
        ("stop error", || project(None), KB, "stop", "not_json.txt"),
        (
            "stop notice",
            || project(None),
            OLD,
            "stop",
            "after_agent.json",
        ),
    ];
    for (name, setup, global, event, file) in cases {
        let (pc, pg) = (setup(), setup());
        let c = run_hook(&pc, &hook(global, "claude", event), &payload(file));
        let g = run_hook(&pg, &hook(global, "gemini", event), &payload(file));
        let (tc, tg) = (
            host_text("claude", &c.stdout),
            host_text("gemini", &g.stdout),
        );
        assert_eq!(tg, tc, "{name}");
        if name != "outside" {
            assert_ne!(tg, HostText::default(), "{name}: a text to compare");
        }
        assert_eq!(
            g.written.keys().collect::<Vec<_>>(),
            c.written.keys().collect::<Vec<_>>(),
            "{name}: the same files written"
        );
    }
}

/// The existing 9,000-character cap and truncation line (no documented Gemini limit).
#[test]
fn truncation_cap() {
    let make = || {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        copy_dir(&fixture_dir("hooks/base"), &root);
        copy_dir(&fixture_dir("hooks/changes/large-impact/files"), &root);
        HostProject {
            tmp,
            kb: root.clone(),
            root,
        }
    };
    let (pg, pc) = (make(), make());
    let stdin = |p: &HostProject| {
        serde_json::json!({
            "cwd": p.root,
            "hook_event_name": "AfterTool",
            "tool_name": "replace",
            "tool_input": {"file_path": p.root.join("rules/fees.md")}
        })
        .to_string()
    };
    let g = run_hook_stdin(&pg, &hook(&[], "gemini", "post-edit"), &stdin(&pg));
    let agent = host_text("gemini", &g.stdout).agent.unwrap();
    assert!(agent.chars().count() <= 9_000, "{}", agent.chars().count());
    // 010 FR-027: the pointer line follows the truncation line.
    let lines: Vec<&str> = agent.lines().collect();
    assert_eq!(
        lines[lines.len() - 1],
        "Semantic candidates: `plumb related rule-fees` (skill `discover`)."
    );
    let last = lines[lines.len() - 2];
    assert!(
        last.starts_with("plumb: list truncated, ")
            && last
                .ends_with("more entries omitted. Full list: plumb impact --changed rules/fees.md"),
        "{last}"
    );
    let c = run_hook_stdin(&pc, &hook(&[], "claude", "post-edit"), &stdin(&pc));
    assert_eq!(host_text("claude", &c.stdout).agent.unwrap(), agent);
    // The stop's block reason: capped as well.
    let g = run_hook(
        &pg,
        &hook(&[], "gemini", "stop"),
        &payload("after_agent.json"),
    );
    let reason = host_text("gemini", &g.stdout).agent.unwrap();
    assert!(reason.chars().count() <= 9_000);
    assert!(
        reason
            .lines()
            .last()
            .unwrap()
            .ends_with("more entries omitted. Full list: plumb stale"),
        "{reason}"
    );
}

/// `--format json`: 002's envelope with the payload in `result.output` (data-model.md
/// "Unchanged").
#[test]
fn json_envelope() {
    let json = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    let global = &["--root", "kb", "--format", "json"];
    let p = project(Some("payment-terms-limits"));
    let run = gemini(&p, global, "post-edit", "after_tool_replace.json");
    let v = json(&run.stdout);
    assert_eq!(v["plumb_format"], 1);
    assert_eq!(v["command"], "hook gemini post-edit");
    assert_eq!(v["complete"], true);
    assert_eq!(v["errors"], serde_json::json!([]));
    // `outcome` only for the stop (as 002's `result.claude` envelope).
    assert_eq!(
        v["result"],
        serde_json::json!({
            "output": json(&expected("post_edit_changed_section.out")),
            "truncated": false,
            "omitted": 0
        })
    );
    let run = gemini(&p, global, "stop", "after_agent.json");
    let v = json(&run.stdout);
    assert_eq!(v["command"], "hook gemini stop");
    assert_eq!(v["result"]["outcome"], "blocked");
    assert_eq!(
        v["result"]["output"],
        json(&expected("stop_blocks_unresolved.out"))
    );
    assert!(v["result"].get("claude").is_none(), "{v}");
    // Nothing to say: the `{}` Gemini receives.
    let p = project(Some("outside-corpus"));
    let run = gemini(&p, global, "post-edit", "after_tool_outside_corpus.json");
    assert_eq!(json(&run.stdout)["result"]["output"], serde_json::json!({}));
}
