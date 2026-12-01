//! `plumb check` through the CLI layer (002 T071; FR-010, FR-034, SC-011; contracts/cli.md,
//! contracts/output-json.md `check`). Fixture: `tests/fixtures/escalate-s5/` (base plus variant
//! overlays). Exit codes, text and JSON are written by hand; the stop-hook equality assertion
//! (SC-011) compares `check` with `hook claude stop` on the same tree.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const Q_PAIR: &str = "rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?";
const Q_FINDING: &str =
    "Which rule does the disputed-invoice procedure carry out? None exists yet.";
const MIN_MESSAGE: &str = "constraint \"Every procedure carries out at least one rule.\": a procedure needs at least 1 `requires` reference to a rule, found 0";
const MIN_FIX: &str = "add `requires` references to a rule (plumb link)";
const CAVEAT: &str = "reg-record-retention#article-2 still requires 7 years; rule-retention#period (5 years) needs a legal review.";
const PAIR_OPTIONS: &str = "For each unresolved stale dependent below, in this order: (1) update the dependent; (2) acknowledge it only if it still holds, with a true reason: plumb ack <dependent> --on <dependency> --reason \"…\"; (3) if the decision belongs to the user, escalate it with the question for the user: plumb escalate <dependent> --on <dependency> --question \"…\".";
const FINDING_OPTIONS: &str = "For each validation finding below: (1) fix it; or (2) if only the user can decide, escalate it with the question for the user: plumb escalate --finding <path> --rule <rule> --value <value> --question \"…\".";
/// rule-retention#period's old → new text (002 US2): the line-level diff of the section from
/// the committed snapshot (7 years) to now (`years`), indented under its entry.
fn diff(years: &str) -> String {
    format!(
        "  rule-retention#period: old → new text:\n  @@ -3,5 +3,5 @@\n   <!-- plumb:requires reg-record-retention#article-2 -->\n   \n  -We keep every issued and received invoice, with its credit notes and payment records, for 7 years\n  +We keep every issued and received invoice, with its credit notes and payment records, for {years} years\n   from the end of the financial year in which it was issued.\n   "
    )
}

/// The unresolved pair with its diff, then (002 US4) the changed dependency's direct
/// requirement with its current text.
fn unresolved_pair(years: &str) -> String {
    format!(
        "1 unresolved stale dependent: its hard dependency changed since the last lock.\n- proc-archiving#step-1 depends on rule-retention#period (changed): plumb ack proc-archiving#step-1 --on rule-retention#period --reason \"…\" | plumb escalate proc-archiving#step-1 --on rule-retention#period --question \"…\"\n{}\nThe changed dependencies must stay consistent with their direct requirements (current text):\n- rule-retention#period requires reg-record-retention#article-2 (hard) via rules/retention.md:11 (rule-retention#period requires) — text: ## Article 2 — Retention period for invoices\\n<!-- plumb:anchor article-2 -->\\n\\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\\nof the financial year in which they were issued.\\n\\n",
        diff(years)
    )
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

fn s5(variant: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("escalate-s5/base"), dir.path());
    if let Some(v) = variant {
        copy_dir(&fixture_dir("escalate-s5").join(v), dir.path());
    }
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

/// `hook claude stop` with a minimal Stop input.
fn stop(args: &[&str], cwd: &Path) -> common::Output {
    let env = plumb::Env {
        cwd: cwd.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: None,
        home: None,
    };
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb"];
    full.extend_from_slice(args);
    full.extend_from_slice(&["hook", "claude", "stop"]);
    let code = plumb::run_io(full, &env, &mut "{}".as_bytes(), &mut o, &mut e);
    common::Output {
        code,
        stdout: String::from_utf8(o).unwrap(),
        stderr: String::from_utf8(e).unwrap(),
    }
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

/// Every file under `dir`, path → bytes.
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, rel: &str, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let p = entry.unwrap().path();
            let name = format!("{rel}{}", p.file_name().unwrap().to_string_lossy());
            if p.is_dir() {
                walk(&p, &format!("{name}/"), out);
            } else {
                out.insert(name, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, "", &mut out);
    out
}

/// The variants, their exit code and the full text output of `plumb check`, by hand.
fn cases() -> Vec<(Option<&'static str>, i32, String)> {
    let blocked_mixed = format!(
        "plumb: you cannot finish yet.\n{PAIR_OPTIONS}\n{FINDING_OPTIONS}\n{}\nFix the 1 validation finding in files you changed:\n- fix: procedures/refunds.md:1: constraint.min: {MIN_MESSAGE} [0] — fix: {MIN_FIX} | plumb escalate --finding procedures/refunds.md --rule constraint.min --value 0 --question \"…\"\nAlready escalated, waiting on the user (not for you to resolve): procedures/disputes.md constraint.min [0].\nplumb check: blocked — 1 unresolved dependent, 1 validation finding in files changed since the last lock; 1 escalated item waiting on the user\n",
        unresolved_pair("5")
    );
    vec![
        (
            None,
            1,
            format!(
                "plumb: you cannot finish yet.\n{PAIR_OPTIONS}\n{}\nplumb check: blocked — 1 unresolved dependent, 0 validation findings in files changed since the last lock\n",
                unresolved_pair("5")
            ),
        ),
        (
            Some("escalated"),
            6,
            format!(
                "plumb: waiting on your decision — the agent escalated 1 item to you. plumb lock and the CI checks keep failing until each one is updated, acknowledged or fixed:\n- proc-archiving#step-1 depends on rule-retention#period (changed): {Q_PAIR}\n{}\nplumb check: waiting on the user — 1 escalated item the user must decide, nothing else is open\n",
                diff("5")
            ),
        ),
        (
            Some("finding-escalated"),
            6,
            format!(
                "plumb: waiting on your decision — the agent escalated 2 items to you. plumb lock and the CI checks keep failing until each one is updated, acknowledged or fixed:\n- proc-archiving#step-1 depends on rule-retention#period (changed): {Q_PAIR}\n{}\n- procedures/disputes.md:1: constraint.min [0]: {Q_FINDING}\nplumb check: waiting on the user — 2 escalated items the user must decide, nothing else is open\n",
                diff("5")
            ),
        ),
        (Some("blocked-mixed"), 1, blocked_mixed),
        (
            Some("dependency-changed-again"),
            1,
            format!(
                "plumb: you cannot finish yet.\n{PAIR_OPTIONS}\n{}\nplumb check: blocked — 1 unresolved dependent, 0 validation findings in files changed since the last lock\n",
                unresolved_pair("6")
            ),
        ),
        (
            Some("acked-after-escalation"),
            0,
            "plumb check: complete — nothing is open\n".to_string(),
        ),
        (
            Some("complete-caveat"),
            0,
            format!(
                "plumb: caveats of acknowledgements added since the last lock:\n- proc-archiving#step-1 on rule-retention#period: {CAVEAT}\nplumb check: complete — nothing is open\n"
            ),
        ),
    ]
}

/// Exit 0/6/1 and the text output on every US1 fixture; `check` writes nothing.
#[test]
fn outcomes_and_text() {
    for (variant, code, text) in cases() {
        let dir = s5(variant);
        let before = tree(dir.path());
        let out = plumb(&["check"], dir.path());
        assert_eq!(out.code, code, "{variant:?}: {}", out.stdout);
        assert_eq!(out.stdout, text, "{variant:?}");
        assert_eq!(out.stderr, "");
        let json = plumb(&["--format", "json", "check"], dir.path());
        assert_eq!(json.code, code, "{variant:?}");
        assert_eq!(
            tree(dir.path()),
            before,
            "{variant:?}: check writes nothing"
        );
    }
}

/// SC-011: `check` and the stop hook reach the same outcome and list the same items: the
/// hook's block reason or user message is exactly `check`'s text before its summary line.
#[test]
fn same_items_as_the_stop_hook() {
    for (variant, _, _) in cases() {
        let dir = s5(variant);
        let check_text = plumb(&["check"], dir.path());
        let check_json = json_of(&plumb(&["--format", "json", "check"], dir.path()));
        let hook_json = json_of(&stop(&["--format", "json"], dir.path()));
        assert_eq!(
            check_json["result"]["outcome"], hook_json["result"]["outcome"],
            "{variant:?}"
        );
        let claude = &hook_json["result"]["claude"];
        let message = claude["reason"]
            .as_str()
            .or(claude["systemMessage"].as_str())
            .map(|m| format!("{m}\n"))
            .unwrap_or_default();
        let summary = check_text.stdout.lines().last().unwrap().len() + 1;
        assert_eq!(
            check_text.stdout[..check_text.stdout.len() - summary],
            message,
            "{variant:?}"
        );
        assert_eq!(
            claude.get("decision").is_some(),
            check_json["result"]["outcome"] == "blocked",
            "{variant:?}"
        );
    }
}

/// The JSON result is the `Completion` (contracts/output-json.md `check`), by hand for the
/// mixed case.
#[test]
fn json_result() {
    let dir = s5(Some("blocked-mixed"));
    let v = json_of(&plumb(&["--format", "json", "check"], dir.path()));
    let finding = |path: &str, question: Option<&str>| {
        json!({
            "rule": "constraint.min", "path": path, "line": 1, "value": "0",
            "message": MIN_MESSAGE, "fix": MIN_FIX, "related": [], "escalation_question": question
        })
    };
    assert_eq!(v["command"], "check");
    assert_eq!(v["complete"], true);
    assert_eq!(v["errors"], json!([]));
    let r = &v["result"];
    let keys: Vec<&str> = r.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "outcome",
            "unresolved",
            "findings",
            "escalated_pairs",
            "escalated_findings",
            "new_caveats",
            "untouched_findings"
        ]
    );
    assert_eq!(r["outcome"], "blocked");
    assert_eq!(r["unresolved"][0]["dependent"], "proc-archiving#step-1");
    assert_eq!(r["unresolved"].as_array().unwrap().len(), 1);
    // 002 US2: the full old and new text of the changed period (rules/retention.md lines 9–15).
    let period = |years: &str| {
        format!(
            "## Period\n<!-- plumb:anchor period -->\n<!-- plumb:requires reg-record-retention#article-2 -->\n\nWe keep every issued and received invoice, with its credit notes and payment records, for {years} years\nfrom the end of the financial year in which it was issued.\n\n"
        )
    };
    assert_eq!(
        r["unresolved"][0]["change"],
        json!({
            "address": "rule-retention#period",
            "old": {"text": period("7")},
            "new": {"text": period("5")}
        })
    );
    assert_eq!(
        r["findings"],
        json!([finding("procedures/refunds.md", None)])
    );
    assert_eq!(r["escalated_pairs"], json!([]));
    assert_eq!(
        r["escalated_findings"],
        json!([finding("procedures/disputes.md", Some(Q_FINDING))])
    );
    assert_eq!(r["new_caveats"], json!([]));
    assert_eq!(r["untouched_findings"], 0);
}

/// Input errors: no outcome is computed (never pass on partial input), exit 5, `result: null`.
#[test]
fn input_errors_exit_5() {
    let dir = s5(Some("escalated"));
    std::fs::write(
        dir.path().join("plumb.acks"),
        "{\"plumb_acks\":1}\nnot json\n",
    )
    .unwrap();
    let out = plumb(&["check"], dir.path());
    assert_eq!(out.code, 5);
    assert_eq!(
        out.stdout,
        "error (acks): plumb.acks:2: not a JSON object\nplumb check: could not check completion (input errors above); fix them and run plumb check again\n"
    );
    let v = json_of(&plumb(&["--format", "json", "check"], dir.path()));
    assert_eq!(v["result"], Value::Null);
    assert_eq!(v["complete"], false);
    assert_eq!(v["errors"][0]["kind"], "acks");
}

/// No corpus: exit 3, like every command.
#[test]
fn no_corpus_exit_3() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(plumb(&["check"], dir.path()).code, 3);
}

/// Without a lock every file counts as changed: the summary does not speak of "the last lock".
#[test]
fn no_lock_summary() {
    let dir = s5(Some("blocked-mixed"));
    std::fs::remove_file(dir.path().join("plumb.lock")).unwrap();
    let out = plumb(&["check"], dir.path());
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout.lines().last().unwrap(),
        "plumb check: blocked — 0 unresolved dependents, 1 validation finding; 1 escalated item waiting on the user"
    );
}

/// 003 T025 (FR-008, FR-012): an unlinked mention in a touched file changes neither `check`
/// nor the stop hook: the same edit with and without the name gives the same outputs (status
/// alone proposes linking it).
#[test]
fn mentions_change_neither_check_nor_the_stop_hook() {
    let edited = |sentence: &str| {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&fixture_dir("invoicing"), dir.path());
        let p = dir.path().join("procedures/credit-note.md");
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("needs no new approval.\n"));
        std::fs::write(
            &p,
            text.replace(
                "needs no new approval.\n",
                &format!("needs no new approval.\n\n{sentence}\n"),
            ),
        )
        .unwrap();
        dir
    };
    let named = edited("See proc-dunning.");
    let plain = edited("See the dunning.");
    for args in [&["check"][..], &["--format", "json", "check"][..]] {
        let (a, b) = (plumb(args, named.path()), plumb(args, plain.path()));
        assert_eq!((a.code, &a.stdout), (b.code, &b.stdout), "{args:?}");
        assert_eq!(a.code, 0, "{}", a.stdout);
    }
    let status = |d: &Path| json_of(&plumb(&["--format", "json", "status"], d));
    assert_eq!(
        status(named.path())["result"]["next_step"]["kind"],
        "link-mentions"
    );
    assert_eq!(status(plain.path())["result"]["next_step"]["kind"], "lock");
    // The stop hook (last: on `complete` it records the lock).
    let (a, b) = (stop(&[], named.path()), stop(&[], plain.path()));
    assert_eq!((a.code, &a.stdout), (b.code, &b.stdout));
    assert_eq!(
        std::fs::read(named.path().join("plumb.lock")).is_ok(),
        std::fs::read(plain.path().join("plumb.lock")).is_ok()
    );
}

// ---- 009: draft entries block (spec FR-007; contracts/cli.md "Changed outputs") -----------

/// `draft-schema/base/` locked, then `drafts/plumb.toml` put in place: no corpus file touched.
fn locked_with_drafts() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("draft-schema/base"), dir.path());
    let out = run_cli(&["lock"], dir.path(), &WalkdirLister, None);
    assert_eq!(out.code, 0, "{}", out.stdout);
    std::fs::copy(
        fixture_dir("draft-schema/drafts/plumb.toml"),
        dir.path().join("plumb.toml"),
    )
    .unwrap();
    dir
}

const DRAFT_FIX: &str = "decide, edit the table, then delete its draft line";

/// `plumb.toml` always counts as touched: the draft entries block `check` and `lock` although
/// no corpus file changed since the lock.
#[test]
fn draft_entries_block_check_and_lock() {
    let dir = locked_with_drafts();
    let entry = |line: u32, q: &str, table: &str| {
        format!(
            "- fix: plumb.toml:{line}: schema.draft: {q} [{table}] — fix: {DRAFT_FIX} | plumb escalate --finding plumb.toml --rule schema.draft --value {table} --question \"…\"\n"
        )
    };
    let out = run_cli(&["check"], dir.path(), &WalkdirLister, None);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        [
            "plumb: you cannot finish yet.\n".to_string(),
            "For each validation finding below: (1) fix it; or (2) if only the user can decide, escalate it with the question for the user: plumb escalate --finding <path> --rule <rule> --value <value> --question \"…\".\n".to_string(),
            "Fix the 4 validation findings in files you changed:\n".to_string(),
            entry(6, "Confirm the scope of the knowledge base.", "corpus"),
            entry(29, "Say when a document is a rule.", "doc_types.rule"),
            entry(34, "Say what the title records.", "doc_types.rule.fields.title"),
            entry(75, "Keep see-also or remove it.", "ref_types.see-also"),
            "plumb check: blocked — 0 unresolved dependents, 4 validation findings in files changed since the last lock\n".to_string(),
        ]
        .concat()
    );

    let out = run_cli(
        &["check", "--format", "json"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 1);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    let f = |line: u32, value: &str, message: &str| {
        json!({
            "rule": "schema.draft", "path": "plumb.toml", "line": line, "value": value,
            "message": message, "fix": DRAFT_FIX, "related": [], "escalation_question": null
        })
    };
    assert_eq!(
        v["result"],
        json!({
            "outcome": "blocked",
            "unresolved": [],
            "findings": [
                f(6, "corpus", "Confirm the scope of the knowledge base."),
                f(29, "doc_types.rule", "Say when a document is a rule."),
                f(34, "doc_types.rule.fields.title", "Say what the title records."),
                f(75, "ref_types.see-also", "Keep see-also or remove it."),
            ],
            "escalated_pairs": [],
            "escalated_findings": [],
            "new_caveats": [],
            "untouched_findings": 0
        })
    );

    let lock = std::fs::read(dir.path().join("plumb.lock")).unwrap();
    let out = run_cli(&["lock"], dir.path(), &WalkdirLister, None);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(std::fs::read(dir.path().join("plumb.lock")).unwrap(), lock);
}

/// An escalated draft entry waits on the user (exit 6), like any escalated finding.
#[test]
fn escalated_draft_entry_waits_on_the_user() {
    let dir = locked_with_drafts();
    let path = dir.path().join("plumb.toml");
    let mut text = std::fs::read_to_string(&path).unwrap();
    for line in [
        "draft = \"Confirm the scope of the knowledge base.\"\n",
        "draft = \"Say what the title records.\"\n",
        "draft = \"Keep see-also or remove it.\"\n",
    ] {
        text = text.replacen(line, "", 1);
    }
    std::fs::write(&path, text).unwrap();
    let out = run_cli(
        &[
            "escalate",
            "--finding",
            "plumb.toml",
            "--rule",
            "schema.draft",
            "--value",
            "doc_types.rule",
            "--question",
            "Which documents are rules?",
        ],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = run_cli(&["check"], dir.path(), &WalkdirLister, None);
    assert_eq!(out.code, 6, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "plumb: waiting on your decision — the agent escalated 1 item to you. plumb lock and the CI checks keep failing until each one is updated, acknowledged or fixed:\n- plumb.toml:28: schema.draft [doc_types.rule]: Which documents are rules?\nplumb check: waiting on the user — 1 escalated item the user must decide, nothing else is open\n"
    );
}
