//! 002 US4 `plumb requirements` (T053): text and JSON goldens, refused targets as in impact,
//! exit codes, and the requirements on stale entries (eval S5). Every expected output is
//! written by hand from the fixture (tests/fixtures/requirements/README.md) and the contracts.

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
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

const LATE_SOFT_TEXT: &str = r"item rule-terms
item rule-terms#detail
item rule-terms#late
item rule-terms#payment
direct 1 reg-act#article-1 (hard) via rules/terms.md:15 (rule-terms#payment requires) — text: ## Article 1\n<!-- plumb:anchor article-1 -->\n\nPayment within 60 days.\n\n
direct 1 reg-act#article-2 (hard) via rules/terms.md:28 (rule-terms#detail requires) — text: ## Article 2\n<!-- plumb:anchor article-2 -->\n<!-- plumb:requires reg-base#s1 -->\n\nInterest after the grace period.\n
direct 1 reg-base (hard) via rules/terms.md:7 (rule-terms requires) — text: # Base\n\n## S1\n<!-- plumb:anchor s1 -->\n\nDefinitions.\n\n## S2\n<!-- plumb:anchor s2 -->\n\nScope.\n
direct 1 reg-base#s1 (hard) via rules/terms.md:7 (rule-terms requires) — text: ## S1\n<!-- plumb:anchor s1 -->\n\nDefinitions.\n\n
direct 1 rule-interest#rate (hard) via rules/terms.md:21 (rule-terms#late requires) — text: ## Rate\n<!-- plumb:anchor rate -->\n<!-- plumb:requires reg-act#article-1 -->\n<!-- plumb:relates rule-pair#x -->\n\nInterest is 8%.\n
transitive 2 rule-pair#x (hard) via rules/interest.md:11 (rule-interest#rate relates)
soft 1 reg-act (soft) via rules/terms.md:9 (rule-terms see-also) — text: # Act\n\n## Article 1\n<!-- plumb:anchor article-1 -->\n\nPayment within 60 days.\n\n## Article 2\n<!-- plumb:anchor article-2 -->\n<!-- plumb:requires reg-base#s1 -->\n\nInterest after the grace period.\n
soft 1 reg-base#s2 (soft) via rules/terms.md:22 (rule-terms#late see-also) — text: ## S2\n<!-- plumb:anchor s2 -->\n\nScope.\n
cycle 2 (rule-interest#rate, rule-pair#x): rule-interest#rate -> rule-pair#x -> rule-interest#rate (allowed)
plumb requirements: 5 direct requirements, 1 transitive requirement of `rule-terms#late`, 2 soft targets
Covers declared references only; text that names an item without a reference: plumb mentions.
";

#[test]
fn text_golden_with_soft() {
    let out = plumb(
        &["requirements", "rule-terms#late", "--soft"],
        &fixture_dir("requirements"),
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout, LATE_SOFT_TEXT);
    assert_eq!(out.stderr, "");
}

const RATE_JSON: &str = r###"{
  "plumb_format": 1,
  "command": "requirements",
  "complete": true,
  "result": {
    "target": "rule-interest#rate",
    "items": [
      "rule-interest",
      "rule-interest#rate"
    ],
    "direct": [
      {
        "address": "reg-act#article-1",
        "distance": 1,
        "class": "hard",
        "via": [
          {
            "from": "rule-interest#rate",
            "type": "requires",
            "path": "rules/interest.md",
            "line": 10
          }
        ],
        "text": "## Article 1\n<!-- plumb:anchor article-1 -->\n\nPayment within 60 days.\n\n"
      },
      {
        "address": "rule-pair#x",
        "distance": 1,
        "class": "hard",
        "via": [
          {
            "from": "rule-interest#rate",
            "type": "relates",
            "path": "rules/interest.md",
            "line": 11
          }
        ],
        "text": "## X\n<!-- plumb:anchor x -->\n<!-- plumb:relates rule-interest#rate -->\n\nKept consistent with the rate.\n"
      }
    ],
    "transitive": [],
    "soft": [],
    "cycles": [
      {
        "members": [
          "rule-interest#rate",
          "rule-pair#x"
        ],
        "example": [
          {
            "from": "rule-interest#rate",
            "to": "rule-pair#x",
            "kind": "ref",
            "type": "relates",
            "path": "rules/interest.md",
            "line": 11
          },
          {
            "from": "rule-pair#x",
            "to": "rule-interest#rate",
            "kind": "ref",
            "type": "relates",
            "path": "rules/pair.md",
            "line": 10
          }
        ],
        "allowed": true,
        "disallowed": []
      }
    ],
    "soft_requested": false,
    "refused": null,
    "mentions": [],
    "covers": "declared"
  },
  "errors": []
}
"###;

#[test]
fn json_golden_with_cycle() {
    let out = plumb(
        &["--format", "json", "requirements", "rule-interest#rate"],
        &fixture_dir("requirements"),
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout, RATE_JSON);
}

const REFUSED_JSON: &str = r#"{
  "plumb_format": 1,
  "command": "requirements",
  "complete": true,
  "result": {
    "target": "rule-terms#lat",
    "items": [],
    "direct": [],
    "transitive": [],
    "soft": [],
    "cycles": [],
    "soft_requested": false,
    "refused": {
      "rule": "ref.unknown-anchor",
      "value": "rule-terms#lat",
      "message": "`rule-terms` has no section with anchor `lat`",
      "fix": "pass a document ID, `<id>#<anchor>`, or the corpus-relative path of a knowledge file",
      "suggestion": "rule-terms#late"
    },
    "mentions": [],
    "covers": "declared"
  },
  "errors": []
}
"#;

/// Refused targets are reported like impact's, with exit 1.
#[test]
fn refused_targets_as_impact() {
    let dir = fixture_dir("requirements");
    let out = plumb(
        &["--format", "json", "requirements", "rule-terms#lat"],
        &dir,
    );
    assert_eq!(out.code, 1);
    assert_eq!(out.stdout, REFUSED_JSON);
    let out = plumb(&["requirements", "rule-terms#lat"], &dir);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "error: ref.unknown-anchor: `rule-terms` has no section with anchor `lat` [rule-terms#lat] — fix: pass a document ID, `<id>#<anchor>`, or the corpus-relative path of a knowledge file (did you mean `rule-terms#late`?)\n\
         plumb requirements: target `rule-terms#lat` refused\n"
    );
    // The same refusal text as impact gives (apart from the summary line).
    let imp = plumb(&["impact", "rule-terms#lat"], &dir);
    assert_eq!(imp.stdout.lines().next(), out.stdout.lines().next());
    // A deleted target (in the lock, gone from the corpus).
    let out = plumb(&["requirements", "reg-gone"], &dir);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "error: ref.deleted-target: `reg-gone` no longer exists; it was at `regulations/gone.md` at the last lock [reg-gone] — fix: pass the address it was moved or renamed to\n\
         plumb requirements: target `reg-gone` refused\n"
    );
}

/// A path relative to the working directory is accepted like impact's; a file target lists the
/// file and all its sections as items.
#[test]
fn path_relative_to_the_working_directory() {
    let dir = fixture_dir("requirements");
    let out = plumb(
        &["--root", dir.to_str().unwrap(), "requirements", "terms.md"],
        &dir.join("rules"),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    let items: Vec<&str> = out
        .stdout
        .lines()
        .filter_map(|l| l.strip_prefix("item "))
        .collect();
    assert_eq!(
        items,
        [
            "rule-terms",
            "rule-terms#detail",
            "rule-terms#early",
            "rule-terms#late",
            "rule-terms#other",
            "rule-terms#payment"
        ]
    );
    assert_eq!(
        out.stdout.lines().rev().take(2).collect::<Vec<_>>(),
        [
            "Covers declared references only; text that names an item without a reference: plumb mentions.",
            "plumb requirements: 7 direct requirements, 1 transitive requirement of `rules/terms.md`"
        ]
    );
}

/// An unreadable corpus file: exit 5, the result is incomplete.
#[test]
fn input_error_exits_5() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("requirements"), dir.path());
    std::fs::write(
        dir.path().join("rules/bad.md"),
        b"---\nid: rule-bad\xff\n---\n",
    )
    .unwrap();
    let out = plumb(&["requirements", "rule-terms#early"], dir.path());
    assert_eq!(out.code, 5, "{}", out.stdout);
    assert!(
        out.stdout.ends_with(
            "plumb requirements: 3 direct requirements, 0 transitive requirements of `rule-terms#early` (incomplete: some input could not be processed)\n\
             Covers declared references only; text that names an item without a reference: plumb mentions.\n"
        ),
        "{}",
        out.stdout
    );
}

/// Agent eval follow-up: a whole-document requirement shows the document's body, not its
/// frontmatter (keys, refs); blank lines between the closing `---` and the body are skipped,
/// as a section's text starts at its heading.
#[test]
fn document_requirement_text_is_the_body() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("requirements"), dir.path());
    std::fs::write(
        dir.path().join("regulations/base.md"),
        "---\nid: reg-base\ntype: regulation\ntitle: Base\n---\n\n\n# Base\n\nOnly this.\n",
    )
    .unwrap();
    let out = plumb(
        &["--format", "json", "requirements", "rule-terms"],
        dir.path(),
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let base: Vec<&serde_json::Value> = v["result"]["direct"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["address"] == "reg-base")
        .collect();
    assert_eq!(base.len(), 1, "{}", out.stdout);
    assert_eq!(base[0]["text"], "# Base\n\nOnly this.\n");
}

/// Eval S3: the payment term's regulation article, with its text.
#[test]
fn invoicing_s3_standard_term() {
    let out = plumb(
        &["requirements", "rule-payment-terms#standard-term"],
        &fixture_dir("invoicing"),
    );
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        r"item rule-payment-terms
item rule-payment-terms#standard-term
direct 1 reg-late-payment-act#article-3 (hard) via rules/payment-terms.md:17 (rule-payment-terms#standard-term requires) — text: ## Article 3 — Maximum payment term\n<!-- plumb:anchor article-3 -->\n\nA payment term agreed between businesses shall not exceed 60 calendar days from the invoice\ndate. A longer term in a contract or in general terms and conditions is void.\n\n
plumb requirements: 1 direct requirement, 0 transitive requirements of `rule-payment-terms#standard-term`
Covers declared references only; text that names an item without a reference: plumb mentions.
"
    );
}

const S5_ARTICLE_2: &str = r"## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n";

/// The old → new text `stale` shows before the requirements (002 US2): rule-retention#period
/// from the committed snapshot (rules/retention.md lines 9–15), its line 5 7 → 5 years.
const PERIOD_DIFF: &str = "  rule-retention#period: old → new text:\n  @@ -3,5 +3,5 @@\n   <!-- plumb:requires reg-record-retention#article-2 -->\n   \n  -We keep every issued and received invoice, with its credit notes and payment records, for 7 years\n  +We keep every issued and received invoice, with its credit notes and payment records, for 5 years\n   from the end of the financial year in which it was issued.\n   \n";

/// A copy of the invoicing corpus with `rule-retention#period` changed from 7 to 5 years.
fn s5_corpus() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), dir.path());
    let p = dir.path().join("rules/retention.md");
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains("for 7 years"));
    std::fs::write(&p, text.replace("for 7 years", "for 5 years")).unwrap();
    dir
}

/// Eval S5 (FR-027): the stale entry lists the direct requirements of the changed dependency,
/// with their current text ("7 years").
#[test]
fn invoicing_s5_stale_entry_requirements() {
    let dir = s5_corpus();
    let out = plumb(&["stale"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "unresolved: proc-archiving#step-1 depends on rule-retention#period (changed since the baseline)\n\
             {PERIOD_DIFF}  \
             direct 1 reg-record-retention#article-2 (hard) via rules/retention.md:11 (rule-retention#period requires) — text: {S5_ARTICLE_2}\n\
             plumb stale: 1 unresolved, 0 escalated, 0 updated, 0 acknowledged (baseline: committed lock)\n\
             Covers declared hard references only; soft references never make anything stale.\n"
        )
    );
    let out = plumb(&["--format", "json", "stale"], dir.path());
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let entry = &v["result"]["entries"][0];
    assert_eq!(entry["dependent"], "proc-archiving#step-1");
    assert_eq!(
        entry["requirements"],
        serde_json::json!([{
            "address": "reg-record-retention#article-2",
            "distance": 1,
            "class": "hard",
            "via": [{
                "from": "rule-retention#period",
                "type": "requires",
                "path": "rules/retention.md",
                "line": 11
            }],
            "text": "## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n"
        }])
    );
    // `plumb requirements rule-retention#period` gives the same entry (quickstart 3.2).
    let out = plumb(
        &["--format", "json", "requirements", "rule-retention#period"],
        dir.path(),
    );
    let q: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(q["result"]["direct"], entry["requirements"]);
}

/// 002 FR-030: an unreadable corpus file is reported with the working directory and the
/// resolved path, like every other command.
#[cfg(unix)]
#[test]
fn unreadable_file_error_names_cwd_and_resolved_path() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("requirements"), dir.path());
    let p = dir.path().join("rules/locked.md");
    std::fs::write(&p, "---\nid: rule-locked\n---\n").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&p).is_ok() {
        return; // running as root: the file stays readable
    }
    let out = plumb(
        &["--format", "json", "requirements", "rule-terms"],
        dir.path(),
    );
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let e = &v["errors"][0];
    assert_eq!(e["path"], "rules/locked.md");
    assert_eq!(e["cwd"], dir.path().to_str().unwrap());
    assert!(
        e["resolved"].as_str().unwrap().ends_with("rules/locked.md"),
        "{e}"
    );
}

// ---- 003 T024: unlinked mentions in the queried item's own text (FR-011) -----------------

/// `requirements proc-dunning#step-2` lists the mention in its own text after the
/// requirements; `proc-dunning#step-1` has none. Exit codes unchanged (0).
#[test]
fn requirements_lists_mentions_in_its_own_text() {
    let dir = fixture_dir("invoicing");
    let out = plumb(&["requirements", "proc-dunning#step-2"], &dir);
    assert_eq!(out.code, 0);
    let tail: Vec<&str> = out.stdout.lines().rev().take(6).collect::<Vec<_>>();
    assert_eq!(
        tail.into_iter().rev().collect::<Vec<_>>(),
        [
            "mention in this text without a declared reference: procedures/dunning.md:29:49  proc-dunning#step-2 names rule-payment-terms#standard-term (address), no declared reference",
            "  link:  plumb link proc-dunning#step-2 '<requires|see-also|uses-term>' rule-payment-terms#standard-term",
            "  or mark as a plain mention:  <!-- plumb:mention rule-payment-terms#standard-term -->",
            "  or record as not a link:  plumb notlink proc-dunning#step-2 rule-payment-terms#standard-term --text rule-payment-terms#standard-term --reason '<why it is not a link>'",
            "plumb requirements: 2 direct requirements, 1 transitive requirement of `proc-dunning#step-2`; 1 unlinked mention in this text (advisory)",
            "Covers declared references only; text that names an item without a reference: plumb mentions.",
        ]
    );
    let out = plumb(
        &["--format", "json", "requirements", "proc-dunning#step-2"],
        &dir,
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        v["result"]["mentions"],
        serde_json::json!([{
            "path": "procedures/dunning.md",
            "line": 29,
            "column": 49,
            "source": "proc-dunning#step-2",
            "target": "rule-payment-terms#standard-term",
            "kind": "address",
            "text": "rule-payment-terms#standard-term",
            "status": "unlinked",
            "ref_type": null,
            "link_command": "plumb link proc-dunning#step-2 '<requires|see-also|uses-term>' rule-payment-terms#standard-term",
            "marker": "<!-- plumb:mention rule-payment-terms#standard-term -->",
            "notlink_command": "plumb notlink proc-dunning#step-2 rule-payment-terms#standard-term --text rule-payment-terms#standard-term --reason '<why it is not a link>'"
        }])
    );
    for target in ["proc-dunning#step-1", "rule-payment-terms#standard-term"] {
        let out = plumb(&["--format", "json", "requirements", target], &dir);
        assert_eq!(out.code, 0);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(v["result"]["mentions"], serde_json::json!([]), "{target}");
    }
    // The file includes its sections.
    let out = plumb(&["--format", "json", "requirements", "proc-dunning"], &dir);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["mentions"].as_array().unwrap().len(), 1);
}
