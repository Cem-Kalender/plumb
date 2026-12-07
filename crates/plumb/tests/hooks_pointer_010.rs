//! 010 T033 (spec US2 scenario 4, FR-027, SC-002; research R11): the post-edit hook of every
//! host ends, per edited document with a usable ID in input order, with the static pointer line
//! ``Semantic candidates: `plumb related <id>` (skill `discover`).``; a file without a usable ID
//! gets no line; the exit code is unchanged; a truncated text keeps its notice before the lines
//! and stays within the cap.
//!
//! The corpus is synthetic and written here: `policies/retention.md` (ID `policy-retention`),
//! `policies/archive.md` (ID `policy-archive`), `notes/scratch.md` (no ID) and
//! `notes/twin-*.md` (the same ID twice, so not usable). The payloads are the recorded ones of
//! `tests/fixtures/hooks/stdin/` and `tests/hosts/*/payloads/` with the edited file filled in.

mod common;

use std::path::{Path, PathBuf};

use common::fixture_dir;
use common::hosts::{Hook, HookRun, HostProject, host_text, plumb, run_hook_stdin};

const CAP: usize = plumb::hook::CAP;

/// The FR-027 line for `id`.
fn pointer(id: &str) -> String {
    format!("Semantic candidates: `plumb related {id}` (skill `discover`).")
}

const SCHEMA: &str = r#"schema_version = 1

[corpus]
include = ["**/*.md"]

[doc_types.policy]
description = "An internal policy."
id_prefix = "policy"
dir = "policies"
[doc_types.policy.fields.title]
description = "Short title."
required = true
kind = "string"

[doc_types.note]
description = "Working notes."
id_prefix = "note"
dir = "notes"
[doc_types.note.fields.title]
description = "Short title."
required = true
kind = "string"

[ref_types.implements]
description = "The source carries out what the target requires."
class = "hard"
"#;

const RETENTION: &str = "---\nid: policy-retention\ntype: policy\ntitle: Retention policy\n---\n\n# Retention policy\n\n## Retention periods\n<!-- plumb:anchor periods -->\n\nRecords stay on tape for seven years, then move to cold storage.\n";

const ARCHIVE: &str = "---\nid: policy-archive\ntype: policy\ntitle: Archive policy\nrefs:\n  implements:\n    - policy-retention#periods\n---\n\n# Archive policy\n\nArchived records are read only.\n";

const SCRATCH: &str =
    "---\ntype: note\ntitle: Scratch notes\n---\n\n# Scratch notes\n\nA file without an ID.\n";

const TWIN: &str =
    "---\nid: note-twin\ntype: note\ntitle: Twin\n---\n\n# Twin\n\nThe same ID twice.\n";

/// A repository with the corpus at `kb/`, locked, then `extra` files written (after the lock)
/// and every file of `edited` changed (a line appended).
fn project(extra: &[(String, String)], edited: &[&str]) -> HostProject {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let kb = root.join("kb");
    let write = |rel: &str, text: &str| {
        let p = kb.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    write("plumb.toml", SCHEMA);
    write("policies/retention.md", RETENTION);
    write("policies/archive.md", ARCHIVE);
    std::fs::create_dir_all(root.join(".git")).unwrap();
    let lock = plumb(&["lock"], &kb, None, "");
    assert_eq!(lock.code, 0, "plumb lock: {}{}", lock.stdout, lock.stderr);
    // An ID-less file would refuse the lock: written after it, as are `extra` files.
    write("notes/scratch.md", SCRATCH);
    for (rel, text) in extra {
        write(rel, text);
    }
    for rel in edited {
        let p = kb.join(rel);
        let mut text = std::fs::read_to_string(&p).unwrap();
        text.push_str("\nA sentence added by the test.\n");
        std::fs::write(p, text).unwrap();
    }
    HostProject { tmp, root, kb }
}

fn hosts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hosts")
}

/// (host output name, `plumb hook` subcommand, payload file) of every post-edit hook (Copilot
/// and Cursor run the Claude Code post-edit hook with their own payload forms, docs/hosts.md).
fn post_edit_hooks() -> Vec<(&'static str, &'static str, PathBuf)> {
    let h = hosts_dir();
    vec![
        (
            "claude",
            "claude",
            fixture_dir("hooks/stdin").join("post-edit.json"),
        ),
        (
            "codex",
            "codex",
            h.join("codex/payloads/post_tool_apply_patch_update.json"),
        ),
        (
            "gemini",
            "gemini",
            h.join("gemini/payloads/after_tool_replace.json"),
        ),
        (
            "claude",
            "claude",
            h.join("copilot/payloads/claude_post_tool_use_with_timestamp.json"),
        ),
        (
            "claude",
            "claude",
            h.join("cursor/payloads/claude_post_edit_from_cursor.json"),
        ),
    ]
}

/// The recorded payload `file` with `kb/<rel>` as the edited file (JSON-escaped).
fn payload(file: &Path, p: &HostProject, rel: &str) -> String {
    let js = |s: &str| {
        let q = serde_json::to_string(s).unwrap();
        q[1..q.len() - 1].to_string()
    };
    let abs = js(&p.kb.join(rel).to_string_lossy());
    let root = js(&p.root.to_string_lossy());
    std::fs::read_to_string(file)
        .unwrap_or_else(|e| panic!("{}: {e}", file.display()))
        .replace("{ROOT}/kb/rules/payment-terms.md", &abs)
        .replace("kb/rules/payment-terms.md", &js(&format!("kb/{rel}")))
        .replace("{FILE_PATH}", &abs)
        .replace("{ROOT}", &root)
        .replace("{CWD}", &root)
        .replace("{TRANSCRIPT}", "transcript.jsonl")
}

/// Run the post-edit hook `host` with `stdin` (global options `--root kb`).
fn run(p: &HostProject, host: &str, stdin: &str) -> HookRun {
    run_hook_stdin(
        p,
        &Hook {
            global: &["--root", "kb"],
            host,
            event: "post-edit",
            cwd: None,
            claude_project_dir: None,
        },
        stdin,
    )
}

/// The agent text of a host's post-edit output.
fn agent_text(name: &str, run: &HookRun) -> Option<String> {
    host_text(name, &run.stdout).agent
}

/// US2-4: an edited document with a usable ID: every host's text ends with the pointer line,
/// once, after the impact text; the hook exits 0 as before, with nothing on stderr.
#[test]
fn every_host_ends_with_the_pointer_line() {
    let p = project(&[], &["policies/retention.md"]);
    let line = pointer("policy-retention");
    for (name, host, file) in post_edit_hooks() {
        let r = run(&p, host, &payload(&file, &p, "policies/retention.md"));
        assert_eq!(r.code, 0, "{}: {}{}", file.display(), r.stdout, r.stderr);
        assert_eq!(r.stderr, "");
        let text = agent_text(name, &r).unwrap_or_else(|| panic!("{}", file.display()));
        assert!(
            text.ends_with(&format!("\n{line}")),
            "{}: {text}",
            file.display()
        );
        assert_eq!(text.matches("Semantic candidates:").count(), 1);
        let before = text.strip_suffix(&format!("\n{line}")).unwrap();
        assert!(
            before.contains("plumb: the edit to policies/retention.md changed"),
            "{before}"
        );
    }
}

/// FR-027: a corpus file without a usable ID (no ID, or an ID declared twice) gets no line; the
/// hook still reports on it.
#[test]
fn a_file_without_a_usable_id_gets_no_line() {
    let twins: Vec<(String, String)> = ["notes/twin-a.md", "notes/twin-b.md"]
        .iter()
        .map(|r| (r.to_string(), TWIN.to_string()))
        .collect();
    for rel in ["notes/scratch.md", "notes/twin-a.md"] {
        let p = project(&twins, &[rel]);
        for (name, host, file) in post_edit_hooks() {
            let r = run(&p, host, &payload(&file, &p, rel));
            assert_eq!(r.code, 0);
            let text = agent_text(name, &r).unwrap_or_default();
            assert!(!text.contains("Semantic candidates:"), "{rel}: {text}");
            assert!(text.contains(rel), "{rel}: {text}");
        }
    }
}

/// R11: an edit of only files outside the corpus stays silent, as in 0.1.7.
#[test]
fn an_edit_outside_the_corpus_stays_silent() {
    let p = project(&[], &[]);
    std::fs::write(p.root.join("outside.md"), "# Outside\n").unwrap();
    for (name, host, file) in post_edit_hooks() {
        let stdin = payload(&file, &p, "../outside.md");
        let r = run(&p, host, &stdin);
        assert_eq!(r.code, 0);
        assert_eq!(
            agent_text(name, &r),
            None,
            "{}: {}",
            file.display(),
            r.stdout
        );
    }
}

/// A Codex patch that edits two documents and an ID-less file: one line per document with a
/// usable ID, in input order, at the end.
#[test]
fn a_patch_gets_one_line_per_document_in_input_order() {
    let edited = [
        "policies/archive.md",
        "notes/scratch.md",
        "policies/retention.md",
    ];
    let p = project(&[], &edited);
    let mut patch = String::from("*** Begin Patch\n");
    for rel in edited {
        patch.push_str(&format!(
            "*** Update File: kb/{rel}\n@@\n+A sentence added by the test.\n"
        ));
    }
    patch.push_str("*** End Patch\n");
    let stdin = serde_json::json!({
        "session_id": "s", "transcript_path": "t", "cwd": p.root.to_string_lossy(),
        "hook_event_name": "PostToolUse", "model": "m", "permission_mode": "default",
        "turn_id": "t1", "tool_name": "apply_patch", "tool_use_id": "c1",
        "tool_input": {"command": patch}, "tool_response": "Success."
    })
    .to_string();
    let r = run(&p, "codex", &stdin);
    assert_eq!(r.code, 0);
    let text = agent_text("codex", &r).unwrap();
    let tail = format!(
        "\n{}\n{}",
        pointer("policy-archive"),
        pointer("policy-retention")
    );
    assert!(text.ends_with(&tail), "{text}");
    assert_eq!(text.matches("Semantic candidates:").count(), 2);
    assert!(text.contains("notes/scratch.md"));
}

/// R11: a text over the cap keeps its truncation notice directly before the pointer line, and
/// the whole text, pointer included, stays within `CAP`.
#[test]
fn a_truncated_text_keeps_the_notice_before_the_line() {
    // 400 dependents of `policy-retention#periods`, each listed by the post-edit hook.
    let extra: Vec<(String, String)> = (0..400)
        .map(|i| {
            (
                format!("notes/dependent-{i:03}.md"),
                format!(
                    "---\nid: note-dependent-{i:03}\ntype: note\ntitle: Dependent {i}\nrefs:\n  implements:\n    - policy-retention#periods\n---\n\n# Dependent {i}\n\nCarries out the retention periods.\n"
                ),
            )
        })
        .collect();
    let p = project(&extra, &["policies/retention.md"]);
    std::fs::remove_file(p.kb.join("plumb.lock")).unwrap();
    let line = pointer("policy-retention");
    for (name, host, file) in post_edit_hooks() {
        let r = run(&p, host, &payload(&file, &p, "policies/retention.md"));
        assert_eq!(r.code, 0);
        let text = agent_text(name, &r).unwrap();
        assert!(
            text.chars().count() <= CAP,
            "{}: {}",
            file.display(),
            text.chars().count()
        );
        let lines: Vec<&str> = text.lines().collect();
        let n = lines.len();
        assert_eq!(lines[n - 1], line, "{}", file.display());
        assert!(
            lines[n - 2].starts_with("plumb: list truncated, "),
            "{}",
            lines[n - 2]
        );
    }
}

/// 002 FR-046: with a version notice, the notice stays first and the pointer last.
#[test]
fn the_version_notice_stays_first() {
    let p = project(&[], &["policies/retention.md"]);
    let stdin = payload(
        &fixture_dir("hooks/stdin").join("post-edit.json"),
        &p,
        "policies/retention.md",
    );
    let r = run_hook_stdin(
        &p,
        &Hook {
            global: &["--root", "kb", "--expect-version", "9.9.9"],
            host: "claude",
            event: "post-edit",
            cwd: None,
            claude_project_dir: None,
        },
        &stdin,
    );
    assert_eq!(r.code, 0);
    let text = agent_text("claude", &r).unwrap();
    assert!(text.starts_with("plumb: version mismatch"), "{text}");
    assert!(
        text.ends_with(&format!("\n{}", pointer("policy-retention"))),
        "{text}"
    );
}

/// FR-027, R11: the tail is bounded. When the pointer lines would take more than a quarter of
/// `CAP`, one line names the command for all of them instead; the whole text stays within `CAP`.
#[test]
fn a_patch_of_many_documents_gets_one_summary_line() {
    // 120 documents, each a dependent of `policy-retention#periods`, all edited by one patch
    // with `policies/retention.md`; no lock, so every dependent is listed. The fixed lines of
    // 121 files alone exceed the budget, so even the cap's final cut is exercised: the summary
    // line still follows it and the total stays within `CAP`.
    let n = 120;
    let notes: Vec<(String, String)> = (0..n)
        .map(|i| {
            (
                format!("notes/edited-{i:03}.md"),
                format!(
                    "---\nid: note-edited-{i:03}\ntype: note\ntitle: Edited {i}\nrefs:\n  implements:\n    - policy-retention#periods\n---\n\n# Edited {i}\n\nCarries out the retention periods.\n"
                ),
            )
        })
        .collect();
    let mut edited: Vec<String> = notes.iter().map(|(r, _)| r.clone()).collect();
    edited.insert(0, "policies/retention.md".to_string());
    let refs: Vec<&str> = edited.iter().map(String::as_str).collect();
    let p = project(&notes, &refs);
    std::fs::remove_file(p.kb.join("plumb.lock")).unwrap();
    let mut patch = String::from("*** Begin Patch\n");
    for rel in &edited {
        patch.push_str(&format!(
            "*** Update File: kb/{rel}\n@@\n+A sentence added by the test.\n"
        ));
    }
    patch.push_str("*** End Patch\n");
    let stdin = serde_json::json!({
        "session_id": "s", "transcript_path": "t", "cwd": p.root.to_string_lossy(),
        "hook_event_name": "PostToolUse", "model": "m", "permission_mode": "default",
        "turn_id": "t1", "tool_name": "apply_patch", "tool_use_id": "c1",
        "tool_input": {"command": patch}, "tool_response": "Success."
    })
    .to_string();
    // The individual lines would exceed the quarter of the cap.
    let lines: usize = edited
        .iter()
        .map(|r| {
            let id = if r.starts_with("policies/") {
                "policy-retention".to_string()
            } else {
                format!("note-{}", &r["notes/".len()..r.len() - 3])
            };
            pointer(&id).chars().count() + 1
        })
        .sum();
    assert!(lines > CAP / 4, "{lines}");
    let r = run(&p, "codex", &stdin);
    assert_eq!(r.code, 0);
    let text = agent_text("codex", &r).unwrap();
    assert!(text.chars().count() <= CAP, "{}", text.chars().count());
    let all: Vec<&str> = text.lines().collect();
    assert_eq!(
        all[all.len() - 1],
        format!(
            "Semantic candidates: `plumb related <id>` for each of the {} edited documents (skill `discover`).",
            n + 1
        )
    );
    assert_eq!(text.matches("Semantic candidates:").count(), 1);
}
