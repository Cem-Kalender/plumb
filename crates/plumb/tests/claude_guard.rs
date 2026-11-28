//! Claude Code guard (spec 005 T001–T003, FR-024, research R6): every Claude Code output pinned
//! byte for byte before the hook refactor, so the refactor (and every host story after it) can
//! prove it changed nothing.
//!
//! # Inventory (T001)
//!
//! Outputs under test before 005 and whether a test asserted their exact bytes:
//!
//! - `hooks.rs`: post-edit and stop for every recorded input. Most tests extract the text
//!   (`additionalContext`, `reason`, `systemMessage`) from the JSON and assert or snapshot only
//!   that text, so the JSON around it (key order, escaping, the final newline) was not pinned.
//!   Byte-exact before 005: `stop_passes_and_writes_the_lock` (empty stdout),
//!   `post_edit_outside_corpus_prints_nothing` (empty), `stop_complete_with_caveat` (full
//!   stdout), `stop_json` (snapshot of the full JSON envelope). **Not byte-exact** (pinned below):
//!   post-edit small, backslash and relative paths, large (truncated), no lock, the four error
//!   paths, findings first, `--root` from the project directory, many findings, many input
//!   errors, old → new text, S5 and S3 requirements, the mention cases (in the edited file, cut
//!   first, never displacing dependents); stop block, `stop_hook_active`, truncated block,
//!   findings, the four error paths, no lock, many input errors, old → new text, the long-diff
//!   cut, lock and snapshot written, S5 requirements, waiting on the user, blocked mixed,
//!   escalated, acknowledged after escalation, waiting truncated, passed on, passed on with an
//!   escalated origin; and every `--format json` envelope except `stop_json`.
//! - `hooks_cwd.rs`: full stdout asserted byte for byte for every working directory and
//!   configuration (text format). **Not byte-exact**: their `--format json` envelopes (pinned
//!   below for the post-edit and stop of `kb/rules` with `CLAUDE_PROJECT_DIR`).
//! - `hook_cap.rs`: the cap function only (no command output).
//! - `cli_version.rs` (the version notice of the hooks): compared as parsed JSON values, not
//!   bytes. **Not byte-exact** (pinned below): post-edit with a notice, silent post-edit with a
//!   notice, stop block with a notice, silent stop with a notice, stop `systemMessage` with a
//!   notice.
//! - `cli_plugin.rs`: generated files byte for byte (hand-written goldens and
//!   `examples_are_up_to_date`), text stdout byte for byte for most runs. **Not byte-exact**
//!   (pinned below): the `--format json` results, the second (unchanged) run's text, `--check`
//!   match text of the project layout, the invalid-JSON, symbolic-link and root-outside texts,
//!   and the usage error on stderr.
//! - `examples/claude-code/`: byte for byte (`cli_plugin::examples_are_up_to_date`); T003 pins
//!   it again here as "no `--host` gives zero diff".
//!
//! Every snapshot below was taken on the code before the 005 refactor and must never be
//! updated by a 005 task (tasks.md "Claude Code guard").

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::fixture_dir;
use plumb::Env;
use plumb::fs::WalkdirLister;

/// One prepared run: the temporary directory (kept alive), the working directory, the
/// `CLAUDE_PROJECT_DIR` value and the hook input.
struct Setup {
    dir: tempfile::TempDir,
    cwd: PathBuf,
    cpd: Option<PathBuf>,
    stdin: String,
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_in(args: &[&str], cwd: &Path, cpd: Option<&Path>, stdin: &str) -> Out {
    let env = Env {
        cwd: cwd.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: cpd.map(Path::to_path_buf),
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

/// A fresh temporary directory and its canonical path (messages show canonical paths).
fn tmp() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().canonicalize().unwrap();
    (d, p)
}

/// `<fixture>/base` with `changes/<overlay>/files` laid over it.
fn corpus(fixture: &str, overlay: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let (d, p) = tmp();
    copy_dir(&fixture_dir(fixture).join("base"), &p);
    if let Some(o) = overlay {
        copy_dir(
            &fixture_dir(fixture).join("changes").join(o).join("files"),
            &p,
        );
    }
    (d, p)
}

/// The invoicing fixture with `from` replaced by `to` in `file`.
fn invoicing_edit(file: &str, from: &str, to: &str) -> (tempfile::TempDir, PathBuf) {
    let (d, p) = tmp();
    copy_dir(&fixture_dir("invoicing"), &p);
    let f = p.join(file);
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.contains(from), "{file}: {from}");
    std::fs::write(&f, text.replace(from, to)).unwrap();
    (d, p)
}

/// `escalate-s5/base` with the variant laid over it.
fn s5(variant: &str) -> (tempfile::TempDir, PathBuf) {
    let (d, p) = tmp();
    copy_dir(&fixture_dir("escalate-s5/base"), &p);
    copy_dir(&fixture_dir("escalate-s5").join(variant), &p);
    (d, p)
}

fn js(s: &str) -> String {
    let q = serde_json::to_string(s).unwrap();
    q[1..q.len() - 1].to_string()
}

/// A recorded input from `tests/fixtures/hooks/stdin/` (`name`) or `tests/fixtures/hooks/`
/// (`stop-*.json`), placeholders filled in.
fn recorded(name: &str, cwd: &Path, file: &str) -> String {
    let path = if name.starts_with("stop-") && !name.starts_with("stop-active") {
        fixture_dir("hooks").join(name)
    } else {
        fixture_dir("hooks/stdin").join(name)
    };
    std::fs::read_to_string(path)
        .unwrap()
        .replace("{FILE_PATH}", &js(file))
        .replace("{CWD}", &js(&cwd.to_string_lossy()))
        .replace("{TRANSCRIPT}", "transcript.jsonl")
        .trim_end()
        .to_string()
}

fn abs(dir: &Path, rel: &str) -> String {
    dir.join(rel).to_string_lossy().into_owned()
}

fn setup_at(d: tempfile::TempDir, cwd: PathBuf, stdin: String) -> Setup {
    Setup {
        dir: d,
        cwd,
        cpd: None,
        stdin,
    }
}

/// A post-edit setup at the directory root, editing `file` (relative to it).
fn post(c: (tempfile::TempDir, PathBuf), file: &str) -> Setup {
    let (d, p) = c;
    let stdin = recorded("post-edit.json", &p, &abs(&p, file));
    setup_at(d, p, stdin)
}

/// A stop setup at the directory root with the recorded input `name`.
fn stop(c: (tempfile::TempDir, PathBuf), name: &str) -> Setup {
    let (d, p) = c;
    let stdin = recorded(name, &p, "");
    setup_at(d, p, stdin)
}

/// Run `args` (after `--format <fmt>`) on a fresh `setup()`; report exit code, stdout, stderr
/// and what happened to `plumb.lock` below the directory, with the directory as `<dir>`.
fn one(fmt: &str, args: &[&str], setup: &dyn Fn() -> Setup) -> String {
    let s = setup();
    let root = s.dir.path().canonicalize().unwrap();
    let locks = |root: &Path| -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        ["plumb.lock", "kb/plumb.lock"]
            .iter()
            .map(|l| (root.join(l), std::fs::read(root.join(l)).ok()))
            .collect()
    };
    let before = locks(&root);
    let mut full = vec!["--format", fmt];
    full.extend_from_slice(args);
    let out = run_in(&full, &s.cwd, s.cpd.as_deref(), &s.stdin);
    let after = locks(&root);
    let lock = before
        .iter()
        .zip(&after)
        .map(|((p, b), (_, a))| {
            let name = p
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let state = match (b, a) {
                (None, None) => "absent",
                (None, Some(_)) => "created",
                (Some(_), None) => "removed",
                (Some(x), Some(y)) if x == y => "unchanged",
                _ => "changed",
            };
            format!("{name}: {state}")
        })
        .collect::<Vec<_>>()
        .join(", ");
    let clean = |t: &str| {
        t.replace(&*root.to_string_lossy(), "<dir>")
            .replace(&*s.dir.path().to_string_lossy(), "<dir>")
    };
    format!(
        "== {fmt}: exit {}; locks: {lock}\n-- stdout\n{}\n-- stderr\n{}\n",
        out.code,
        clean(&out.stdout),
        clean(&out.stderr)
    )
}

/// Pin the text and JSON outputs of `args` (each on its own fresh setup) as snapshot `name`.
fn guard(name: &str, args: &[&str], setup: impl Fn() -> Setup) {
    let text = one("text", args, &setup);
    let json = one("json", args, &setup);
    insta::assert_snapshot!(name, format!("{text}{json}"));
}

const POST: [&str; 3] = ["hook", "claude", "post-edit"];
const STOP: [&str; 3] = ["hook", "claude", "stop"];

/// `plumb` CLI run in `dir` (setup steps); must succeed.
fn cli_ok(dir: &Path, args: &[&str]) {
    let out = run_in(args, dir, None, "");
    assert_eq!(out.code, 0, "{args:?}: {}{}", out.stdout, out.stderr);
}

// ---- post-edit (hooks.rs) ----

#[test]
fn post_edit_outputs() {
    guard("post_small", &POST, || {
        post(
            corpus("hooks", Some("small-impact")),
            "rules/payment-terms.md",
        )
    });
    guard("post_backslash_absolute", &POST, || {
        let (d, p) = corpus("hooks", Some("small-impact"));
        let stdin = recorded(
            "post-edit.json",
            &p,
            &abs(&p, "rules/payment-terms.md").replace('/', "\\"),
        );
        setup_at(d, p, stdin)
    });
    guard("post_backslash_relative", &POST, || {
        let (d, p) = corpus("hooks", Some("small-impact"));
        let stdin = recorded("post-edit.json", &p, "rules\\payment-terms.md");
        setup_at(d, p, stdin)
    });
    guard("post_large", &POST, || {
        post(corpus("hooks", Some("large-impact")), "rules/fees.md")
    });
    for (name, file) in [
        ("post_outside_src", "src/main.rs"),
        ("post_outside_drafts", "drafts/idea.md"),
        ("post_outside_parent", "../outside.md"),
    ] {
        guard(name, &POST, || {
            let (d, p) = corpus("hooks", Some("small-impact"));
            std::fs::create_dir_all(p.join("src")).unwrap();
            std::fs::write(p.join("src/main.rs"), "fn main() {}\n").unwrap();
            std::fs::create_dir_all(p.join("drafts")).unwrap();
            std::fs::write(p.join("drafts/idea.md"), "# Idea\n").unwrap();
            let f = if file.starts_with("..") {
                file.to_string()
            } else {
                abs(&p, file)
            };
            let stdin = recorded("post-edit.json", &p, &f);
            setup_at(d, p, stdin)
        });
    }
    guard("post_no_lock", &POST, || {
        let c = corpus("hooks", Some("small-impact"));
        std::fs::remove_file(c.1.join("plumb.lock")).unwrap();
        post(c, "rules/payment-terms.md")
    });
    guard("post_err_invalid_schema", &POST, || {
        post(
            corpus("hooks", Some("invalid-schema")),
            "rules/payment-terms.md",
        )
    });
    guard("post_err_unreadable", &POST, || {
        let c = corpus("hooks", Some("small-impact"));
        std::fs::write(
            c.1.join("rules/audit.md"),
            b"---\nid: rule-audit\xff\n---\n",
        )
        .unwrap();
        post(c, "rules/payment-terms.md")
    });
    guard("post_err_no_toml", &POST, || post(tmp(), "a.md"));
    guard("post_err_not_json", &POST, || {
        let (d, p) = corpus("hooks", Some("small-impact"));
        setup_at(d, p, "not json".into())
    });
    guard("post_err_no_file_path", &POST, || {
        let (d, p) = corpus("hooks", Some("small-impact"));
        setup_at(d, p, "{\"tool_input\":{}}".into())
    });
    guard("post_findings", &POST, || {
        post(
            corpus("hooks-broken", Some("edit-with-findings")),
            "rules/payment-terms.md",
        )
    });
    guard(
        "post_root_flag",
        &["--root", "kb", "hook", "claude", "post-edit"],
        || {
            let (d, p) = tmp();
            copy_dir(&fixture_dir("hooks/base"), &p.join("kb"));
            copy_dir(
                &fixture_dir("hooks/changes/small-impact/files"),
                &p.join("kb"),
            );
            let stdin = recorded("post-edit.json", &p, &abs(&p, "kb/rules/payment-terms.md"));
            setup_at(d, p, stdin)
        },
    );
    guard("post_many_findings", &POST, || {
        let c = corpus("hooks", None);
        let f = c.1.join("rules/payment-terms.md");
        let mut text = std::fs::read_to_string(&f).unwrap();
        for n in 0..200 {
            text.push_str(&format!("\n<!-- plumb:requires rule-nope-{n} -->\n"));
        }
        std::fs::write(&f, text).unwrap();
        post(c, "rules/payment-terms.md")
    });
    guard("post_many_input_errors", &POST, || {
        let c = many_input_errors();
        post(c, "rules/payment-terms.md")
    });
    guard("post_rate_diff", &POST, || {
        post(
            corpus("snapshot-basic", Some("rate-10")),
            "rules/late-interest.md",
        )
    });
    guard("post_s5_requirements", &POST, || {
        post(
            invoicing_edit("rules/retention.md", "for 7 years", "for 5 years"),
            "rules/retention.md",
        )
    });
    guard("post_s3_requirements", &POST, || {
        post(
            invoicing_edit("rules/payment-terms.md", "within 30 days", "within 75 days"),
            "rules/payment-terms.md",
        )
    });
    guard("post_mentions_in_file", &POST, || {
        post(
            invoicing_edit("procedures/dunning.md", "21 days", "28 days"),
            "procedures/dunning.md",
        )
    });
    guard("post_mentions_cut_first", &POST, || {
        post(
            invoicing_edit(
                "rules/payment-terms.md",
                "within 30 days of the invoice date. The due date is printed on the\ninvoice.\n",
                &format!(
                    "within 75 days of the invoice date. The due date is printed on the\ninvoice.\n\n{}\n",
                    vec!["proc-dunning"; 60].join(" ")
                ),
            ),
            "rules/payment-terms.md",
        )
    });
    guard("post_mentions_never_displace", &POST, || {
        let c = corpus("hooks", Some("large-impact"));
        let f = c.1.join("rules/fees.md");
        let text = std::fs::read_to_string(&f).unwrap()
            + "\nSee proc-fee-check-001 and proc-fee-check-002.\n";
        std::fs::write(&f, text).unwrap();
        post(c, "rules/fees.md")
    });
}

/// `hooks/small-impact` with every file in `procedures/bulk/` made unreadable (not UTF-8).
fn many_input_errors() -> (tempfile::TempDir, PathBuf) {
    let c = corpus("hooks", Some("small-impact"));
    for e in std::fs::read_dir(c.1.join("procedures/bulk")).unwrap() {
        let p = e.unwrap().path();
        let mut bytes = std::fs::read(&p).unwrap();
        bytes.push(0xff);
        std::fs::write(&p, bytes).unwrap();
    }
    c
}

// ---- stop (hooks.rs) ----

const S5_FP: &str = "26106feedd8686021f00a3d291494085";
const S5_Q_PAIR: &str = "rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?";

#[test]
fn stop_outputs() {
    guard("stop_block", &STOP, || {
        stop(corpus("hooks", Some("small-impact")), "stop.json")
    });
    guard("stop_block_active", &STOP, || {
        stop(corpus("hooks", Some("small-impact")), "stop-active.json")
    });
    guard("stop_large", &STOP, || {
        stop(corpus("hooks", Some("large-impact")), "stop.json")
    });
    guard("stop_pass", &STOP, || {
        let c = corpus("hooks", Some("small-impact"));
        for (dependent, dependency) in [
            ("proc-approval#step-1", "rule-payment-terms#limits"),
            ("proc-archive", "rule-payment-terms"),
        ] {
            cli_ok(
                &c.1,
                &[
                    "ack",
                    dependent,
                    "--on",
                    dependency,
                    "--reason",
                    "Reviewed.",
                ],
            );
        }
        stop(c, "stop.json")
    });
    guard("stop_findings", &STOP, || {
        stop(
            corpus("hooks-broken", Some("edit-with-findings")),
            "stop.json",
        )
    });
    guard("stop_err_invalid_schema", &STOP, || {
        stop(corpus("hooks", Some("invalid-schema")), "stop.json")
    });
    guard("stop_err_unreadable", &STOP, || {
        let c = corpus("hooks", None);
        std::fs::write(c.1.join("rules/audit.md"), b"---\nid: x\xff\n---\n").unwrap();
        stop(c, "stop.json")
    });
    guard("stop_err_no_toml", &STOP, || stop(tmp(), "stop.json"));
    guard("stop_err_brace", &STOP, || {
        let (d, p) = corpus("hooks", None);
        setup_at(d, p, "{".into())
    });
    guard("stop_no_lock", &STOP, || {
        let c = corpus("hooks", None);
        std::fs::remove_file(c.1.join("plumb.lock")).unwrap();
        stop(c, "stop.json")
    });
    guard("stop_many_input_errors", &STOP, || {
        stop(many_input_errors(), "stop.json")
    });
    guard("stop_rate_diff", &STOP, || {
        stop(corpus("snapshot-basic", Some("rate-10")), "stop.json")
    });
    guard("stop_snapshot_missing", &STOP, || {
        stop(corpus("snapshot-missing", None), "stop.json")
    });
    guard("stop_long_diff", &STOP, || {
        let c = corpus("snapshot-basic", None);
        let section =
            |word: &str| -> String { (0..100).map(|i| format!("{word} line {i:03}.\n")).collect() };
        let path = c.1.join("rules/late-interest.md");
        let base = std::fs::read_to_string(&path).unwrap();
        let old_body =
            "Overdue amounts bear interest at 8% per year.\nInterest is calculated daily.\n";
        std::fs::write(&path, base.replace(old_body, &section("Old"))).unwrap();
        std::fs::remove_file(c.1.join("plumb.lock")).unwrap();
        cli_ok(&c.1, &["lock"]);
        std::fs::write(&path, base.replace(old_body, &section("New"))).unwrap();
        stop(c, "stop.json")
    });
    guard("stop_s5_requirements", &STOP, || {
        stop(
            invoicing_edit("rules/retention.md", "for 7 years", "for 5 years"),
            "stop.json",
        )
    });
    guard("stop_waiting", &STOP, || {
        stop(s5("finding-escalated"), "stop-waiting.json")
    });
    guard("stop_blocked_mixed", &STOP, || {
        stop(s5("blocked-mixed"), "stop-blocked-mixed.json")
    });
    guard("stop_escalated_pair_waiting_line", &STOP, || {
        let c = s5("escalated");
        std::fs::copy(
            fixture_dir("escalate-s5/blocked-mixed/procedures/refunds.md"),
            c.1.join("procedures/refunds.md"),
        )
        .unwrap();
        stop(c, "stop-blocked-mixed.json")
    });
    guard("stop_complete_caveat", &STOP, || {
        stop(s5("complete-caveat"), "stop-complete-caveat.json")
    });
    guard("stop_acked_after_escalation", &STOP, || {
        stop(s5("acked-after-escalation"), "stop-waiting.json")
    });
    guard("stop_waiting_truncated", &STOP, || {
        let c = s5("escalated");
        let question = format!("Which rule applies here? {}", "x".repeat(300));
        let mut escalations = format!(
            "{{\"plumb_escalations\":1}}\n{{\"dependent\":\"proc-archiving#step-1\",\"dependency\":\"rule-retention#period\",\"fp\":\"{S5_FP}\",\"question\":\"{S5_Q_PAIR}\"}}\n"
        );
        for i in 0..40 {
            let path = format!("procedures/extra-{i:02}.md");
            std::fs::write(
                c.1.join(&path),
                format!(
                    "---\nid: proc-extra-{i:02}\ntype: procedure\ntitle: Extra {i}\n---\n\n# Extra\n"
                ),
            )
            .unwrap();
            escalations.push_str(&format!(
                "{{\"finding\":{{\"path\":\"{path}\",\"rule\":\"constraint.min\",\"value\":\"0\"}},\"question\":\"{question}\"}}\n"
            ));
        }
        std::fs::write(c.1.join("plumb.escalations"), escalations).unwrap();
        stop(c, "stop-waiting.json")
    });
    guard("stop_passed_on", &STOP, || {
        let (d, p) = tmp();
        copy_dir(&fixture_dir("invoicing"), &p);
        copy_dir(
            &fixture_dir("passed-on-s1/changes/standard-term-45/files"),
            &p,
        );
        cli_ok(
            &p,
            &[
                "ack",
                "rule-reminders#first-reminder",
                "--on",
                "rule-payment-terms#standard-term",
                "--reason",
                "States no day count of its own.",
            ],
        );
        stop((d, p), "stop.json")
    });
    guard("stop_passed_on_escalated_origin", &STOP, || {
        let (d, p) = tmp();
        copy_dir(&fixture_dir("passed-on-origins/base"), &p);
        std::fs::remove_file(p.join("README.md")).ok();
        cli_ok(&p, &["lock"]);
        copy_dir(&fixture_dir("passed-on-origins/changes/v2/files"), &p);
        for o in ["rule-o1#s", "rule-o2#s"] {
            cli_ok(&p, &["ack", "rule-i#s", "--on", o, "--reason", "Holds."]);
        }
        cli_ok(
            &p,
            &[
                "escalate",
                "proc-x#step-1",
                "--on",
                "rule-i#s",
                "--origin",
                "rule-o2#s",
                "--question",
                "Does the reminder state the new rate?",
            ],
        );
        stop((d, p), "stop.json")
    });
}

// ---- working directories (hooks_cwd.rs; their JSON envelopes) ----

/// The invoicing corpus at `kb/` with the retention period edited, run from `kb/rules` with
/// `CLAUDE_PROJECT_DIR` set and `--root kb`.
fn edited_project(name: &str) -> Setup {
    let (d, p) = tmp();
    copy_dir(&fixture_dir("invoicing"), &p.join("kb"));
    let f = p.join("kb/rules/retention.md");
    let text = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, text.replace("for 7 years", "for 5 years")).unwrap();
    let cwd = p.join("kb/rules");
    let file = if name == "post-edit.json" {
        abs(&p, "kb/rules/retention.md")
    } else {
        String::new()
    };
    let stdin = recorded(name, &cwd, &file);
    Setup {
        dir: d,
        cwd,
        cpd: Some(p),
        stdin,
    }
}

#[test]
fn working_directory_outputs() {
    guard(
        "cwd_post_from_kb_rules",
        &["--root", "kb", "hook", "claude", "post-edit"],
        || edited_project("post-edit.json"),
    );
    guard(
        "cwd_stop_from_kb_rules",
        &["--root", "kb", "hook", "claude", "stop"],
        || edited_project("stop.json"),
    );
    guard(
        "cwd_post_without_project_dir",
        &["--root", "kb", "hook", "claude", "post-edit"],
        || {
            let mut s = edited_project("post-edit.json");
            s.cpd = None;
            s.cwd = s.cwd.parent().unwrap().to_path_buf();
            s
        },
    );
}

// ---- the version notice (cli_version.rs) ----

#[test]
fn version_notice_outputs() {
    let v = |event: &'static str| ["--expect-version", "9.9.9", "hook", "claude", event];
    guard("version_post_context", &v("post-edit"), || {
        post(
            corpus("hooks", Some("small-impact")),
            "rules/payment-terms.md",
        )
    });
    guard("version_post_silent", &v("post-edit"), || {
        let (d, p) = corpus("hooks", Some("small-impact"));
        let stdin = recorded("post-edit.json", &p, "../outside.md");
        setup_at(d, p, stdin)
    });
    guard("version_stop_block", &v("stop"), || {
        stop(corpus("hooks", Some("small-impact")), "stop.json")
    });
    guard("version_stop_silent", &v("stop"), || {
        stop(s5("acked-after-escalation"), "stop-waiting.json")
    });
    guard("version_stop_system_message", &v("stop"), || {
        stop(s5("finding-escalated"), "stop-waiting.json")
    });
    guard(
        "version_equal_changes_nothing",
        &[
            "--expect-version",
            env!("CARGO_PKG_VERSION"),
            "hook",
            "claude",
            "stop",
        ],
        || stop(corpus("hooks", Some("small-impact")), "stop.json"),
    );
}

// ---- plumb plugin (cli_plugin.rs) ----

/// `<tmp>/project` with the invoicing corpus at `kb/`; the project directory is the setup's
/// working directory.
fn plugin_project(prepare: impl Fn(&Path)) -> Setup {
    let (d, p) = tmp();
    let project = p.join("project");
    copy_dir(&fixture_dir("invoicing"), &project.join("kb"));
    prepare(&project);
    Setup {
        dir: d,
        cwd: project,
        cpd: None,
        stdin: String::new(),
    }
}

#[test]
fn plugin_outputs() {
    guard("plugin_layout_plugin", &["--root", "kb", "plugin"], || {
        plugin_project(|_| {})
    });
    guard(
        "plugin_layout_plugin_again",
        &["--root", "kb", "plugin"],
        || plugin_project(|p| cli_ok(p, &["--root", "kb", "plugin"])),
    );
    guard(
        "plugin_project_flag",
        &["--root", "kb", "plugin", "--project"],
        || plugin_project(|_| {}),
    );
    guard(
        "plugin_check_match",
        &["--root", "kb", "plugin", "--project", "--check"],
        || plugin_project(|p| cli_ok(p, &["--root", "kb", "plugin", "--project"])),
    );
    guard(
        "plugin_check_missing",
        &["--root", "kb", "plugin", "--check"],
        || plugin_project(|_| {}),
    );
    guard(
        "plugin_check_drift",
        &["--root", "kb", "plugin", "--project", "--check"],
        || {
            plugin_project(|p| {
                cli_ok(p, &["--root", "kb", "plugin", "--project"]);
                std::fs::write(p.join(".claude/plumb/hooks/hooks.json"), "{}\n").unwrap();
                std::fs::remove_file(p.join(".claude/plumb/.mcp.json")).unwrap();
            })
        },
    );
    guard(
        "plugin_layout_project",
        &["--root", "kb", "plugin", "--layout", "project"],
        || {
            plugin_project(|p| {
                std::fs::write(
                    p.join(".mcp.json"),
                    "{\"mcpServers\": {\"other\": {\"command\": \"other\"}}}\n",
                )
                .unwrap();
            })
        },
    );
    guard(
        "plugin_layout_project_check",
        &["--root", "kb", "plugin", "--layout", "project", "--check"],
        || plugin_project(|p| cli_ok(p, &["--root", "kb", "plugin", "--layout", "project"])),
    );
    guard(
        "plugin_usage_layout_project_with_project",
        &["--root", "kb", "plugin", "--layout", "project", "--project"],
        || plugin_project(|_| {}),
    );
    guard(
        "plugin_invalid_json",
        &["--root", "kb", "plugin", "--project"],
        || {
            plugin_project(|p| {
                std::fs::create_dir_all(p.join(".claude")).unwrap();
                std::fs::write(p.join(".claude/settings.json"), "{\"a\": 1,}\n").unwrap();
            })
        },
    );
    #[cfg(unix)]
    guard(
        "plugin_symlink",
        &["--root", "kb", "plugin", "--project"],
        || {
            plugin_project(|p| {
                std::fs::create_dir_all(p.join(".claude")).unwrap();
                std::fs::write(p.parent().unwrap().join("user.json"), "{}\n").unwrap();
                std::os::unix::fs::symlink(
                    p.parent().unwrap().join("user.json"),
                    p.join(".claude/settings.json"),
                )
                .unwrap();
            })
        },
    );
    guard(
        "plugin_root_outside_project",
        &["--root", "kb", "--project-dir", "sub", "plugin"],
        || plugin_project(|p| std::fs::create_dir_all(p.join("sub")).unwrap()),
    );
    guard("plugin_in_corpus", &["plugin"], || {
        let (d, p) = tmp();
        copy_dir(&fixture_dir("invoicing"), &p);
        let toml = std::fs::read_to_string(p.join("plumb.toml"))
            .unwrap()
            .replace(
                "exclude = [\"README.md\", \"drafts/**\", \"**/.*/**\"]",
                "exclude = [\"README.md\"]",
            );
        std::fs::write(p.join("plumb.toml"), toml).unwrap();
        Setup {
            dir: d,
            cwd: p,
            cpd: None,
            stdin: String::new(),
        }
    });
}

// ---- T003: no --host gives exactly examples/claude-code/ ----

/// Every file below `dir` (path → bytes), skipping `kb/`.
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let rel = p.strip_prefix(root).unwrap().to_str().unwrap().to_string();
            if rel == "kb" {
                continue;
            }
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// `plumb plugin` without `--host`, on a project with the example schema at `kb/`, writes
/// exactly the committed `examples/claude-code/plugin/` (with `--project`) and
/// `examples/claude-code/project/` (with `--layout project`) files: zero diff.
#[test]
fn no_host_writes_exactly_the_claude_code_examples() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/claude-code");
    for (name, args) in [
        ("plugin", &["--root", "kb", "plugin", "--project"][..]),
        (
            "project",
            &["--root", "kb", "plugin", "--layout", "project"][..],
        ),
    ] {
        let (_d, p) = tmp();
        std::fs::create_dir_all(p.join("kb")).unwrap();
        std::fs::write(p.join("kb/plumb.toml"), plumb_fixtures::EXAMPLE_SCHEMA).unwrap();
        let out = run_in(args, &p, None, "");
        assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
        let want = tree(&examples.join(name));
        assert!(!want.is_empty(), "examples/claude-code/{name} is empty");
        let have = tree(&p);
        assert_eq!(
            want.keys().collect::<Vec<_>>(),
            have.keys().collect::<Vec<_>>(),
            "examples/claude-code/{name}: paths"
        );
        for (path, bytes) in &want {
            assert!(
                have[path] == *bytes,
                "examples/claude-code/{name}/{path} differs from the generated file"
            );
        }
    }
}

// ---- the contract-test harness (T004, T005) on Claude Code ----

/// The harness runs a payload file against each named edit and reports stdout, exit code and
/// the files written; `host_text` reads Claude Code's texts.
#[test]
fn harness_runs_claude_code_payloads() {
    use common::hosts::{Hook, HostText, host_text, project, run_hook};
    let payloads = tempfile::tempdir().unwrap();
    let post_file = payloads.path().join("post.json");
    std::fs::write(
        &post_file,
        r#"{"hook_event_name":"PostToolUse","cwd":"{CWD}","tool_name":"Edit","tool_input":{"file_path":"{ROOT}/kb/rules/payment-terms.md"}}"#,
    )
    .unwrap();
    let stop_file = payloads.path().join("stop.json");
    std::fs::write(&stop_file, r#"{"hook_event_name":"Stop","cwd":"{CWD}"}"#).unwrap();
    let hook = |event| Hook {
        global: &["--root", "kb"],
        host: "claude",
        event,
        cwd: None,
        claude_project_dir: None,
    };
    // The edit of the contracts' examples: impact text, nothing written by post-edit; the stop
    // blocks and writes nothing.
    let p = project(Some("payment-terms-limits"));
    let run = run_hook(&p, &hook("post-edit"), &post_file);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    let text = host_text("claude", &run.stdout);
    assert!(
        text.agent.as_deref().is_some_and(|t| t.starts_with(
            "plumb: what changed in rules/payment-terms.md since the last lock (old → new):\n"
        )),
        "{text:?}"
    );
    assert_eq!(text.user, None);
    assert!(run.written.is_empty(), "{:?}", run.written.keys());
    let run = run_hook(&p, &hook("stop"), &stop_file);
    let text = host_text("claude", &run.stdout);
    assert!(
        text.agent
            .as_deref()
            .is_some_and(|t| t.starts_with("plumb: you cannot finish yet.\n")),
        "{text:?}"
    );
    assert!(run.written.is_empty(), "a blocked stop writes nothing");
    // Outside the corpus: silent; a complete stop on an unedited corpus rewrites the lock with
    // the same bytes (nothing reported as written) and prints nothing.
    let p = project(Some("outside-corpus"));
    assert!(p.root.join("src/main.rs").exists() && p.root.join(".git").is_dir());
    let run = run_hook(&p, &hook("stop"), &stop_file);
    assert_eq!(host_text("claude", &run.stdout), HostText::default());
    assert!(run.written.is_empty(), "{:?}", run.written.keys());
    // The other named edits apply.
    let p = project(Some("two-files"));
    let t = std::fs::read_to_string(p.kb.join("rules/retention.md")).unwrap();
    assert!(t.contains("for 5 years"));
    let p = project(Some("new-file"));
    assert!(p.kb.join("rules/new-rule.md").exists());
    let p = project(Some("delete-file"));
    assert!(!p.kb.join("rules/credit-notes.md").exists());
}

/// `host_text` reads each documented shape and rejects undocumented fields.
#[test]
fn host_text_reads_each_documented_shape() {
    use common::hosts::{HostText, host_text};
    let t = |agent: Option<&str>, user: Option<&str>| HostText {
        agent: agent.map(str::to_string),
        user: user.map(str::to_string),
    };
    let post = "{\"hookSpecificOutput\":{\"hookEventName\":\"PostToolUse\",\"additionalContext\":\"a\"}}\n";
    assert_eq!(host_text("claude", post), t(Some("a"), None));
    assert_eq!(host_text("codex", post), t(Some("a"), None));
    assert_eq!(
        host_text(
            "gemini",
            "{\"hookSpecificOutput\":{\"hookEventName\":\"AfterTool\",\"additionalContext\":\"a\"}}\n"
        ),
        t(Some("a"), None)
    );
    assert_eq!(
        host_text("gemini", "{\"decision\":\"deny\",\"reason\":\"r\"}\n"),
        t(Some("r"), None)
    );
    assert_eq!(
        host_text("copilot", "{\"decision\":\"block\",\"reason\":\"r\"}\n"),
        t(Some("r"), None)
    );
    assert_eq!(
        host_text("cursor", "{\"followup_message\":\"f\"}\n"),
        t(Some("f"), None)
    );
    assert_eq!(
        host_text("claude", "{\"systemMessage\":\"u\"}\n"),
        t(None, Some("u"))
    );
    assert_eq!(host_text("cursor", "{}\n"), HostText::default());
    assert_eq!(host_text("claude", ""), HostText::default());
    for (host, out) in [
        ("cursor", "{\"systemMessage\":\"u\"}\n"),
        ("copilot", "{\"systemMessage\":\"u\"}\n"),
        ("gemini", "{\"decision\":\"block\",\"reason\":\"r\"}\n"),
        ("claude", "{\"decision\":\"deny\",\"reason\":\"r\"}\n"),
    ] {
        let r = std::panic::catch_unwind(|| host_text(host, out));
        assert!(r.is_err(), "{host} accepted {out}");
    }
}

// ---- the duplicate-run guard: GitHub Copilot (T037, contracts/hosts/claude-code.md §2) ----

/// Copilot's own plumb stop hook as `plumb plugin --host copilot` writes it for the root `.`.
const COPILOT_HOOK: &str = "{\n  \"version\": 1,\n  \"hooks\": {\n    \"agentStop\": [\n      {\n        \"type\": \"command\",\n        \"bash\": \"plumb --expect-version 0.1.0 --project-dir \\\"$(git rev-parse --show-toplevel)\\\" --root \\\".\\\" hook copilot stop\",\n        \"timeoutSec\": 60\n      }\n    ]\n  }\n}\n";

/// `.github/hooks/plumb.json` below the setup's directory with `content`.
fn with_copilot_hook(s: Setup, content: &str) -> Setup {
    let dir = s.dir.path().join(".github/hooks");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plumb.json"), content).unwrap();
    s
}

/// A Copilot payload fixture (`tests/hosts/copilot/payloads/`) with `{CWD}` and `{FILE_PATH}`.
fn copilot_payload(name: &str, cwd: &Path, file: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/hosts/copilot/payloads")
        .join(name);
    std::fs::read_to_string(p)
        .unwrap()
        .replace("{FILE_PATH}", &js(file))
        .replace("{CWD}", &js(&cwd.to_string_lossy()))
        .trim_end()
        .to_string()
}

/// A stop setup with Copilot's Claude-format stop payload (top-level `timestamp`).
fn copilot_marked_stop(c: (tempfile::TempDir, PathBuf)) -> Setup {
    let (d, p) = c;
    let stdin = copilot_payload("claude_stop_with_timestamp.json", &p, "");
    setup_at(d, p, stdin)
}

/// The small-impact corpus with every stale pair acknowledged: the stop is complete and writes
/// the lock (as `stop_pass`).
fn passing_corpus() -> (tempfile::TempDir, PathBuf) {
    let c = corpus("hooks", Some("small-impact"));
    for (dependent, dependency) in [
        ("proc-approval#step-1", "rule-payment-terms#limits"),
        ("proc-archive", "rule-payment-terms"),
    ] {
        cli_ok(
            &c.1,
            &[
                "ack",
                dependent,
                "--on",
                dependency,
                "--reason",
                "Reviewed.",
            ],
        );
    }
    c
}

/// A silent run: no stdout, no lock written; `--format json` says `silent: true`.
const SILENT: &str = "== text: exit 0; locks: kb/plumb.lock: absent, plumb.lock: unchanged\n-- stdout\n\n-- stderr\n\n== json: exit 0; locks: kb/plumb.lock: absent, plumb.lock: unchanged\n-- stdout\n{\n  \"plumb_format\": 1,\n  \"command\": \"hook claude stop\",\n  \"complete\": true,\n  \"result\": {\n    \"claude\": null,\n    \"truncated\": false,\n    \"omitted\": 0,\n    \"silent\": true\n  },\n  \"errors\": []\n}\n\n-- stderr\n\n";

fn silent(args: &[&str], setup: impl Fn() -> Setup) -> String {
    format!("{}{}", one("text", args, &setup), one("json", args, &setup))
}

/// Copilot runs `.claude/settings.json` too: with its own plumb stop hook present, the Claude
/// stop adapter stays silent and writes nothing, blocked or complete.
#[test]
fn copilot_marker_with_copilot_stop_hook_is_silent() {
    let blocked = || {
        with_copilot_hook(
            copilot_marked_stop(corpus("hooks", Some("small-impact"))),
            COPILOT_HOOK,
        )
    };
    assert_eq!(silent(&STOP, blocked), SILENT);
    let complete = || with_copilot_hook(copilot_marked_stop(passing_corpus()), COPILOT_HOOK);
    assert_eq!(silent(&STOP, complete), SILENT);
    // With a version notice too: nothing is printed.
    let mut args = vec!["--expect-version", "9.9.9"];
    args.extend_from_slice(&STOP);
    let text = one("text", &args, &complete);
    assert_eq!(
        text,
        "== text: exit 0; locks: kb/plumb.lock: absent, plumb.lock: unchanged\n-- stdout\n\n-- stderr\n\n"
    );
}

/// Copilot's documented command fields (`bash`, `powershell`, `command`): each one holding
/// plumb's stop command is Copilot's own plumb stop hook.
#[test]
fn copilot_probe_accepts_every_command_field() {
    for field in ["bash", "powershell", "command"] {
        let probe = format!(
            "{{\"version\": 1, \"hooks\": {{\"agentStop\": [{{\"type\": \"command\", \"{field}\": \"plumb --root . hook copilot stop\"}}]}}}}\n"
        );
        let setup = || {
            with_copilot_hook(
                copilot_marked_stop(corpus("hooks", Some("small-impact"))),
                &probe,
            )
        };
        assert_eq!(silent(&STOP, setup), SILENT, "{field}");
    }
}

/// The marker without Copilot's own hook: the 002 behaviour, byte for byte (the pinned
/// `stop_block` and `stop_pass` outputs).
#[test]
fn copilot_marker_without_copilot_hook_acts() {
    guard("stop_block", &STOP, || {
        copilot_marked_stop(corpus("hooks", Some("small-impact")))
    });
    guard("stop_pass", &STOP, || copilot_marked_stop(passing_corpus()));
}

/// The post-edit adapter is never silenced: no host has a plumb post-edit hook of its own.
#[test]
fn marker_post_edit_always_acts() {
    guard("post_small", &POST, || {
        let (d, p) = corpus("hooks", Some("small-impact"));
        let file = abs(&p, "rules/payment-terms.md");
        let stdin = copilot_payload("claude_post_tool_use_with_timestamp.json", &p, &file);
        with_copilot_hook(setup_at(d, p, stdin), COPILOT_HOOK)
    });
}

/// An unreadable, unparseable or unrelated probe file counts as "not present": the adapter acts.
#[test]
fn marker_with_unparseable_probe_acts() {
    for probe in [
        "{",
        "[]",
        "{\"version\": 1, \"hooks\": {}}\n",
        "{\"version\": 1, \"hooks\": {\"agentStop\": {\"bash\": \"plumb hook copilot stop\"}}}\n",
        // Another event, or another command, is not Copilot's plumb stop hook.
        "{\"version\": 1, \"hooks\": {\"sessionEnd\": [{\"type\": \"command\", \"bash\": \"plumb hook copilot stop\"}]}}\n",
        "{\"version\": 1, \"hooks\": {\"agentStop\": [{\"type\": \"command\", \"bash\": \"plumb hook claude stop\"}]}}\n",
    ] {
        guard("stop_block", &STOP, || {
            with_copilot_hook(
                copilot_marked_stop(corpus("hooks", Some("small-impact"))),
                probe,
            )
        });
    }
    // A directory where the file should be: unreadable.
    guard("stop_block", &STOP, || {
        let s = copilot_marked_stop(corpus("hooks", Some("small-impact")));
        std::fs::create_dir_all(s.dir.path().join(".github/hooks/plumb.json")).unwrap();
        s
    });
}

/// Claude Code's documented payloads (no `timestamp`) with Copilot's plumb hook present: the
/// 002 outputs, byte for byte (the pinned `post_small`, `stop_block`, `stop_pass`).
#[test]
fn claude_payload_acts() {
    guard("post_small", &POST, || {
        with_copilot_hook(
            post(
                corpus("hooks", Some("small-impact")),
                "rules/payment-terms.md",
            ),
            COPILOT_HOOK,
        )
    });
    guard("stop_block", &STOP, || {
        with_copilot_hook(
            stop(corpus("hooks", Some("small-impact")), "stop.json"),
            COPILOT_HOOK,
        )
    });
    guard("stop_pass", &STOP, || {
        with_copilot_hook(stop(passing_corpus(), "stop.json"), COPILOT_HOOK)
    });
}

// ---- the double-run guard for Cursor (spec 005 T045, FR-013, research R10) ----

/// A Cursor payload fixture (`hosts/cursor/payloads/`).
fn cursor_payload(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/hosts/cursor/payloads")
        .join(name)
}

/// Cursor's own plumb stop hook in `.cursor/hooks.json` (as `plumb plugin --host cursor`
/// writes it, plus a user entry).
const CURSOR_HOOKS: &str = r#"{"version": 1, "hooks": {"stop": [{"command": "echo mine"}, {"command": "plumb --expect-version 0.1.0 --root \"kb\" hook cursor stop", "timeout": 60, "loop_limit": 5}]}}"#;

fn cursor_project(hooks: Option<&str>) -> common::hosts::HostProject {
    let p = common::hosts::project(Some("payment-terms-limits"));
    if let Some(h) = hooks {
        std::fs::create_dir_all(p.root.join(".cursor")).unwrap();
        std::fs::write(p.root.join(".cursor/hooks.json"), h).unwrap();
    }
    p
}

fn claude_hook<'a>(
    event: &'a str,
    global: &'a [&'a str],
    cpd: Option<&'a Path>,
) -> common::hosts::Hook<'a> {
    common::hosts::Hook {
        global,
        host: "claude",
        event,
        cwd: None,
        claude_project_dir: cpd,
    }
}

/// Cursor runs `plumb hook claude stop` from `.claude/settings.json` while its own plumb stop
/// hook is configured: nothing printed, nothing written; `--format json` says `silent`.
#[test]
fn cursor_marker_with_cursor_stop_hook_is_silent() {
    use common::hosts::run_hook;
    let p = cursor_project(Some(CURSOR_HOOKS));
    // A state in which the Claude adapter would block, and one in which it would write the lock.
    for global in [
        &["--root", "kb"][..],
        &["--root", "kb", "--expect-version", "9.9.9"],
    ] {
        let run = run_hook(
            &p,
            &claude_hook("stop", global, None),
            &cursor_payload("claude_stop_from_cursor.json"),
        );
        assert_eq!(
            (run.code, run.stdout.as_str(), run.stderr.as_str()),
            (0, "", "")
        );
        assert!(run.written.is_empty(), "{:?}", run.written.keys());
    }
    // The project directory from CLAUDE_PROJECT_DIR (run from kb/rules).
    let rules = p.kb.join("rules");
    let h = common::hosts::Hook {
        cwd: Some(&rules),
        ..claude_hook("stop", &["--root", "kb"], Some(&p.root))
    };
    let run = run_hook(&p, &h, &cursor_payload("claude_stop_from_cursor.json"));
    assert_eq!(run.stdout, "");
    let complete = cursor_project(Some(CURSOR_HOOKS));
    std::fs::copy(
        fixture_dir("invoicing/rules/payment-terms.md"),
        complete.kb.join("rules/payment-terms.md"),
    )
    .unwrap();
    std::fs::remove_file(complete.kb.join("plumb.snapshot")).unwrap();
    let run = run_hook(
        &complete,
        &claude_hook("stop", &["--root", "kb"], None),
        &cursor_payload("claude_stop_from_cursor.json"),
    );
    assert_eq!(run.stdout, "");
    assert!(
        run.written.is_empty(),
        "no lock or snapshot written: {:?}",
        run.written.keys()
    );
    let run = run_hook(
        &p,
        &claude_hook("stop", &["--root", "kb", "--format", "json"], None),
        &cursor_payload("claude_stop_from_cursor.json"),
    );
    let want = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/hosts/cursor/expected/claude_stop_silent.json.out"),
    )
    .unwrap();
    assert_eq!(run.stdout, want);
    // The guard can fail: the same run with Claude Code's own payload (no marker) acts.
    let run = common::hosts::run_hook_stdin(
        &p,
        &claude_hook("stop", &["--root", "kb"], None),
        "{\"hook_event_name\":\"Stop\"}",
    );
    assert!(
        run.stdout.starts_with("{\"decision\":\"block\""),
        "{}",
        run.stdout
    );
}

/// The marker alone is not enough: without Cursor's own plumb stop hook the Claude adapter
/// acts exactly as without the marker (byte-identical).
#[test]
fn cursor_marker_without_cursor_hook_acts() {
    use common::hosts::{run_hook, run_hook_stdin};
    let reference = |p: &common::hosts::HostProject| {
        run_hook_stdin(
            p,
            &claude_hook("stop", &["--root", "kb"], None),
            "{\"hook_event_name\":\"Stop\"}",
        )
    };
    for hooks in [
        None,
        // Cursor hooks without plumb's stop entry.
        Some(r#"{"version": 1, "hooks": {"stop": [{"command": "echo mine"}]}}"#),
        // plumb's Cursor entry under another event.
        Some(
            r#"{"version": 1, "hooks": {"afterFileEdit": [{"command": "plumb hook cursor stop"}]}}"#,
        ),
    ] {
        let p = cursor_project(hooks);
        let want = reference(&p);
        let run = run_hook(
            &p,
            &claude_hook("stop", &["--root", "kb"], None),
            &cursor_payload("claude_stop_from_cursor.json"),
        );
        assert_eq!(run.stdout, want.stdout, "{hooks:?}");
        assert!(
            run.stdout.starts_with("{\"decision\":\"block\""),
            "{hooks:?}"
        );
    }
}

/// An unreadable or unparseable `.cursor/hooks.json` counts as "not present": the adapter acts.
#[test]
fn cursor_marker_with_unparseable_probe_acts() {
    use common::hosts::run_hook;
    for hooks in [
        "{\"version\": 1, \"hooks\": {\"stop\": [",
        "plumb hook cursor stop",
    ] {
        let p = cursor_project(Some(hooks));
        let run = run_hook(
            &p,
            &claude_hook("stop", &["--root", "kb"], None),
            &cursor_payload("claude_stop_from_cursor.json"),
        );
        assert!(
            run.stdout.starts_with("{\"decision\":\"block\""),
            "{hooks:?}: {}",
            run.stdout
        );
    }
}

/// The post-edit adapter is never silenced (Cursor gets no plumb post-edit hook of its own).
#[test]
fn cursor_marker_post_edit_always_acts() {
    use common::hosts::{run_hook, run_hook_stdin};
    let p = cursor_project(Some(CURSOR_HOOKS));
    let run = run_hook(
        &p,
        &claude_hook("post-edit", &["--root", "kb"], None),
        &cursor_payload("claude_post_edit_from_cursor.json"),
    );
    let file = p.kb.join("rules/payment-terms.md");
    let plain = run_hook_stdin(
        &p,
        &claude_hook("post-edit", &["--root", "kb"], None),
        &format!(
            "{{\"tool_input\":{{\"file_path\":{}}}}}",
            serde_json::to_string(&file.to_string_lossy()).unwrap()
        ),
    );
    assert!(
        run.stdout.starts_with("{\"hookSpecificOutput\""),
        "{}",
        run.stdout
    );
    assert_eq!(run.stdout, plain.stdout);
}
