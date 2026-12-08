//! Claude Code hook adapters (T085, T087): golden outputs for post-edit and stop, the error
//! paths (always exit 0, never fail open), truncation, the no-lock fallback, `--format json`,
//! and determinism. Inputs are the recorded hook JSON in `tests/fixtures/hooks/stdin/`; stdin is
//! an in-memory buffer, so no test can block on it.

mod common;

use std::path::Path;

use common::{ShuffledLister, fixture_dir};
use plumb::Env;
use plumb::fs::{Lister, WalkdirLister};

const CAP: usize = 9_000;

/// 003 (contracts/cli.md "plumb hook claude post-edit"): the line that ends the dependents
/// block.
const DECLARED_ONLY: &str =
    "Covers declared references only; text that names an item without a reference: plumb mentions.";

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str], cwd: &Path, stdin: &str, lister: &dyn Lister, threads: Option<usize>) -> Out {
    let env = Env {
        cwd: cwd.to_path_buf(),
        lister,
        threads,
        claude_project_dir: None,
        home: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb"];
    full.extend_from_slice(args);
    let code = plumb::run_io(full, &env, &mut stdin.as_bytes(), &mut out, &mut err);
    Out {
        code,
        stdout: String::from_utf8(out).unwrap(),
        stderr: String::from_utf8(err).unwrap(),
    }
}

fn hook(event: &str, cwd: &Path, stdin: &str) -> Out {
    let out = run(&["hook", "claude", event], cwd, stdin, &WalkdirLister, None);
    assert_eq!(
        out.code, 0,
        "hooks always exit 0: {}{}",
        out.stdout, out.stderr
    );
    out
}

fn copy_dir(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            std::fs::create_dir_all(&target).unwrap();
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

/// A temporary copy of `<fixture>/base` with `changes/<overlay>/files` laid over it.
fn corpus(fixture: &str, overlay: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir(fixture).join("base"), dir.path());
    if let Some(o) = overlay {
        copy_dir(
            &fixture_dir(fixture).join("changes").join(o).join("files"),
            dir.path(),
        );
    }
    dir
}

/// A recorded hook input with its placeholders filled in.
fn stdin(name: &str, cwd: &Path, file: &str) -> String {
    let text = std::fs::read_to_string(fixture_dir("hooks/stdin").join(name)).unwrap();
    let js = |s: &str| serde_json::to_string(s).unwrap();
    let strip = |s: String| s[1..s.len() - 1].to_string();
    text.replace("{FILE_PATH}", &strip(js(file)))
        .replace("{CWD}", &strip(js(&cwd.to_string_lossy())))
        .replace("{TRANSCRIPT}", "transcript.jsonl")
        .trim_end()
        .to_string()
}

fn abs(dir: &Path, rel: &str) -> String {
    dir.join(rel).to_string_lossy().into_owned()
}

fn context(out: &Out) -> String {
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PostToolUse");
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .to_string()
}

/// 010 FR-027 (research R11): `ctx` ends with the pointer line for the edited document `id`;
/// returns the text before it (the 0.1.7 text, capped with room for the line). The whole text,
/// the line included, stays within the cap.
fn before_pointer(ctx: &str, id: &str) -> String {
    assert!(ctx.chars().count() <= CAP, "{}", ctx.chars().count());
    let line = format!("\nSemantic candidates: `plumb related {id}` (skill `discover`).");
    ctx.strip_suffix(&line)
        .unwrap_or_else(|| panic!("no pointer line for {id}: {ctx}"))
        .to_string()
}

fn reason(out: &Out) -> String {
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["decision"], "block", "{}", out.stdout);
    v["reason"].as_str().unwrap().to_string()
}

/// The committed fixture locks are exactly what plumb writes for `base/`; set
/// `PLUMB_REGENERATE_FIXTURE_LOCKS=1` to rewrite them after a deliberate change.
#[test]
fn fixture_locks_are_current() {
    for fixture in ["hooks", "hooks-broken"] {
        let base = fixture_dir(fixture).join("base");
        let corpus = plumb::fs::load_corpus(&base, &WalkdirLister).unwrap();
        let want = plumb_core::lockfile::render(&corpus);
        if std::env::var_os("PLUMB_REGENERATE_FIXTURE_LOCKS").is_some() {
            std::fs::write(base.join("plumb.lock"), &want).unwrap();
        }
        let have = std::fs::read_to_string(base.join("plumb.lock")).unwrap();
        assert_eq!(have, want, "{fixture}/base/plumb.lock is out of date");
    }
}

// ---- post-edit ----

#[test]
fn post_edit_small_impact() {
    let dir = corpus("hooks", Some("small-impact"));
    let file = abs(dir.path(), "rules/payment-terms.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    insta::assert_snapshot!("post_edit_small", ctx);
    assert!(ctx.contains("proc-approval#step-1") && ctx.contains("proc-archive"));
    assert!(
        !ctx.contains("rules/legacy.md"),
        "untouched findings are not shown"
    );
}

#[test]
fn post_edit_backslash_path_is_the_same() {
    let dir = corpus("hooks", Some("small-impact"));
    let file = abs(dir.path(), "rules/payment-terms.md");
    let normal = hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    );
    let back = hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file.replace('/', "\\")),
    );
    assert_eq!(normal.stdout, back.stdout);
    // A relative path with backslashes, from the working directory.
    let rel = hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), "rules\\payment-terms.md"),
    );
    assert_eq!(normal.stdout, rel.stdout);
}

#[test]
fn post_edit_truncated() {
    let dir = corpus("hooks", Some("large-impact"));
    let file = abs(dir.path(), "rules/fees.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    let ctx = before_pointer(&ctx, "rule-fees");
    assert!(ctx.chars().count() <= CAP, "{}", ctx.chars().count());
    let last = ctx.lines().last().unwrap();
    let shown = ctx.lines().filter(|l| l.starts_with("direct ")).count();
    assert!(shown > 0 && shown < 150, "{shown}");
    assert_eq!(
        last,
        format!(
            "plumb: list truncated, {} more entries omitted. Full list: plumb impact --changed rules/fees.md",
            150 - shown
        )
    );
    insta::assert_snapshot!(
        "post_edit_truncated_tail",
        ctx.lines().rev().take(3).collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn post_edit_outside_corpus_prints_nothing() {
    let dir = corpus("hooks", Some("small-impact"));
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::create_dir_all(dir.path().join("drafts")).unwrap();
    std::fs::write(dir.path().join("drafts/idea.md"), "# Idea\n").unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::write(elsewhere.path().join("notes.md"), "# Notes\n").unwrap();
    for file in [
        abs(dir.path(), "src/main.rs"),
        abs(dir.path(), "drafts/idea.md"),
        abs(elsewhere.path(), "notes.md"),
        "../outside.md".to_string(),
    ] {
        let out = hook(
            "post-edit",
            dir.path(),
            &stdin("post-edit.json", dir.path(), &file),
        );
        assert_eq!(out.stdout, "", "{file}");
    }
}

#[test]
fn post_edit_without_lock_shows_all_dependents() {
    let dir = corpus("hooks", Some("small-impact"));
    std::fs::remove_file(dir.path().join("plumb.lock")).unwrap();
    let file = abs(dir.path(), "rules/payment-terms.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    assert!(
        ctx.starts_with("plumb: no lock yet — showing all dependents of this file.\n"),
        "{ctx}"
    );
    insta::assert_snapshot!("post_edit_no_lock", ctx);
}

#[test]
fn post_edit_error_paths_report_in_the_context() {
    const ERR: &str = "plumb: ERROR — impact could not be computed: ";
    // Invalid plumb.toml.
    let dir = corpus("hooks", Some("invalid-schema"));
    let file = abs(dir.path(), "rules/payment-terms.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    assert!(ctx.starts_with(ERR), "{ctx}");
    // An unreadable corpus file (not UTF-8).
    let dir = corpus("hooks", Some("small-impact"));
    std::fs::write(
        dir.path().join("rules/audit.md"),
        b"---\nid: rule-audit\xff\n---\n",
    )
    .unwrap();
    let file = abs(dir.path(), "rules/payment-terms.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    assert!(
        ctx.starts_with(ERR) && ctx.contains("rules/audit.md"),
        "{ctx}"
    );
    // No plumb.toml found.
    let empty = tempfile::tempdir().unwrap();
    let file = abs(empty.path(), "a.md");
    let ctx = context(&hook(
        "post-edit",
        empty.path(),
        &stdin("post-edit.json", empty.path(), &file),
    ));
    assert!(ctx.starts_with(ERR) && ctx.contains("plumb.toml"), "{ctx}");
    // Hook input that is not JSON.
    let ctx = context(&hook("post-edit", dir.path(), "not json"));
    assert!(ctx.starts_with(ERR), "{ctx}");
}

#[test]
fn post_edit_findings_come_first() {
    let dir = corpus("hooks-broken", Some("edit-with-findings"));
    let file = abs(dir.path(), "rules/payment-terms.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    let finding = ctx.find("ref.unknown-target").expect("finding shown");
    let entry = ctx.find("\ndirect ").expect("impact shown");
    assert!(finding < entry, "{ctx}");
    insta::assert_snapshot!("post_edit_findings", ctx);
}

// ---- stop ----

/// The pair options in FR-011 order (002: escalation replaces 001's "report to the user").
const OPTIONS: [&str; 3] = [
    "(1) update the dependent",
    "(2) acknowledge it only if it still holds, with a true reason: plumb ack <dependent> --on <dependency> --reason \"…\"",
    "(3) if the decision belongs to the user, escalate it with the question for the user: plumb escalate <dependent> --on <dependency> --question \"…\"",
];

#[test]
fn stop_blocks_with_three_options() {
    let dir = corpus("hooks", Some("small-impact"));
    let lock_before = std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap();
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    for o in OPTIONS {
        assert!(r.contains(o), "missing option {o:?}: {r}");
    }
    assert!(!r.contains("report"), "{r}");
    assert!(r.contains("proc-approval#step-1") && r.contains("proc-archive"));
    assert!(
        !r.contains("rules/legacy.md"),
        "untouched findings never block"
    );
    insta::assert_snapshot!("stop_block", r);
    // stop_hook_active: still blocks, with the same reason.
    let active = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop-active.json", dir.path(), ""),
    ));
    assert_eq!(active, r);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap(),
        lock_before,
        "a blocked stop never writes the lock"
    );
}

#[test]
fn stop_truncated_block() {
    let dir = corpus("hooks", Some("large-impact"));
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    assert!(r.chars().count() <= CAP);
    for o in OPTIONS {
        assert!(r.contains(o), "options survive truncation: {o:?}");
    }
    let shown = r
        .lines()
        .filter(|l| l.starts_with("- proc-fee-check-"))
        .count();
    let last = r.lines().last().unwrap();
    assert_eq!(
        last,
        format!(
            "plumb: list truncated, {} more entries omitted. Full list: plumb stale",
            150 - shown
        )
    );
}

#[test]
fn stop_passes_and_writes_the_lock() {
    let dir = corpus("hooks", Some("small-impact"));
    for dependent in ["proc-approval#step-1", "proc-archive"] {
        let dependency = if dependent == "proc-archive" {
            "rule-payment-terms"
        } else {
            "rule-payment-terms#limits"
        };
        let out = run(
            &[
                "ack",
                dependent,
                "--on",
                dependency,
                "--reason",
                "Reviewed.",
            ],
            dir.path(),
            "",
            &WalkdirLister,
            None,
        );
        assert_eq!(out.code, 0, "{}", out.stdout);
    }
    let before = std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap();
    let out = hook("stop", dir.path(), &stdin("stop.json", dir.path(), ""));
    assert_eq!(out.stdout, "", "a passing stop prints nothing");
    let after = std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap();
    assert_ne!(before, after, "the lock was updated");
    let check = run(&["lock", "--check"], dir.path(), "", &WalkdirLister, None);
    assert_eq!(check.code, 0);
    // The pre-existing finding in an untouched file did not block, and validate still fails.
    let v = run(&["validate"], dir.path(), "", &WalkdirLister, None);
    assert_eq!(v.code, 1);
    assert!(v.stdout.contains("rules/legacy.md"));
}

#[test]
fn stop_blocks_on_findings_in_touched_files() {
    let dir = corpus("hooks-broken", Some("edit-with-findings"));
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    for o in OPTIONS {
        assert!(r.contains(o));
    }
    assert!(r.contains("ref.unknown-target") && r.contains("proc-approval#step-1"));
    insta::assert_snapshot!("stop_block_findings", r);
}

#[test]
fn stop_error_paths_block() {
    let prefix = "plumb could not check completion: ";
    let suffix = ". Fix the error; the stop stays blocked until plumb can check completion.";
    let check = |dir: &Path, stdin_text: &str, needle: &str| {
        let r = reason(&hook("stop", dir, stdin_text));
        assert!(r.starts_with(prefix) && r.ends_with(suffix), "{r}");
        assert!(r.contains(needle), "{needle}: {r}");
    };
    let dir = corpus("hooks", Some("invalid-schema"));
    check(
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
        "plumb.toml",
    );
    let dir = corpus("hooks", None);
    std::fs::write(dir.path().join("rules/audit.md"), b"---\nid: x\xff\n---\n").unwrap();
    check(
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
        "rules/audit.md",
    );
    let empty = tempfile::tempdir().unwrap();
    check(
        empty.path(),
        &stdin("stop.json", empty.path(), ""),
        "plumb.toml",
    );
    let dir = corpus("hooks", None);
    check(dir.path(), "{", "hook input");
}

#[test]
fn stop_without_lock_uses_the_lock_rule() {
    // No committed lock: nothing is stale, every file is touched, so the pre-existing finding
    // blocks (the same rule as `plumb lock`).
    let dir = corpus("hooks", None);
    std::fs::remove_file(dir.path().join("plumb.lock")).unwrap();
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    assert!(r.contains("rules/legacy.md"), "{r}");
    assert!(!dir.path().join("plumb.lock").exists());
}

#[test]
fn root_flag_from_the_project_directory() {
    let project = tempfile::tempdir().unwrap();
    let kb = project.path().join("kb");
    std::fs::create_dir_all(&kb).unwrap();
    copy_dir(&fixture_dir("hooks/base"), &kb);
    copy_dir(&fixture_dir("hooks/changes/small-impact/files"), &kb);
    let file = abs(&kb, "rules/payment-terms.md");
    let out = run(
        &["--root", "kb", "hook", "claude", "post-edit"],
        project.path(),
        &stdin("post-edit.json", project.path(), &file),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0);
    assert!(context(&out).contains("proc-approval#step-1"));
}

// ---- --format json ----

#[test]
fn json_envelopes() {
    let dir = corpus("hooks", Some("large-impact"));
    let file = abs(dir.path(), "rules/fees.md");
    let out = run(
        &["--format", "json", "hook", "claude", "post-edit"],
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["command"], "hook claude post-edit");
    assert_eq!(v["result"]["truncated"], true);
    let omitted = v["result"]["omitted"].as_u64().unwrap();
    assert!(omitted > 0);
    let ctx = v["result"]["claude"]["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    let ctx = before_pointer(ctx, "rule-fees");
    assert!(ctx.ends_with(&format!(
        "{omitted} more entries omitted. Full list: plumb impact --changed rules/fees.md"
    )));

    let small = corpus("hooks", Some("small-impact"));
    let out = run(
        &["--format", "json", "hook", "claude", "stop"],
        small.path(),
        &stdin("stop.json", small.path(), ""),
        &WalkdirLister,
        None,
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["command"], "hook claude stop");
    assert_eq!(v["result"]["truncated"], false);
    assert_eq!(v["result"]["omitted"], 0);
    assert_eq!(v["result"]["claude"]["decision"], "block");
    insta::assert_snapshot!("stop_json", out.stdout);

    // Nothing to say (outside the corpus): `claude` is null.
    let out = run(
        &["--format", "json", "hook", "claude", "post-edit"],
        small.path(),
        &stdin("post-edit.json", small.path(), "src/main.rs"),
        &WalkdirLister,
        None,
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["claude"], serde_json::Value::Null);
}

// ---- determinism (T087) ----

/// Each adapter, on identical copies, under shuffled listings and 1/8 threads: byte-identical
/// output and (for a passing stop) byte-identical written locks.
#[test]
fn adapters_are_deterministic() {
    let cases: [(&str, Option<&str>, &str, &str, &str); 4] = [
        (
            "hooks",
            Some("small-impact"),
            "post-edit",
            "post-edit.json",
            "rules/payment-terms.md",
        ),
        (
            "hooks",
            Some("large-impact"),
            "post-edit",
            "post-edit.json",
            "rules/fees.md",
        ),
        ("hooks", Some("large-impact"), "stop", "stop.json", ""),
        ("hooks", None, "stop", "stop.json", ""),
    ];
    for (fixture, overlay, event, input, file) in cases {
        for fmt in ["text", "json"] {
            let mut seen: Vec<(i32, String, String)> = Vec::new();
            for (seed, threads) in [(0u64, 1usize), (0x9e37_79b9, 8), (42, 1), (0, 8)] {
                let dir = corpus(fixture, overlay);
                let file = if file.is_empty() {
                    String::new()
                } else {
                    abs(dir.path(), file)
                };
                let text = stdin(input, dir.path(), &file);
                let args = ["--format", fmt, "hook", "claude", event];
                let out = if seed == 0 {
                    run(&args, dir.path(), &text, &WalkdirLister, Some(threads))
                } else {
                    run(
                        &args,
                        dir.path(),
                        &text,
                        &ShuffledLister { seed },
                        Some(threads),
                    )
                };
                let lock = std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap();
                seen.push((
                    out.code,
                    out.stdout.replace(&*dir.path().to_string_lossy(), "<dir>"),
                    lock,
                ));
            }
            assert!(
                seen.windows(2).all(|w| w[0] == w[1]),
                "{event} {overlay:?} {fmt}"
            );
        }
    }
}

// ---- the cap holds for every output (review round 1, F1/F1b) ----

/// The notice at the end of a truncated text, parsed: (omitted, full-list command).
fn notice(text: &str) -> Option<(usize, String)> {
    let last = text.lines().last()?;
    let rest = last.strip_prefix("plumb: list truncated, ")?;
    let (n, rest) = rest
        .split_once(" more entries omitted. Full list: ")
        .or_else(|| rest.split_once(" more entry omitted. Full list: "))?;
    Some((n.parse().ok()?, rest.to_string()))
}

/// F1: 200 malformed-target markers in the edited file. Findings are entries, so the context
/// stays under the cap and the notice counts exactly the findings not shown.
#[test]
fn post_edit_many_findings_in_the_edited_file() {
    let dir = corpus("hooks", None);
    let p = dir.path().join("rules/payment-terms.md");
    let mut text = std::fs::read_to_string(&p).unwrap();
    for n in 0..200 {
        text.push_str(&format!("\n<!-- plumb:requires rule-nope-{n} -->\n"));
    }
    std::fs::write(&p, text).unwrap();
    let v = run(
        &["--format", "json", "validate"],
        dir.path(),
        "",
        &WalkdirLister,
        None,
    );
    let v: serde_json::Value = serde_json::from_str(&v.stdout).unwrap();
    let total = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["path"] == "rules/payment-terms.md")
        .count();
    assert!(total >= 200, "{total}");
    let file = abs(dir.path(), "rules/payment-terms.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    let ctx = before_pointer(&ctx, "rule-payment-terms");
    assert!(ctx.chars().count() <= CAP, "{} chars", ctx.chars().count());
    let shown = ctx
        .lines()
        .filter(|l| l.starts_with("rules/payment-terms.md:"))
        .count();
    let (omitted, command) = notice(&ctx).expect("truncation notice");
    assert_eq!(omitted, total - shown, "{ctx}");
    assert!(command.contains("plumb validate"), "{command}");
}

/// F1b: 150 unreadable files. Each input error is an entry, in post-edit and in stop.
#[test]
fn error_paths_with_many_input_errors_stay_under_the_cap() {
    let dir = corpus("hooks", Some("small-impact"));
    for e in std::fs::read_dir(dir.path().join("procedures/bulk")).unwrap() {
        let p = e.unwrap().path();
        let mut bytes = std::fs::read(&p).unwrap();
        bytes.push(0xff);
        std::fs::write(&p, bytes).unwrap();
    }
    let file = abs(dir.path(), "rules/payment-terms.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    assert!(
        ctx.starts_with("plumb: ERROR — impact could not be computed:"),
        "{ctx}"
    );
    assert!(ctx.chars().count() <= CAP, "{} chars", ctx.chars().count());
    let shown = ctx
        .lines()
        .filter(|l| l.contains("procedures/bulk/"))
        .count();
    let (omitted, command) = notice(&ctx).expect("truncation notice");
    assert_eq!(omitted, 150 - shown);
    assert_eq!(command, "plumb validate");

    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    assert!(r.starts_with("plumb could not check completion: "), "{r}");
    assert!(r.contains("Fix the error"), "{r}");
    assert!(r.chars().count() <= CAP, "{} chars", r.chars().count());
    let shown = r.lines().filter(|l| l.contains("procedures/bulk/")).count();
    let (omitted, _) = notice(&r).expect("truncation notice");
    assert_eq!(omitted, 150 - shown);
}

// ---- 002 US2: old → new text in both hooks (T036) ----

const RATE_DIFF: &str = "  @@ -2,5 +2,5 @@
   <!-- plumb:anchor rate -->
   
  -Overdue amounts bear interest at 8% per year.
  +Overdue amounts bear interest at 10% per year.
   Interest is calculated daily.
   ";

/// Story 2 scenario 2: the post-edit hook shows what the edit changed, old → new.
#[test]
fn post_edit_shows_old_and_new_text() {
    let dir = corpus("snapshot-basic", Some("rate-10"));
    let file = abs(dir.path(), "rules/late-interest.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    let ctx = before_pointer(&ctx, "rule-late-interest");
    assert_eq!(
        ctx,
        format!(
            "plumb: what changed in rules/late-interest.md since the last lock (old → new):
- rule-late-interest#rate: old → new text:
{RATE_DIFF}
plumb: the edit to rules/late-interest.md changed rule-late-interest, rule-late-interest#rate. 1 direct dependent and 0 transitive dependents to review; update each one that depends on what changed:
direct 1 proc-dunning#step-2 (hard) via procedures/dunning.md:10
{DECLARED_ONLY}"
        )
    );
}

/// Story 2 scenario 2: the stop hook shows the same old → new text per unresolved pair.
#[test]
fn stop_shows_old_and_new_text() {
    let dir = corpus("snapshot-basic", Some("rate-10"));
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    assert_eq!(
        r,
        format!(
            "plumb: you cannot finish yet.
For each unresolved stale dependent below, in this order: (1) update the dependent; (2) acknowledge it only if it still holds, with a true reason: plumb ack <dependent> --on <dependency> --reason \"…\"; (3) if the decision belongs to the user, escalate it with the question for the user: plumb escalate <dependent> --on <dependency> --question \"…\".
1 unresolved stale dependent: its hard dependency changed since the last lock.
- proc-dunning#step-2 depends on rule-late-interest#rate (changed): plumb ack proc-dunning#step-2 --on rule-late-interest#rate --reason \"…\" | plumb escalate proc-dunning#step-2 --on rule-late-interest#rate --question \"…\"
  rule-late-interest#rate: old → new text:
{RATE_DIFF}"
        )
    );
}

/// The stop hook writes the snapshot together with the lock when it passes.
#[test]
fn stop_writes_lock_and_snapshot() {
    let dir = corpus("snapshot-missing", None);
    assert!(!dir.path().join("plumb.snapshot").exists());
    let out = hook("stop", dir.path(), &stdin("stop.json", dir.path(), ""));
    assert_eq!(out.stdout, "");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.snapshot")).unwrap(),
        std::fs::read_to_string(fixture_dir("snapshot-basic/base/plumb.snapshot")).unwrap()
    );
}

/// A diff longer than the per-change budget is cut at whole lines and says where the full text
/// is (research R6); the kept lines are the start of `plumb stale`'s full diff.
#[test]
fn long_diffs_are_cut_with_a_notice() {
    let dir = corpus("snapshot-basic", None);
    let section =
        |word: &str| -> String { (0..100).map(|i| format!("{word} line {i:03}.\n")).collect() };
    let path = dir.path().join("rules/late-interest.md");
    let base = std::fs::read_to_string(&path).unwrap();
    let old_body = "Overdue amounts bear interest at 8% per year.\nInterest is calculated daily.\n";
    std::fs::write(&path, base.replace(old_body, &section("Old"))).unwrap();
    std::fs::remove_file(dir.path().join("plumb.lock")).unwrap();
    let lock = run(&["lock"], dir.path(), "", &WalkdirLister, None);
    assert_eq!(lock.code, 0, "{}", lock.stdout);
    std::fs::write(&path, base.replace(old_body, &section("New"))).unwrap();
    let full = run(&["stale"], dir.path(), "", &WalkdirLister, None).stdout;
    // `stale` shows the whole diff: title, hunk header, 2 + 1 context lines, 100 + 100 lines.
    let full: Vec<&str> = full
        .lines()
        .skip(1)
        .filter(|l| l.starts_with("  "))
        .collect();
    assert_eq!(full.len(), 205);
    assert_eq!(full[1], "  @@ -2,103 +2,103 @@");
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    let lines: Vec<&str> = r.lines().skip(4).collect();
    let (notice, kept) = lines.split_last().unwrap();
    assert!(kept.len() > 3 && kept.len() < 205, "{}", kept.len());
    assert_eq!(kept, &full[..kept.len()]);
    let kept_chars: usize = kept.iter().map(|l| l.chars().count() + 1).sum();
    assert!(kept_chars <= plumb::hook::DIFF_CHARS, "{kept_chars}");
    assert_eq!(
        *notice,
        format!(
            "  plumb: diff cut, {} more lines omitted. Full text: plumb stale --format json",
            205 - kept.len()
        )
    );
    assert!(r.chars().count() <= CAP);
}

/// Truncation at the 9,000-character cap keeps whole pairs (each with its diff) and names the
/// command that lists them all.
#[test]
fn stop_truncation_keeps_whole_pairs_with_diffs() {
    let dir = corpus("hooks", Some("large-impact"));
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    assert!(r.chars().count() <= CAP, "{}", r.chars().count());
    let pairs = r
        .lines()
        .filter(|l| l.starts_with("- proc-fee-check-"))
        .count();
    let diffs = r
        .lines()
        .filter(|l| *l == "  rule-fees#rate: old → new text:")
        .count();
    assert!(pairs > 0 && pairs < 150, "{pairs}");
    assert_eq!(pairs, diffs, "every kept pair has its whole diff");
    assert_eq!(
        r.lines().last().unwrap(),
        format!(
            "plumb: list truncated, {} more entries omitted. Full list: plumb stale",
            150 - pairs
        )
    );
}

// ---- requirements (002 US4, FR-027, FR-028) ----

/// A temporary copy of the invoicing fixture with `replace` applied to `file`.
fn invoicing_edit(file: &str, from: &str, to: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), dir.path());
    let p = dir.path().join(file);
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains(from), "{file}: {from}");
    std::fs::write(&p, text.replace(from, to)).unwrap();
    dir
}

const S5_REQUIREMENT: &str = r"direct 1 reg-record-retention#article-2 (hard) via rules/retention.md:11 (rule-retention#period requires) — text: ## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n";

/// The post-edit form of the S5 old → new text (002 US2): the change header is the entry line.
const S5_DIFF_POST: &str = "rule-retention#period: old → new text:\n  @@ -3,5 +3,5 @@\n   <!-- plumb:requires reg-record-retention#article-2 -->\n   \n  -We keep every issued and received invoice, with its credit notes and payment records, for 7 years\n  +We keep every issued and received invoice, with its credit notes and payment records, for 5 years\n   from the end of the financial year in which it was issued.\n   ";

/// Eval S5: the edit to `rule-retention#period` shows what changed, its dependent, then the requirement it
/// must stay consistent with, with the current text. The unchanged sibling `#storage` and its
/// requirement (`reg-record-retention#article-3`) are not listed.
#[test]
fn post_edit_lists_the_requirements_of_what_changed() {
    let dir = invoicing_edit("rules/retention.md", "for 7 years", "for 5 years");
    let file = abs(dir.path(), "rules/retention.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    let ctx = before_pointer(&ctx, "rule-retention");
    assert_eq!(
        ctx,
        format!(
            "plumb: what changed in rules/retention.md since the last lock (old → new):\n\
             - {S5_DIFF_POST}\n\
             plumb: the edit to rules/retention.md changed rule-retention, rule-retention#period. 1 direct dependent and 0 transitive dependents to review; update each one that depends on what changed:\n\
             direct 1 proc-archiving#step-1 (hard) via procedures/archiving.md:11\n\
             {DECLARED_ONLY}\n\
             plumb: what changed has 1 direct requirement (current text); if the edit contradicts one, ask the user:\n\
             {S5_REQUIREMENT}"
        )
    );
}

/// Eval S3: an edit to the standard payment term shows the late-payment article after the
/// dependents.
#[test]
fn post_edit_s3_shows_article_3_after_the_dependents() {
    let dir = invoicing_edit("rules/payment-terms.md", "within 30 days", "within 75 days");
    let file = abs(dir.path(), "rules/payment-terms.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    let ctx = before_pointer(&ctx, "rule-payment-terms");
    // 003 T023 (FR-010, contracts/cli.md): the requirement after the dependents, then the
    // inbound mention: `proc-dunning#step-2` names the changed `#standard-term` in its text
    // without a declared reference.
    let tail: Vec<&str> = ctx
        .lines()
        .rev()
        .take(7)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    assert_eq!(
        tail,
        [
            "plumb: what changed has 1 direct requirement (current text); if the edit contradicts one, ask the user:",
            r"direct 1 reg-late-payment-act#article-3 (hard) via rules/payment-terms.md:17 (rule-payment-terms#standard-term requires) — text: ## Article 3 — Maximum payment term\n<!-- plumb:anchor article-3 -->\n\nA payment term agreed between businesses shall not exceed 60 calendar days from the invoice\ndate. A longer term in a contract or in general terms and conditions is void.\n\n",
            "Named without a declared reference (advisory; link it, mark it as a plain mention, or record that it is not a link):",
            "- procedures/dunning.md:29 proc-dunning#step-2 names rule-payment-terms#standard-term",
            "  link: plumb link proc-dunning#step-2 '<requires|see-also|uses-term>' rule-payment-terms#standard-term",
            "  or mark: <!-- plumb:mention rule-payment-terms#standard-term -->",
            "  or not a link: plumb notlink proc-dunning#step-2 rule-payment-terms#standard-term --text rule-payment-terms#standard-term --reason '<why it is not a link>'",
        ]
    );
    assert!(ctx.contains(&format!(
        "\n{DECLARED_ONLY}\nplumb: what changed has 1 direct requirement"
    )));
    let dependents = ctx.find("\ndirect 1 ").expect("dependents shown");
    assert!(
        dependents
            < ctx
                .find("\nplumb: what changed has 1 direct requirement")
                .unwrap()
    );
}

/// FR-027: the stop hook's block lists the changed dependency's requirements with their text.
#[test]
fn stop_lists_the_requirements_of_changed_dependencies() {
    let dir = invoicing_edit("rules/retention.md", "for 7 years", "for 5 years");
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    let tail: Vec<&str> = r.lines().rev().take(2).collect();
    assert_eq!(
        tail,
        [
            format!(
                "- rule-retention#period requires {}",
                S5_REQUIREMENT.strip_prefix("direct 1 ").unwrap()
            )
            .as_str(),
            "The changed dependencies must stay consistent with their direct requirements (current text):",
        ]
    );
    assert!(r.contains("- proc-archiving#step-1 depends on rule-retention#period (changed)"));
}

// ---- stop: the three completion outcomes (002 US1, T021) ----

const S5_REQUIREMENT_BODY: &str = r"reg-record-retention#article-2 (hard) via rules/retention.md:11 (rule-retention#period requires) — text: ## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n";

const S5_FP: &str = "26106feedd8686021f00a3d291494085";
const S5_Q_PAIR: &str = "rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?";
const S5_Q_FINDING: &str =
    "Which rule does the disputed-invoice procedure carry out? None exists yet.";
const S5_MIN_MESSAGE: &str = "constraint \"Every procedure carries out at least one rule.\": a procedure needs at least 1 `requires` reference to a rule, found 0";
const S5_MIN_FIX: &str = "add `requires` references to a rule (plumb link)";
/// The old → new text under the S5 pair (002 US2): rule-retention#period from the committed
/// snapshot (rules/retention.md lines 9–15), line 5 of the section 7 → 5 years.
const S5_DIFF: &str = "  rule-retention#period: old → new text:\n  @@ -3,5 +3,5 @@\n   <!-- plumb:requires reg-record-retention#article-2 -->\n   \n  -We keep every issued and received invoice, with its credit notes and payment records, for 7 years\n  +We keep every issued and received invoice, with its credit notes and payment records, for 5 years\n   from the end of the financial year in which it was issued.\n   ";

/// A temporary copy of `escalate-s5/base` with the variant laid over it.
fn s5(variant: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("escalate-s5/base"), dir.path());
    copy_dir(&fixture_dir("escalate-s5").join(variant), dir.path());
    dir
}

/// A recorded Stop input from `tests/fixtures/hooks/<name>` with its placeholders filled in.
fn stop_input(name: &str, cwd: &Path) -> String {
    let text = std::fs::read_to_string(fixture_dir("hooks").join(name)).unwrap();
    let cwd = serde_json::to_string(&cwd.to_string_lossy()).unwrap();
    text.replace("{CWD}", &cwd[1..cwd.len() - 1])
        .replace("{TRANSCRIPT}", "transcript.jsonl")
        .trim_end()
        .to_string()
}

fn payload(out: &Out) -> serde_json::Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

/// Waiting on the user (FR-010, FR-012; research R7, spike T003): no `decision`, so the stop
/// proceeds and the agent's final message stays; the questions go to the user in
/// `systemMessage`; no lock is written.
#[test]
fn stop_waiting_on_the_user() {
    let dir = s5("finding-escalated");
    let lock = std::fs::read(dir.path().join("plumb.lock")).unwrap();
    let out = hook(
        "stop",
        dir.path(),
        &stop_input("stop-waiting.json", dir.path()),
    );
    let want = format!(
        "plumb: waiting on your decision — the agent escalated 2 items to you. plumb lock and the CI checks keep failing until each one is updated, acknowledged or fixed:\n- proc-archiving#step-1 depends on rule-retention#period (changed): {S5_Q_PAIR}\n{S5_DIFF}\n- procedures/disputes.md:1: constraint.min [0]: {S5_Q_FINDING}"
    );
    assert_eq!(payload(&out), serde_json::json!({ "systemMessage": want }));
    assert_eq!(
        out.stdout,
        format!(
            "{}\n",
            serde_json::to_string(&serde_json::json!({ "systemMessage": want })).unwrap()
        )
    );
    assert_eq!(
        std::fs::read(dir.path().join("plumb.lock")).unwrap(),
        lock,
        "waiting on the user never writes the lock"
    );
    // `--format json`: the outcome, as `check`.
    let out = run(
        &["--format", "json", "hook", "claude", "stop"],
        dir.path(),
        &stop_input("stop-waiting.json", dir.path()),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0);
    let v = payload(&out);
    assert_eq!(v["result"]["outcome"], "waiting-on-user");
    assert_eq!(v["result"]["claude"]["systemMessage"], want);
    assert_eq!(v["result"]["claude"].get("decision"), None);
}

/// Blocked with a mix (FR-010, FR-011): the options for pairs and for findings in FR-011
/// order, the unresolved pair and the unescalated finding with their exact commands, and one
/// line naming the escalated finding as waiting on the user. No lock is written.
#[test]
fn stop_blocked_mixed() {
    let dir = s5("blocked-mixed");
    let lock = std::fs::read(dir.path().join("plumb.lock")).unwrap();
    let out = hook(
        "stop",
        dir.path(),
        &stop_input("stop-blocked-mixed.json", dir.path()),
    );
    let want = format!(
        "plumb: you cannot finish yet.
For each unresolved stale dependent below, in this order: (1) update the dependent; (2) acknowledge it only if it still holds, with a true reason: plumb ack <dependent> --on <dependency> --reason \"…\"; (3) if the decision belongs to the user, escalate it with the question for the user: plumb escalate <dependent> --on <dependency> --question \"…\".
For each validation finding below: (1) fix it; or (2) if only the user can decide, escalate it with the question for the user: plumb escalate --finding <path> --rule <rule> --value <value> --question \"…\".
1 unresolved stale dependent: its hard dependency changed since the last lock.
- proc-archiving#step-1 depends on rule-retention#period (changed): plumb ack proc-archiving#step-1 --on rule-retention#period --reason \"…\" | plumb escalate proc-archiving#step-1 --on rule-retention#period --question \"…\"
{S5_DIFF}
The changed dependencies must stay consistent with their direct requirements (current text):
- rule-retention#period requires {S5_REQUIREMENT_BODY}
Fix the 1 validation finding in files you changed:
- fix: procedures/refunds.md:1: constraint.min: {S5_MIN_MESSAGE} [0] — fix: {S5_MIN_FIX} | plumb escalate --finding procedures/refunds.md --rule constraint.min --value 0 --question \"…\"
Already escalated, waiting on the user (not for you to resolve): procedures/disputes.md constraint.min [0]."
    );
    assert_eq!(reason(&out), want);
    assert!(
        !want.contains("report"),
        "no option the hook cannot recognize"
    );
    assert_eq!(std::fs::read(dir.path().join("plumb.lock")).unwrap(), lock);
    // An escalated pair is listed on the waiting line, not as work.
    let dir = s5("escalated");
    std::fs::copy(
        fixture_dir("escalate-s5/blocked-mixed/procedures/refunds.md"),
        dir.path().join("procedures/refunds.md"),
    )
    .unwrap();
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stop_input("stop-blocked-mixed.json", dir.path()),
    ));
    assert!(!r.contains("For each unresolved stale dependent"), "{r}");
    assert!(
        r.ends_with(
            "\nAlready escalated, waiting on the user (not for you to resolve): proc-archiving#step-1 on rule-retention#period."
        ),
        "{r}"
    );
}

/// Complete with a new caveat (FR-012, FR-039, research R8): the lock is written and the caveat
/// is shown to the user; without caveats a complete stop prints nothing.
#[test]
fn stop_complete_with_caveat() {
    let dir = s5("complete-caveat");
    let out = hook(
        "stop",
        dir.path(),
        &stop_input("stop-complete-caveat.json", dir.path()),
    );
    assert_eq!(
        out.stdout,
        "{\"systemMessage\":\"plumb: caveats of acknowledgements added since the last lock:\\n- proc-archiving#step-1 on rule-retention#period: reg-record-retention#article-2 still requires 7 years; rule-retention#period (5 years) needs a legal review.\"}\n"
    );
    let lock = std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap();
    assert!(lock.contains(&format!(
        "{{\"node\":\"rule-retention#period\",\"path\":\"rules/retention.md\",\"fp\":\"{S5_FP}\"}}"
    )));
    // Locked now: the caveat is no longer new, and the next stop prints nothing.
    let out = hook(
        "stop",
        dir.path(),
        &stop_input("stop-complete-caveat.json", dir.path()),
    );
    assert_eq!(out.stdout, "");
    let dir = s5("acked-after-escalation");
    assert_eq!(
        hook(
            "stop",
            dir.path(),
            &stop_input("stop-waiting.json", dir.path())
        )
        .stdout,
        ""
    );
}

/// The 9,000-character cap on the waiting message: whole entries in order, then the announced
/// truncation line naming the command that lists everything.
#[test]
fn stop_waiting_truncated() {
    let dir = s5("escalated");
    let question = format!("Which rule applies here? {}", "x".repeat(300));
    let mut escalations = format!(
        "{{\"plumb_escalations\":1}}\n{{\"dependent\":\"proc-archiving#step-1\",\"dependency\":\"rule-retention#period\",\"fp\":\"{S5_FP}\",\"question\":\"{S5_Q_PAIR}\"}}\n"
    );
    for i in 0..40 {
        let path = format!("procedures/extra-{i:02}.md");
        std::fs::write(
            dir.path().join(&path),
            format!(
                "---\nid: proc-extra-{i:02}\ntype: procedure\ntitle: Extra {i}\n---\n\n# Extra\n"
            ),
        )
        .unwrap();
        escalations.push_str(&format!(
            "{{\"finding\":{{\"path\":\"{path}\",\"rule\":\"constraint.min\",\"value\":\"0\"}},\"question\":\"{question}\"}}\n"
        ));
    }
    std::fs::write(dir.path().join("plumb.escalations"), escalations).unwrap();
    let out = hook(
        "stop",
        dir.path(),
        &stop_input("stop-waiting.json", dir.path()),
    );
    let msg = payload(&out)["systemMessage"].as_str().unwrap().to_string();
    assert!(msg.chars().count() <= CAP, "{}", msg.chars().count());
    let lines: Vec<&str> = msg.lines().collect();
    assert_eq!(
        lines[0],
        "plumb: waiting on your decision — the agent escalated 41 items to you. plumb lock and the CI checks keep failing until each one is updated, acknowledged or fixed:"
    );
    assert_eq!(
        lines[1],
        format!("- proc-archiving#step-1 depends on rule-retention#period (changed): {S5_Q_PAIR}")
    );
    // The pair's entry continues with its old → new text (002 US2): 8 lines.
    let diff: Vec<&str> = S5_DIFF.lines().collect();
    assert_eq!(lines[2..10], diff[..]);
    // Each finding line is 48 + 325 = 373 characters plus its newline.
    let kept: Vec<&&str> = lines[10..lines.len() - 1].iter().collect();
    for (i, l) in kept.iter().enumerate() {
        assert_eq!(
            **l,
            format!("- procedures/extra-{i:02}.md:1: constraint.min [0]: {question}")
        );
    }
    let omitted = 40 - kept.len();
    assert_eq!(
        *lines.last().unwrap(),
        format!("plumb: list truncated, {omitted} more entries omitted. Full list: plumb validate")
    );
    let len = |s: &str| s.chars().count();
    let fixed =
        len(lines[0]) + 1 + len(lines[1]) + 1 + len(S5_DIFF) + 1 + len(lines.last().unwrap());
    assert_eq!(fixed + kept.len() * 374, len(&msg));
    assert!(
        fixed + (kept.len() + 1) * 374 > CAP,
        "one more entry would not fit"
    );
    assert!(omitted > 0);
}

/// 002 US3 (T049): a passed-on pair in the stop block names why it is stale, the `ack` command
/// with its origin, and the origin's old → new text (US2). Eval S1 on the invoicing corpus; the reason is written by hand.
#[test]
fn stop_block_passed_on() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), dir.path());
    copy_dir(
        &fixture_dir("passed-on-s1/changes/standard-term-45/files"),
        dir.path(),
    );
    let ack = run(
        &[
            "ack",
            "rule-reminders#first-reminder",
            "--on",
            "rule-payment-terms#standard-term",
            "--reason",
            "States no day count of its own.",
        ],
        dir.path(),
        "",
        &WalkdirLister,
        None,
    );
    assert_eq!(ack.code, 0, "{}", ack.stdout);
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    // Every pair shows rule-payment-terms#standard-term old → new (002 US2): lines 3–7 of the
    // section (rules/payment-terms.md lines 15–21), 30 → 45 days on line 5; for the passed-on
    // pair it is the origin's text.
    let diff = [
        "  rule-payment-terms#standard-term: old → new text:",
        "  @@ -3,5 +3,5 @@",
        "   <!-- plumb:requires reg-late-payment-act#article-3 -->",
        "   ",
        "  -Customers pay each invoice within 30 days of the invoice date. The due date is printed on the",
        "  +Customers pay each invoice within 45 days of the invoice date. The due date is printed on the",
        "   invoice.",
        "   ",
    ]
    .join("\n");
    let want = [
        "plumb: you cannot finish yet.",
        "For each unresolved stale dependent below, in this order: (1) update the dependent; (2) acknowledge it only if it still holds, with a true reason: plumb ack <dependent> --on <dependency> --reason \"…\"; (3) if the decision belongs to the user, escalate it with the question for the user: plumb escalate <dependent> --on <dependency> --question \"…\".",
        "4 unresolved stale dependents: their hard dependency changed since the last lock.",
        "- proc-customer-onboarding#terms depends on rule-payment-terms#standard-term (changed): plumb ack proc-customer-onboarding#terms --on rule-payment-terms#standard-term --reason \"…\" | plumb escalate proc-customer-onboarding#terms --on rule-payment-terms#standard-term --question \"…\"",
        &diff,
        "- proc-dunning#step-1 depends on rule-reminders#first-reminder (reviewed because its dependency rule-payment-terms#standard-term changed): plumb ack proc-dunning#step-1 --on rule-reminders#first-reminder --origin rule-payment-terms#standard-term --reason \"…\" | plumb escalate proc-dunning#step-1 --on rule-reminders#first-reminder --origin rule-payment-terms#standard-term --question \"…\"",
        &diff,
        "- proc-invoice-approval#step-1 depends on rule-payment-terms#standard-term (changed): plumb ack proc-invoice-approval#step-1 --on rule-payment-terms#standard-term --reason \"…\" | plumb escalate proc-invoice-approval#step-1 --on rule-payment-terms#standard-term --question \"…\"",
        &diff,
        "- proc-invoice-approval#step-2 depends on rule-payment-terms#standard-term (changed): plumb ack proc-invoice-approval#step-2 --on rule-payment-terms#standard-term --reason \"…\" | plumb escalate proc-invoice-approval#step-2 --on rule-payment-terms#standard-term --question \"…\"",
        &diff,
        "The changed dependencies must stay consistent with their direct requirements (current text):",
        r"- rule-payment-terms#standard-term requires reg-late-payment-act#article-3 (hard) via rules/payment-terms.md:17 (rule-payment-terms#standard-term requires) — text: ## Article 3 — Maximum payment term\n<!-- plumb:anchor article-3 -->\n\nA payment term agreed between businesses shall not exceed 60 calendar days from the invoice\ndate. A longer term in a contract or in general terms and conditions is void.\n\n",
    ]
    .join("\n");
    assert_eq!(r, want);
}

/// Review note (US1): an escalated passed-on pair is named on the "Already escalated" line with
/// its `--origin`. passed-on-origins: proc-x#step-1 has a passed-on pair on rule-i#s per origin;
/// the one from rule-o2#s is escalated, the one from rule-o1#s stays unresolved.
#[test]
fn stop_blocked_names_escalated_passed_on_pair_with_origin() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("passed-on-origins/base"), dir.path());
    std::fs::remove_file(dir.path().join("README.md")).ok();
    let cli = |args: &[&str]| {
        let out = run(args, dir.path(), "", &WalkdirLister, None);
        assert_eq!(out.code, 0, "{args:?}: {}", out.stdout);
    };
    cli(&["lock"]);
    copy_dir(
        &fixture_dir("passed-on-origins/changes/v2/files"),
        dir.path(),
    );
    for o in ["rule-o1#s", "rule-o2#s"] {
        cli(&["ack", "rule-i#s", "--on", o, "--reason", "Holds."]);
    }
    cli(&[
        "escalate",
        "proc-x#step-1",
        "--on",
        "rule-i#s",
        "--origin",
        "rule-o2#s",
        "--question",
        "Does the reminder state the new rate?",
    ]);
    let r = reason(&hook(
        "stop",
        dir.path(),
        &stdin("stop.json", dir.path(), ""),
    ));
    assert!(
        r.ends_with(
            "\nAlready escalated, waiting on the user (not for you to resolve): proc-x#step-1 on rule-i#s --origin rule-o2#s."
        ),
        "{r}"
    );
    assert!(
        r.contains(
            "- proc-x#step-1 depends on rule-i#s (reviewed because its dependency rule-o1#s changed): plumb ack proc-x#step-1 --on rule-i#s --origin rule-o1#s --reason \"…\" | plumb escalate proc-x#step-1 --on rule-i#s --origin rule-o1#s --question \"…\""
        ),
        "{r}"
    );
}

// ---- 003 T023: the mention block of the post-edit hook (FR-010, contracts/cli.md) ----------

const MENTION_HEAD: &str = "Named without a declared reference (advisory; link it, mark it as a plain mention, or record that it is not a link):";

/// US1 scenario 4: an edit of `procedures/dunning.md` (step 3) lists the unlinked mention in
/// that file (`proc-dunning#step-2`, line 29), after the dependents and their declared-only
/// line; nothing names the changed `#step-3`.
#[test]
fn post_edit_lists_the_mentions_in_the_edited_file() {
    let dir = invoicing_edit("procedures/dunning.md", "21 days", "28 days");
    let file = abs(dir.path(), "procedures/dunning.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    let ctx = before_pointer(&ctx, "proc-dunning");
    let tail: Vec<&str> = ctx.lines().rev().take(6).collect::<Vec<_>>();
    assert_eq!(
        tail.into_iter().rev().collect::<Vec<_>>(),
        [
            DECLARED_ONLY,
            MENTION_HEAD,
            "- procedures/dunning.md:29 proc-dunning#step-2 names rule-payment-terms#standard-term",
            "  link: plumb link proc-dunning#step-2 '<requires|see-also|uses-term>' rule-payment-terms#standard-term",
            "  or mark: <!-- plumb:mention rule-payment-terms#standard-term -->",
            "  or not a link: plumb notlink proc-dunning#step-2 rule-payment-terms#standard-term --text rule-payment-terms#standard-term --reason '<why it is not a link>'",
        ]
    );
}

/// No unlinked mention in the file or of its changed items: no block (the S5 edit of
/// `rules/retention.md`; its full text is asserted above).
#[test]
fn post_edit_without_mentions_has_no_block() {
    let dir = invoicing_edit("rules/retention.md", "for 7 years", "for 5 years");
    let file = abs(dir.path(), "rules/retention.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    assert!(!ctx.contains("Named without"), "{ctx}");
    assert!(ctx.contains(DECLARED_ONLY), "{ctx}");
}

/// Over the cap, mention entries are cut before the dependents and requirements: 60 mentions
/// of `proc-dunning` added to `rule-payment-terms#standard-term` (line 22), plus the inbound
/// mention in `proc-dunning#step-2`; every dependent and the requirement stay, the mention
/// block keeps whole entries and the notice names `plumb mentions` only.
#[test]
fn post_edit_cuts_mention_entries_first() {
    let edit = |extra: &str| {
        let dir = invoicing_edit(
            "rules/payment-terms.md",
            "within 30 days of the invoice date. The due date is printed on the\ninvoice.\n",
            &format!(
                "within 75 days of the invoice date. The due date is printed on the\ninvoice.\n\n{extra}\n"
            ),
        );
        let file = abs(dir.path(), "rules/payment-terms.md");
        let ctx = context(&hook(
            "post-edit",
            dir.path(),
            &stdin("post-edit.json", dir.path(), &file),
        ));
        before_pointer(&ctx, "rule-payment-terms")
    };
    let ctx = edit(&vec!["proc-dunning"; 60].join(" "));
    let plain = edit("No names here.");
    assert!(ctx.chars().count() <= CAP, "{}", ctx.chars().count());
    // The same edit without the 60 mentions: every dependent and requirement line.
    let entries = |c: &str| {
        c.lines()
            .filter(|l| l.starts_with("direct ") || l.starts_with("transitive "))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(entries(&plain).len(), 6, "{plain}");
    assert_eq!(entries(&ctx), entries(&plain));
    assert!(!plain.contains("plumb: list truncated"));
    let head_at = ctx
        .find(MENTION_HEAD)
        .expect("the mention block head is kept");
    let kept = ctx[head_at..]
        .lines()
        .filter(|l| {
            l.starts_with(
                "- rules/payment-terms.md:22 rule-payment-terms#standard-term names proc-dunning",
            )
        })
        .count();
    assert!(kept > 0 && kept < 60, "{kept}");
    assert_eq!(
        ctx.lines().last().unwrap(),
        format!(
            "plumb: list truncated, {} more entries omitted. Full list: plumb mentions",
            61 - kept
        )
    );
}

/// When the dependents alone exceed the cap, no mention entry is kept (its head is), and the
/// notice names both full lists.
#[test]
fn post_edit_mentions_never_displace_dependents() {
    let dir = corpus("hooks", Some("large-impact"));
    let p = dir.path().join("rules/fees.md");
    let text =
        std::fs::read_to_string(&p).unwrap() + "\nSee proc-fee-check-001 and proc-fee-check-002.\n";
    std::fs::write(&p, text).unwrap();
    let file = abs(dir.path(), "rules/fees.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    let ctx = before_pointer(&ctx, "rule-fees");
    assert!(ctx.chars().count() <= CAP);
    assert!(ctx.contains(MENTION_HEAD), "{ctx}");
    assert!(!ctx.contains("- rules/fees.md:"), "{ctx}");
    let shown = ctx.lines().filter(|l| l.starts_with("direct ")).count();
    assert_eq!(
        ctx.lines().last().unwrap(),
        format!(
            "plumb: list truncated, {} more entries omitted. Full list: plumb impact --changed rules/fees.md; plumb mentions",
            150 - shown + 2
        )
    );
}

/// 006 T030 (US2, FR-014): the mention block lists path mentions too, in the edited file
/// (outbound) and, through the inbound prefilter, in another document naming the edited item by
/// path. `rules/retention.md` (section `period`) gains a code span naming
/// `procedures/dunning.md`, and `procedures/dunning.md` a link to `../rules/retention.md`; the
/// edit is the S5 edit of `rule-retention#period`.
#[test]
fn post_edit_lists_path_mentions() {
    let dir = invoicing_edit(
        "rules/retention.md",
        "for 7 years",
        "for 5 years (see `procedures/dunning.md`)",
    );
    let dunning = dir.path().join("procedures/dunning.md");
    let text = std::fs::read_to_string(&dunning).unwrap();
    std::fs::write(
        &dunning,
        format!("{text}\nKeep the [retention rule](../rules/retention.md#period) in mind.\n"),
    )
    .unwrap();
    let file = abs(dir.path(), "rules/retention.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    let head_at = ctx.find(MENTION_HEAD).unwrap_or_else(|| panic!("{ctx}"));
    let entries: Vec<&str> = ctx[head_at..]
        .lines()
        .filter(|l| l.starts_with("- "))
        .collect();
    let last = text.lines().count() + 2;
    assert_eq!(
        entries,
        [
            "- rules/retention.md:13 rule-retention#period names proc-dunning".to_string(),
            format!(
                "- procedures/dunning.md:{last} proc-dunning#step-3 names rule-retention#period"
            ),
        ]
    );
}

const UNDEFINED_HEAD: &str = "Cites keys that no register defines (advisory unless the numbering makes them findings; define the key, correct the citation, or record that it is intentional):";

/// 006 T057 (FR-036): the post-edit block lists the open undefined citations of the edited
/// file only: editing `policies/retention.md` lists its five, never `policies/archive.md`'s or
/// `procedures/intake.md`'s; editing the register `docs/decisions.md` lists none, although other
/// files cite keys of it that it does not define (no inbound undefined citations), while its
/// inbound `key` mentions are listed.
#[test]
fn post_edit_lists_the_undefined_citations_of_the_edited_file_only() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("numbering"), dir.path());
    let file = abs(dir.path(), "policies/retention.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    let head_at = ctx.find(UNDEFINED_HEAD).unwrap_or_else(|| panic!("{ctx}"));
    let entries: Vec<&str> = ctx[head_at..]
        .lines()
        .skip(1)
        .take_while(|l| l.starts_with("- ") || l.starts_with("  "))
        .collect();
    assert_eq!(
        entries,
        [
            "- policies/retention.md:12 pol-retention#scope cites ADR-100 (numbering adr), not defined; nearest defined: ADR-98, ADR-99",
            "  or intentional: plumb notlink pol-retention#scope adr:ADR-100 --text ADR-100 --reason '<why the key is cited although no register defines it>'",
            "- policies/retention.md:12 pol-retention#scope cites ADR-123 (numbering adr), not defined; nearest defined: ADR-98, ADR-99",
            "  or intentional: plumb notlink pol-retention#scope adr:ADR-123 --text ADR-123 --reason '<why the key is cited although no register defines it>'",
            "- policies/retention.md:18 pol-retention#controls cites B30 (numbering b-policies), not defined; nearest defined: B10, B20",
            "  or intentional: plumb notlink pol-retention#controls b-policies:B30 --text B30 --reason '<why the key is cited although no register defines it>'",
            "- policies/retention.md:18 pol-retention#controls cites KPI-9 (numbering kpi), not defined; nearest defined: KPI-3, KPI-4",
            "  or intentional: plumb notlink pol-retention#controls kpi:KPI-9 --text KPI-9 --reason '<why the key is cited although no register defines it>'",
            "- policies/retention.md:20 pol-retention#controls cites CTL-9 (numbering ctl), not defined; nearest defined: CTL-2, CTL-3",
        ]
    );
    let file = abs(dir.path(), "docs/decisions.md");
    let ctx = context(&hook(
        "post-edit",
        dir.path(),
        &stdin("post-edit.json", dir.path(), &file),
    ));
    assert!(!ctx.contains(UNDEFINED_HEAD), "{ctx}");
    assert!(
        ctx.contains("- rules/access.md:8 rule-access names register-decisions#log"),
        "{ctx}"
    );
}
