//! Hooks wherever the agent's shell is (002 US5, T058; FR-029, FR-030, FR-032; research R7).
//!
//! The recorded post-edit and stop inputs (`tests/fixtures/hooks/stdin/`) run with the process
//! working directory at the project directory, at the corpus root `kb/` and at `kb/rules/`, with
//! `CLAUDE_PROJECT_DIR` set to the project directory, as Claude Code runs them after the agent
//! ran `cd`. The configuration is `--root kb` (relative to the project directory) or the
//! generated form `--root "${CLAUDE_PROJECT_DIR}/kb"` (absolute once the shell expands it).
//! Every expected output is written by hand from the invoicing fixture
//! (`tests/fixtures/invoicing/`): `rules/retention.md#period` is required by
//! `procedures/archiving.md` step 1 (line 11) only.

mod common;

use std::path::{Path, PathBuf};

use common::{ShuffledLister, fixture_dir};
use plumb::Env;
use plumb::fs::{Lister, WalkdirLister};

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

/// A project directory (canonical, so messages show exactly these paths) holding the invoicing
/// corpus in `kb/`.
fn project() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().canonicalize().unwrap();
    copy_dir(&fixture_dir("invoicing"), &p.join("kb"));
    (dir, p)
}

/// The project with the retention period edited (7 → 5 years), as the agent's Edit left it.
fn edited() -> (tempfile::TempDir, PathBuf) {
    let (d, p) = project();
    let file = p.join("kb/rules/retention.md");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("for 7 years"));
    std::fs::write(&file, text.replace("for 7 years", "for 5 years")).unwrap();
    (d, p)
}

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

/// The recorded hook input with the agent's working directory and edited file filled in.
fn recorded(name: &str, cwd: &Path, file: &Path) -> String {
    let text = std::fs::read_to_string(fixture_dir("hooks/stdin").join(name)).unwrap();
    let js = |v: &str| {
        let q = serde_json::to_string(v).unwrap();
        q[1..q.len() - 1].to_string()
    };
    text.replace("{FILE_PATH}", &js(&s(file)))
        .replace("{CWD}", &js(&s(cwd)))
        .replace("{TRANSCRIPT}", "transcript.jsonl")
        .trim_end()
        .to_string()
}

struct Run<'a> {
    args: &'a [&'a str],
    event: &'a str,
    cwd: &'a Path,
    project_dir: Option<&'a Path>,
    stdin: &'a str,
}

fn run_with(r: &Run<'_>, lister: &dyn Lister, threads: Option<usize>) -> String {
    let env = Env {
        cwd: r.cwd.to_path_buf(),
        lister,
        threads,
        claude_project_dir: r.project_dir.map(Path::to_path_buf),
        home: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb"];
    full.extend_from_slice(r.args);
    full.extend_from_slice(&["hook", "claude", r.event]);
    let code = plumb::run_io(full, &env, &mut r.stdin.as_bytes(), &mut out, &mut err);
    assert_eq!(code, 0, "hooks always exit 0");
    assert!(err.is_empty(), "{}", String::from_utf8_lossy(&err));
    String::from_utf8(out).unwrap()
}

/// stdout of the hook; byte-identical for shuffled listings and 1 or 8 threads.
fn run(r: &Run<'_>) -> String {
    let base = run_with(r, &WalkdirLister, Some(1));
    // The stop hook writes the lock when it passes; repeat runs see the same state only when
    // nothing was written, which is the case for every repeated run below (blocked or errors).
    if !base.is_empty() {
        for (lister, threads) in [
            (&ShuffledLister { seed: 7 } as &dyn Lister, Some(8)),
            (&WalkdirLister as &dyn Lister, Some(8)),
        ] {
            assert_eq!(base, run_with(r, lister, threads), "{:?}", r.args);
        }
    }
    base
}

/// The three working directories of scenario 1 and 2.
fn cwds(p: &Path) -> [PathBuf; 3] {
    [p.to_path_buf(), p.join("kb"), p.join("kb/rules")]
}

/// The configurations: `--root kb` with `CLAUDE_PROJECT_DIR`, the same with `--project-dir`,
/// and the generated `--root "${CLAUDE_PROJECT_DIR}/kb"` as the shell expands it.
fn configs(p: &Path) -> Vec<(Vec<String>, Option<PathBuf>)> {
    vec![
        (vec!["--root".into(), "kb".into()], Some(p.to_path_buf())),
        (
            vec!["--project-dir".into(), s(p), "--root".into(), "kb".into()],
            None,
        ),
        (
            vec!["--root".into(), s(&p.join("kb"))],
            Some(p.to_path_buf()),
        ),
    ]
}

// ---- hand-written expectations ----

/// POST_EDIT and STOP_BLOCK include the old → new text of the retention period (002 US2):
/// lines 3–7 of the section (its heading is rules/retention.md line 9), year on line 5 changed.
const POST_EDIT: &str = concat!(
    "plumb: what changed in rules/retention.md since the last lock (old → new):\n- rule-retention#period: old → new text:\n",
    "  @@ -3,5 +3,5 @@\n   <!-- plumb:requires reg-record-retention#article-2 -->\n   \n  -We keep every issued and received invoice, with its credit notes and payment records, for 7 years\n  +We keep every issued and received invoice, with its credit notes and payment records, for 5 years\n   from the end of the financial year in which it was issued.\n   \n",
    "plumb: the edit to rules/retention.md changed rule-retention, rule-retention#period. 1 direct dependent and 0 transitive dependents to review; update each one that depends on what changed:\ndirect 1 proc-archiving#step-1 (hard) via procedures/archiving.md:11",
    // 003 (contracts/cli.md): the dependents block ends with the declared-only line.
    "\nCovers declared references only; text that names an item without a reference: plumb mentions.",
    "\nplumb: what changed has 1 direct requirement (current text); if the edit contradicts one, ask the user:\ndirect 1 ",
    r"reg-record-retention#article-2 (hard) via rules/retention.md:11 (rule-retention#period requires) — text: ## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n",
    // 010 FR-027: the pointer line for the edited document.
    "\nSemantic candidates: `plumb related rule-retention` (skill `discover`).",
);

const STOP_BLOCK: &str = concat!(
    "plumb: you cannot finish yet.\nFor each unresolved stale dependent below, in this order: (1) update the dependent; (2) acknowledge it only if it still holds, with a true reason: plumb ack <dependent> --on <dependency> --reason \"…\"; (3) if the decision belongs to the user, escalate it with the question for the user: plumb escalate <dependent> --on <dependency> --question \"…\".\n1 unresolved stale dependent: its hard dependency changed since the last lock.\n- proc-archiving#step-1 depends on rule-retention#period (changed): plumb ack proc-archiving#step-1 --on rule-retention#period --reason \"…\" | plumb escalate proc-archiving#step-1 --on rule-retention#period --question \"…\"",
    "\n  rule-retention#period: old → new text:\n  @@ -3,5 +3,5 @@\n   <!-- plumb:requires reg-record-retention#article-2 -->\n   \n  -We keep every issued and received invoice, with its credit notes and payment records, for 7 years\n  +We keep every issued and received invoice, with its credit notes and payment records, for 5 years\n   from the end of the financial year in which it was issued.\n   ",
    "\nThe changed dependencies must stay consistent with their direct requirements (current text):\n- rule-retention#period requires ",
    r"reg-record-retention#article-2 (hard) via rules/retention.md:11 (rule-retention#period requires) — text: ## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n",
);

fn post_edit_output(context: &str) -> String {
    format!(
        "{}\n",
        serde_json::json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": context}})
    )
}

fn block_output(reason: &str) -> String {
    format!(
        "{}\n",
        serde_json::json!({"decision": "block", "reason": reason})
    )
}

/// Scenario 1: the post-edit hook reports the edit's impact from the project directory, the
/// corpus root and a directory below it, byte-identically, for every configuration.
#[test]
fn post_edit_is_the_same_from_every_working_directory() {
    let (_d, p) = edited();
    let file = p.join("kb/rules/retention.md");
    for (args, project_dir) in configs(&p) {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        for cwd in cwds(&p) {
            let stdin = recorded("post-edit.json", &cwd, &file);
            let out = run(&Run {
                args: &args,
                event: "post-edit",
                cwd: &cwd,
                project_dir: project_dir.as_deref(),
                stdin: &stdin,
            });
            assert_eq!(out, post_edit_output(POST_EDIT), "{args:?} from {cwd:?}");
        }
    }
}

/// A relative `file_path` in the hook input is relative to the agent's working directory.
#[test]
fn post_edit_with_a_relative_file_path_from_below_the_root() {
    let (_d, p) = edited();
    let cwd = p.join("kb/rules");
    let stdin = recorded("post-edit.json", &cwd, Path::new("retention.md"));
    let out = run(&Run {
        args: &["--root", "kb"],
        event: "post-edit",
        cwd: &cwd,
        project_dir: Some(&p),
        stdin: &stdin,
    });
    assert_eq!(out, post_edit_output(POST_EDIT));
}

/// Scenario 2: the stop hook checks the same corpus and reaches the same decision from every
/// working directory; the block names the open item (FR-032).
#[test]
fn stop_blocks_the_same_from_every_working_directory() {
    let (_d, p) = edited();
    let lock = std::fs::read_to_string(p.join("kb/plumb.lock")).unwrap();
    for (args, project_dir) in configs(&p) {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        for cwd in cwds(&p) {
            let stdin = recorded("stop.json", &cwd, Path::new(""));
            let out = run(&Run {
                args: &args,
                event: "stop",
                cwd: &cwd,
                project_dir: project_dir.as_deref(),
                stdin: &stdin,
            });
            assert_eq!(out, block_output(STOP_BLOCK), "{args:?} from {cwd:?}");
        }
    }
    // A block never writes the lock.
    assert_eq!(
        std::fs::read_to_string(p.join("kb/plumb.lock")).unwrap(),
        lock
    );
}

/// The eval failure: the agent ran `cd kb`, then tried to finish with nothing open. The stop
/// hook (cwd `<project>/kb`, `CLAUDE_PROJECT_DIR=<project>`, `--root kb`) must print nothing,
/// so the agent's final report stays, and must lock (FR-032, scenario 5).
#[test]
fn stop_after_cd_kb_with_nothing_open_prints_nothing() {
    let (_d, p) = project();
    let kb = p.join("kb");
    let lock_before = std::fs::read_to_string(kb.join("plumb.lock")).unwrap();
    let stdin = recorded("stop.json", &kb, Path::new(""));
    let out = run(&Run {
        args: &["--root", "kb"],
        event: "stop",
        cwd: &kb,
        project_dir: Some(&p),
        stdin: &stdin,
    });
    assert_eq!(out, "");
    // The lock was rewritten with the same content (nothing changed since it was made).
    assert_eq!(
        std::fs::read_to_string(kb.join("plumb.lock")).unwrap(),
        lock_before
    );
}

/// A complete outcome blocks never: the agent edits, acknowledges the one open dependent from
/// inside `kb/rules`, and finishes from there; the hook prints nothing and records the new state.
#[test]
fn stop_after_resolving_from_below_the_root_prints_nothing_and_locks() {
    let (_d, p) = edited();
    let cwd = p.join("kb/rules");
    let common::Output { code, stdout, .. } = common::run_cli(
        &[
            "ack",
            "proc-archiving#step-1",
            "--on",
            "rule-retention#period",
            "--reason",
            "the archive retention is set from the rule's period",
        ],
        &cwd,
        &WalkdirLister,
        None,
    );
    assert_eq!(code, 0, "{stdout}");
    let lock_before = std::fs::read_to_string(p.join("kb/plumb.lock")).unwrap();
    for cwd in cwds(&p) {
        let stdin = recorded("stop.json", &cwd, Path::new(""));
        let out = run(&Run {
            args: &["--root", "kb"],
            event: "stop",
            cwd: &cwd,
            project_dir: Some(&p),
            stdin: &stdin,
        });
        assert_eq!(out, "", "from {cwd:?}");
    }
    let lock_after = std::fs::read_to_string(p.join("kb/plumb.lock")).unwrap();
    assert_ne!(lock_after, lock_before, "the stop hook locks the new state");
    // The new lock holds the edited period's fingerprint: nothing is stale any more.
    let out = common::run_cli(&["stale"], &p.join("kb"), &WalkdirLister, None);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

/// Without `CLAUDE_PROJECT_DIR` (or `--project-dir`), a relative root resolves against the
/// working directory; after `cd kb` that is wrong, and the error says so, names the working
/// directory, the root as given and as resolved, and the fix. The block names the error
/// (FR-032), never an empty reason.
#[test]
fn without_a_project_directory_the_fallback_is_stated() {
    let (_d, p) = edited();
    let kb = p.join("kb");
    let file = kb.join("rules/retention.md");
    let message = format!(
        "error (no-corpus): no plumb.toml in --root `kb`, resolved against the working directory `{}` (no project directory: neither --project-dir nor CLAUDE_PROJECT_DIR is set) to `{}`; pass --root the directory that contains plumb.toml as an absolute path, such as \"${{CLAUDE_PROJECT_DIR}}/<dir>\" in the hook command; to set plumb up here, run `plumb skill onboard` for the steps and `plumb init` for a draft schema (MCP: the `skill` tool)",
        s(&kb),
        s(&kb.join("kb"))
    );
    let stdin = recorded("post-edit.json", &kb, &file);
    let out = run(&Run {
        args: &["--root", "kb"],
        event: "post-edit",
        cwd: &kb,
        project_dir: None,
        stdin: &stdin,
    });
    assert_eq!(
        out,
        post_edit_output(&format!(
            "plumb: ERROR — impact could not be computed: {message}"
        ))
    );
    let stdin = recorded("stop.json", &kb, Path::new(""));
    let out = run(&Run {
        args: &["--root", "kb"],
        event: "stop",
        cwd: &kb,
        project_dir: None,
        stdin: &stdin,
    });
    assert_eq!(
        out,
        block_output(&format!(
            "plumb could not check completion: {message}. Fix the error; the stop stays blocked until plumb can check completion."
        ))
    );
    // JSON: the working directory and the resolved root as fields too.
    let out = run(&Run {
        args: &["--format", "json", "--root", "kb"],
        event: "stop",
        cwd: &kb,
        project_dir: None,
        stdin: &stdin,
    });
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["complete"], false);
    assert_eq!(v["errors"][0]["kind"], "no-corpus");
    assert_eq!(v["errors"][0]["cwd"], s(&kb));
    assert_eq!(v["errors"][0]["resolved"], s(&kb.join("kb")));
    // From the project directory the same configuration happens to work.
    let stdin = recorded("stop.json", &p, Path::new(""));
    let out = run(&Run {
        args: &["--root", "kb"],
        event: "stop",
        cwd: &p,
        project_dir: None,
        stdin: &stdin,
    });
    assert_eq!(out, block_output(STOP_BLOCK));
}

/// A project directory that does not hold the root: the error names the working directory as
/// well as the project directory it resolved against.
#[test]
fn wrong_project_directory_names_both_directories() {
    let (_d, p) = edited();
    let kb = p.join("kb");
    let other = p.join("kb/rules");
    let stdin = recorded("stop.json", &kb, Path::new(""));
    let out = run(&Run {
        args: &["--root", "kb"],
        event: "stop",
        cwd: &kb,
        project_dir: Some(&other),
        stdin: &stdin,
    });
    assert_eq!(
        out,
        block_output(&format!(
            "plumb could not check completion: error (no-corpus): no plumb.toml in --root `kb`, resolved against the project directory `{}` (CLAUDE_PROJECT_DIR) to `{}` (working directory `{}`); pass --root the directory that contains plumb.toml (relative to the project directory, or absolute); to set plumb up here, run `plumb skill onboard` for the steps and `plumb init` for a draft schema (MCP: the `skill` tool). Fix the error; the stop stays blocked until plumb can check completion.",
            s(&other),
            s(&other.join("kb")),
            s(&kb)
        ))
    );
}

/// The shell words of a hook command, with `${CLAUDE_PROJECT_DIR}` expanded as the shell Claude
/// Code runs hooks in does (enough for the example: plain words and double quotes).
fn shell_words(command: &str, project: &Path) -> Vec<String> {
    let expanded = command.replace("${CLAUDE_PROJECT_DIR}", &s(project));
    let mut words = Vec::new();
    let (mut word, mut quoted, mut any) = (String::new(), false, false);
    for c in expanded.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            ' ' if !quoted => {
                if any {
                    words.push(std::mem::take(&mut word));
                    any = false;
                }
            }
            c => {
                word.push(c);
                any = true;
            }
        }
    }
    assert!(!quoted, "unbalanced quotes in {command}");
    if any {
        words.push(word);
    }
    words
}

/// FR-033: the documented example configuration (`examples/claude-code/settings.json`) works
/// from any working directory inside the project: the same outputs as above.
#[test]
fn example_configuration_works_from_every_working_directory() {
    let settings: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/claude-code/settings.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let command = |event: &str| {
        settings["hooks"][event][0]["hooks"][0]["command"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (_d, p) = edited();
    let file = p.join("kb/rules/retention.md");
    for (event, input, expected) in [
        ("PostToolUse", "post-edit.json", post_edit_output(POST_EDIT)),
        ("Stop", "stop.json", block_output(STOP_BLOCK)),
    ] {
        let words = shell_words(&command(event), &p);
        assert_eq!(words[0], "plumb");
        // The words before `hook claude <event>` are the global options.
        let at = words.iter().position(|w| w == "hook").unwrap();
        let args: Vec<&str> = words[1..at].iter().map(String::as_str).collect();
        let hook_event = words[at + 2].as_str();
        for cwd in cwds(&p) {
            let stdin = recorded(input, &cwd, &file);
            let out = run(&Run {
                args: &args,
                event: hook_event,
                cwd: &cwd,
                project_dir: Some(&p),
                stdin: &stdin,
            });
            assert_eq!(out, expected, "{event} from {cwd:?}");
        }
    }
}
