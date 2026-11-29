//! `plumb impact` text and JSON through the CLI layer (002 US9, T076; FR-037, FR-038). Every
//! expected line is hand-derived from the `impact-graph` fixture (its `expected-impact/*.json`
//! lists the same dependents): without `--changed` the target and its containers are "queried",
//! never "changed"; the findings warning counts only findings that remove something from the
//! graph.

mod common;

use std::path::Path;

use common::{assert_deterministic, fixture_dir, run_cli};
use plumb::fs::WalkdirLister;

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

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn impact_graph_copy() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("impact-graph"), dir.path());
    dir
}

fn replace(dir: &Path, rel: &str, from: &str, to: &str) {
    let p = dir.join(rel);
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains(from), "{rel} lacks {from:?}");
    std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
}

/// FR-037: no item is called "changed" without `--changed`; JSON says `queried: true`.
#[test]
fn plain_impact_lists_queried_items_not_changed_ones() {
    let out = assert_deterministic(
        &["impact", "rule-payment-terms#limits"],
        &fixture_dir("impact-graph"),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "queried rule-payment-terms\n\
         queried rule-payment-terms#limits\n\
         direct 1 proc-invoice-approval#step-1 (hard) via procedures/invoice-approval.md:10\n\
         direct 1 rule-discounts (hard) via rules/discounts.md:7\n\
         transitive 2 proc-collections (hard) via procedures/collections.md:7\n\
         transitive 2 proc-refunds#step-1 (hard) via procedures/refunds.md:13\n\
         plumb impact: review if `rule-payment-terms#limits` changes: 2 direct dependents, 2 transitive dependents\n\
         Covers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
    assert!(!out.stdout.contains("changed "), "{}", out.stdout);

    let out = assert_deterministic(
        &["--format", "json", "impact", "rule-payment-terms#limits"],
        &fixture_dir("impact-graph"),
    );
    assert_eq!(out.code, 0);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let r = &v["result"];
    assert_eq!(r["queried"], true);
    assert_eq!(r["graph_findings"], 0);
    assert_eq!(r["validation_findings"], 0);
    assert_eq!(
        r["changed"],
        serde_json::json!(["rule-payment-terms", "rule-payment-terms#limits"])
    );
    assert!(r.get("changed_against").is_none());
    // 003 FR-026: only declared references are followed.
    assert_eq!(r["covers"], "declared");
}

/// FR-037: with `--changed`, the items whose fingerprint differs are still called changed, and
/// `queried` is false. Editing the grace period changes the file, `#limits` and `#grace-period`;
/// the dependents are those of `expected-impact/grace-period.json`.
#[test]
fn changed_impact_still_says_changed() {
    let dir = impact_graph_copy();
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    replace(
        dir.path(),
        "rules/payment-terms.md",
        "A grace period of 14 days applies.",
        "A grace period of 10 days applies.",
    );
    let out = assert_deterministic(
        &["impact", "--changed", "rules/payment-terms.md"],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "changed rule-payment-terms\n\
         changed rule-payment-terms#grace-period\n\
         changed rule-payment-terms#limits\n\
         direct 1 proc-invoice-approval#step-1 (hard) via procedures/invoice-approval.md:10\n\
         direct 1 rule-discounts (hard) via rules/discounts.md:7\n\
         direct 1 rule-late-fees#fees (hard) via rules/late-fees.md:10\n\
         transitive 2 proc-collections (hard) via procedures/collections.md:7\n\
         transitive 2 proc-invoice-approval#step-2 (hard) via procedures/invoice-approval.md:16\n\
         transitive 2 proc-refunds#step-1 (hard) via procedures/refunds.md:13\n\
         plumb impact: 3 direct dependents, 3 transitive dependents of `rules/payment-terms.md`\n\
         Covers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
    let out = plumb(
        &[
            "--format",
            "json",
            "impact",
            "--changed",
            "rules/payment-terms.md",
        ],
        dir.path(),
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["queried"], false);
    assert_eq!(v["result"]["changed_against"], "committed");
}

/// FR-038: a fresh `plumb new procedure` does not meet `constraint.min` (every procedure
/// requires a rule) yet; that finding leaves the graph intact, so impact gives no warning.
#[test]
fn new_document_constraint_min_does_not_warn() {
    let dir = impact_graph_copy();
    let out = plumb(&["new", "procedure", "--title", "Credit notes"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(dir.path().join("procedures/credit-notes.md").is_file());
    // The finding is there: validate reports exactly the constraint.
    let out = plumb(&["--format", "json", "validate"], dir.path());
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let rules: Vec<&str> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    assert_eq!(rules, ["constraint.min"]);

    let out = assert_deterministic(&["impact", "proc-credit-notes"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "queried proc-credit-notes\n\
         plumb impact: review if `proc-credit-notes` changes: 0 direct dependents, 0 transitive dependents\n\
         Covers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
    let out = plumb(
        &["--format", "json", "impact", "proc-credit-notes"],
        dir.path(),
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["validation_findings"], 1);
    assert_eq!(v["result"]["graph_findings"], 0);
    assert_eq!(v["result"]["queried"], true);
}

/// FR-038: a reference to an unknown target is not an edge, so it can hide a dependent: here
/// `proc-refunds#step-1` (distance 2 through `rule-discounts`) drops out and the warning
/// appears. The procedure then also misses its required rule (`constraint.min`), which does
/// not count.
#[test]
fn dropped_reference_still_warns() {
    let dir = impact_graph_copy();
    replace(
        dir.path(),
        "procedures/refunds.md",
        "<!-- plumb:requires rule-discounts -->",
        "<!-- plumb:requires rule-discount -->",
    );
    let out = assert_deterministic(&["impact", "rule-payment-terms#limits"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "queried rule-payment-terms\n\
         queried rule-payment-terms#limits\n\
         direct 1 proc-invoice-approval#step-1 (hard) via procedures/invoice-approval.md:10\n\
         direct 1 rule-discounts (hard) via rules/discounts.md:7\n\
         transitive 2 proc-collections (hard) via procedures/collections.md:7\n\
         plumb impact: review if `rule-payment-terms#limits` changes: 2 direct dependents, 1 transitive dependent; \
         1 declared document, section or reference is missing from the graph, \
         so dependents may be missing: run `plumb validate`\n\
         Covers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
    let out = plumb(
        &["--format", "json", "impact", "rule-payment-terms#limits"],
        dir.path(),
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["validation_findings"], 2);
    assert_eq!(v["result"]["graph_findings"], 1);
}

/// The plain impact of `rule-payment-terms#limits` on the impact-graph fixture (as in
/// `plain_impact_lists_queried_items_not_changed_ones`), without any warning; `refunds_line` is
/// the line of the `requires rule-discounts` marker in procedures/refunds.md (13 unless a
/// mutation inserts lines above it).
fn limits_plain(refunds_line: u32) -> String {
    format!(
        "queried rule-payment-terms\n\
         queried rule-payment-terms#limits\n\
         direct 1 proc-invoice-approval#step-1 (hard) via procedures/invoice-approval.md:10\n\
         direct 1 rule-discounts (hard) via rules/discounts.md:7\n\
         transitive 2 proc-collections (hard) via procedures/collections.md:7\n\
         transitive 2 proc-refunds#step-1 (hard) via procedures/refunds.md:{refunds_line}\n\
         plumb impact: review if `rule-payment-terms#limits` changes: 2 direct dependents, 2 transitive dependents"
    )
}

/// 003 FR-026: the last line of every impact text result.
const DECLARED_ONLY: &str =
    "Covers declared references only; text that names an item without a reference: plumb mentions.";

const ONE_DROPPED: &str = "; 1 declared document, section or reference is missing from the graph, so dependents may be missing: run `plumb validate`";

/// A copy of impact-graph with one mutation, the single finding it causes (rule, value), and
/// whether that finding removes something from the graph.
fn mutated(mutation: &str) -> tempfile::TempDir {
    let dir = impact_graph_copy();
    let d = dir.path();
    let write = |rel: &str, text: &str| std::fs::write(d.join(rel), text).unwrap();
    match mutation {
        // Wrong prefix: still a valid ID, so the file is a node.
        "id-wrong-prefix" => write(
            "definitions/credit.md",
            "---\nid: defn-credit\ntype: definition\ntitle: Credit\n---\n# Credit\n",
        ),
        // Not a single value: no usable ID, so the file is not a node.
        "id-not-scalar" => write(
            "definitions/credit.md",
            "---\nid: [def-credit, def-debit]\ntype: definition\ntitle: Credit\n---\n# Credit\n",
        ),
        // A second anchor marker under a heading: the first anchor stays the section.
        "anchor-multiple" => replace(
            d,
            "procedures/refunds.md",
            "<!-- plumb:anchor step-1 -->\n",
            "<!-- plumb:anchor step-1 -->\n<!-- plumb:anchor step-one -->\n",
        ),
        // A duplicate `title` key: the second is dropped; nothing in the graph comes from it.
        "duplicate-title" => replace(
            d,
            "procedures/refunds.md",
            "title: Issue a refund\n",
            "title: Issue a refund\ntitle: Refund\n",
        ),
        // A duplicate `refs` key: the second map of references is dropped.
        "duplicate-refs" => replace(
            d,
            "procedures/refunds.md",
            "    - rule-late-fees\n",
            "    - rule-late-fees\nrefs:\n  see-also:\n    - def-invoice\n",
        ),
        // An anchor longer than the 40-character limit but still a slug: still a section.
        "anchor-too-long" => replace(
            d,
            "definitions/invoice.md",
            "A request for payment.\n",
            "A request for payment.\n\n## Notes\n<!-- plumb:anchor notes-on-the-meaning-of-an-invoice-in-this-handbook -->\n\nNotes.\n",
        ),
        // A malformed anchor marker after / before the valid one: it declares nothing.
        "malformed-after" => replace(
            d,
            "procedures/refunds.md",
            "<!-- plumb:anchor step-1 -->\n",
            "<!-- plumb:anchor step-1 -->\n<!-- plumb:anchor a b -->\n",
        ),
        "malformed-before" => replace(
            d,
            "procedures/refunds.md",
            "<!-- plumb:anchor step-1 -->\n",
            "<!-- plumb:anchor a b -->\n<!-- plumb:anchor step-1 -->\n",
        ),
        // A duplicate key named like a reference type, but outside `refs`.
        "nested-duplicate" => replace(
            d,
            "procedures/refunds.md",
            "title: Issue a refund\n",
            "title: Issue a refund\nnotes:\n  requires: 1\n  requires: 2\n",
        ),
        // A duplicate, empty `refs`: it declared no reference.
        "empty-refs-duplicate" => replace(
            d,
            "procedures/refunds.md",
            "    - rule-late-fees\n",
            "    - rule-late-fees\nrefs: {}\n",
        ),
        // A duplicate reference type inside `refs`: its item is dropped.
        "ref-type-duplicate" => replace(
            d,
            "procedures/refunds.md",
            "    - rule-late-fees\n",
            "    - rule-late-fees\n  see-also:\n    - def-invoice\n",
        ),
        // Flow-style `refs` list: two references on one line, one resolved and one not.
        "flow-refs" => replace(
            d,
            "procedures/refunds.md",
            "  see-also:\n    - rule-late-fees\n",
            "  see-also: [rule-late-fees, rule-nope]\n",
        ),
        // The same in block style (control): the unresolved item has its own line.
        "block-refs" => replace(
            d,
            "procedures/refunds.md",
            "    - rule-late-fees\n",
            "    - rule-late-fees\n    - rule-nope\n",
        ),
        // A second reference marker on its own line (control).
        "marker-own-line" => replace(
            d,
            "procedures/refunds.md",
            "<!-- plumb:requires rule-discounts -->\n",
            "<!-- plumb:requires rule-discounts -->\n<!-- plumb:requires rule-nope -->\n",
        ),
        // An anchor that is not a slug: rejected, the section is not a node.
        "anchor-rejected" => replace(
            d,
            "definitions/invoice.md",
            "A request for payment.\n",
            "A request for payment.\n\n## Notes\n<!-- plumb:anchor Notes_X -->\n\nNotes.\n",
        ),
        other => panic!("unknown mutation {other}"),
    }
    dir
}

/// FR-038 by construction: the warning counts declared documents, sections and references that
/// are missing from the graph, whatever findings fired. None of these mutations touches a dependent of
/// `#limits`, so the lines are those of the clean fixture (with the refunds marker moved down
/// by the lines a mutation inserts above it); only the warning differs.
#[test]
fn warning_depends_on_what_the_finding_dropped() {
    const MALFORMED: &str = "<!-- plumb:anchor a b -->";
    /// (mutation, expected findings as (rule, value), line of the refunds marker, warns)
    type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], u32, bool);
    let cases: [Case; 15] = [
        (
            "id-wrong-prefix",
            &[("id.format", "defn-credit")],
            13,
            false,
        ),
        (
            "anchor-multiple",
            &[("anchor.multiple", "step-one")],
            14,
            false,
        ),
        (
            "duplicate-title",
            &[("frontmatter.duplicate-key", "title")],
            14,
            false,
        ),
        (
            "anchor-too-long",
            &[(
                "anchor.format",
                "notes-on-the-meaning-of-an-invoice-in-this-handbook",
            )],
            13,
            false,
        ),
        (
            "malformed-after",
            &[("marker.malformed", MALFORMED)],
            14,
            false,
        ),
        (
            "malformed-before",
            &[("marker.malformed", MALFORMED)],
            14,
            false,
        ),
        (
            "nested-duplicate",
            &[
                ("field.unknown", "notes"),
                ("frontmatter.duplicate-key", "requires"),
            ],
            16,
            false,
        ),
        (
            "empty-refs-duplicate",
            &[("frontmatter.duplicate-key", "refs")],
            14,
            false,
        ),
        ("id-not-scalar", &[("id.format", "a list")], 13, true),
        (
            "duplicate-refs",
            &[("frontmatter.duplicate-key", "refs")],
            16,
            true,
        ),
        (
            "ref-type-duplicate",
            &[("frontmatter.duplicate-key", "see-also")],
            15,
            true,
        ),
        ("anchor-rejected", &[("anchor.format", "Notes_X")], 13, true),
        (
            "flow-refs",
            &[("ref.unknown-target", "rule-nope")],
            12,
            true,
        ),
        (
            "block-refs",
            &[("ref.unknown-target", "rule-nope")],
            14,
            true,
        ),
        (
            "marker-own-line",
            &[("ref.unknown-target", "rule-nope")],
            13,
            true,
        ),
    ];
    for (mutation, findings, refunds_line, removes) in cases {
        let dir = mutated(mutation);
        let out = plumb(&["--format", "json", "validate"], dir.path());
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        let found: Vec<(&str, &str)> = v["result"]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| (f["rule"].as_str().unwrap(), f["value"].as_str().unwrap()))
            .collect();
        assert_eq!(found, findings, "{mutation}");

        let out = assert_deterministic(&["impact", "rule-payment-terms#limits"], dir.path());
        assert_eq!(out.code, 0, "{mutation}: {}", out.stdout);
        let want = if removes {
            format!(
                "{}{ONE_DROPPED}\n{DECLARED_ONLY}\n",
                limits_plain(refunds_line)
            )
        } else {
            format!("{}\n{DECLARED_ONLY}\n", limits_plain(refunds_line))
        };
        assert_eq!(out.stdout, want, "{mutation}");
        let out = plumb(
            &["--format", "json", "impact", "rule-payment-terms#limits"],
            dir.path(),
        );
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(
            v["result"]["validation_findings"],
            findings.len(),
            "{mutation}"
        );
        assert_eq!(
            v["result"]["graph_findings"],
            usize::from(removes),
            "{mutation}"
        );
    }
}

/// Two well-formed reference markers on one line are both malformed (a marker must be alone on
/// its line), so neither reference is in the graph: `proc-refunds#step-1` drops out as a
/// dependent and both declarations count as missing.
#[test]
fn two_markers_on_one_line_count_both() {
    let dir = impact_graph_copy();
    replace(
        dir.path(),
        "procedures/refunds.md",
        "<!-- plumb:requires rule-discounts -->\n",
        "<!-- plumb:requires rule-discounts --><!-- plumb:requires rule-nope -->\n",
    );
    let out = assert_deterministic(&["impact", "rule-payment-terms#limits"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "queried rule-payment-terms\n\
         queried rule-payment-terms#limits\n\
         direct 1 proc-invoice-approval#step-1 (hard) via procedures/invoice-approval.md:10\n\
         direct 1 rule-discounts (hard) via rules/discounts.md:7\n\
         transitive 2 proc-collections (hard) via procedures/collections.md:7\n\
         plumb impact: review if `rule-payment-terms#limits` changes: 2 direct dependents, 1 transitive dependent; \
         2 declared documents, sections or references are missing from the graph, \
         so dependents may be missing: run `plumb validate`\n\
         Covers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
}

/// FR-030: a target that is an existing file outside the corpus root is refused with that
/// reason, the corpus root relative to the working directory and a concrete fix (not "no
/// knowledge file in the corpus"); `impact`, `impact --changed` and `requirements` alike. The
/// refusal is a result, so it carries no absolute path (Principle I).
#[test]
fn target_file_outside_the_root_is_explained() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("kb")).unwrap();
    copy_dir(&fixture_dir("impact-graph"), &dir.path().join("kb"));
    std::fs::write(dir.path().join("outside.md"), "# Outside\n").unwrap();
    assert_eq!(plumb(&["--root", "kb", "lock"], dir.path()).code, 0);
    let line = "error: ref.unknown-target: `outside.md` is a file outside the corpus root `kb` (both relative to the working directory) [outside.md] — fix: pass a knowledge file below `kb`, a document ID or `<id>#<anchor>`; for a file of another corpus, pass --root <dir>";
    for (args, summary) in [
        (
            &["--root", "kb", "impact", "outside.md"][..],
            "plumb impact: target `outside.md` refused",
        ),
        (
            &["--root", "kb", "impact", "--changed", "outside.md"][..],
            "plumb impact: target `outside.md` refused",
        ),
    ] {
        let out = plumb(args, dir.path());
        assert_eq!(out.code, 1, "{args:?}: {}", out.stdout);
        assert_eq!(out.stdout, format!("{line}\n{summary}\n"), "{args:?}");
    }
    let out = plumb(&["--root", "kb", "requirements", "outside.md"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.starts_with(&format!("{line}\n")),
        "{}",
        out.stdout
    );
    let out = plumb(
        &["--root", "kb", "--format", "json", "impact", "outside.md"],
        dir.path(),
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        v["result"]["refused"],
        serde_json::json!({
            "rule": "ref.unknown-target",
            "value": "outside.md",
            "message": "`outside.md` is a file outside the corpus root `kb` (both relative to the working directory)",
            "fix": "pass a knowledge file below `kb`, a document ID or `<id>#<anchor>`; for a file of another corpus, pass --root <dir>"
        })
    );
    assert!(!out.stdout.contains(dir.path().to_str().unwrap()));
}

// ---- 003 T024: unlinked mentions of the queried items and dependents (FR-011) -------------

/// The invoicing mention (`procedures/dunning.md` line 29, column 49) as impact's entry block.
const DUNNING_MENTION: &str = "named without a declared reference: procedures/dunning.md:29:49  proc-dunning#step-2 names rule-payment-terms#standard-term (address), no declared reference
  link:  plumb link proc-dunning#step-2 '<requires|see-also|uses-term>' rule-payment-terms#standard-term
  or mark as a plain mention:  <!-- plumb:mention rule-payment-terms#standard-term -->
  or record as not a link:  plumb notlink proc-dunning#step-2 rule-payment-terms#standard-term --text rule-payment-terms#standard-term --reason '<why it is not a link>'
";

fn dunning_mention_json() -> serde_json::Value {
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
}

/// US1 scenario 3: the dependents are unchanged and the mention of the queried
/// `#standard-term` follows them; exit 0.
#[test]
fn impact_lists_the_unlinked_mention_of_the_target() {
    let dir = fixture_dir("invoicing");
    let out = assert_deterministic(&["impact", "rule-payment-terms#standard-term"], &dir);
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        format!(
            "queried rule-payment-terms\n\
             queried rule-payment-terms#standard-term\n\
             direct 1 proc-customer-onboarding#terms (hard) via procedures/customer-onboarding.md:21\n\
             direct 1 proc-invoice-approval#step-1 (hard) via procedures/invoice-approval.md:16\n\
             direct 1 proc-invoice-approval#step-2 (hard) via procedures/invoice-approval.md:23\n\
             direct 1 rule-reminders#first-reminder (hard) via rules/reminders.md:15\n\
             transitive 2 proc-dunning#step-1 (hard) via procedures/dunning.md:19\n\
             {DUNNING_MENTION}\
             plumb impact: review if `rule-payment-terms#standard-term` changes: 4 direct dependents, 1 transitive dependent; 1 unlinked mention of these items (advisory)\n\
             Covers declared references only; text that names an item without a reference: plumb mentions.\n"
        )
    );
    let out = assert_deterministic(
        &[
            "--format",
            "json",
            "impact",
            "rule-payment-terms#standard-term",
        ],
        &dir,
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["mentions"], dunning_mention_json());
    // The mention is not a dependent.
    let dependents: Vec<&str> = ["direct", "transitive", "soft"]
        .iter()
        .flat_map(|k| v["result"][k].as_array().unwrap())
        .map(|e| e["address"].as_str().unwrap())
        .collect();
    assert!(!dependents.contains(&"proc-dunning#step-2"));
}

/// Eval Q2 shape: the queried regulation article is not named, but its dependent
/// `rule-payment-terms#standard-term` is.
#[test]
fn impact_lists_mentions_of_dependents() {
    let dir = fixture_dir("invoicing");
    let out = assert_deterministic(
        &[
            "--format",
            "json",
            "impact",
            "reg-late-payment-act#article-3",
        ],
        &dir,
    );
    assert_eq!(out.code, 0);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        v["result"]["direct"][0]["address"],
        "rule-payment-terms#standard-term"
    );
    assert_eq!(v["result"]["mentions"], dunning_mention_json());
    // Nothing names `rule-payment-terms#limits`'s dependents in impact-graph.
    let out = plumb(
        &["--format", "json", "impact", "rule-payment-terms#limits"],
        &fixture_dir("impact-graph"),
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["mentions"], serde_json::json!([]));
}

/// With `--soft`, mentions of the soft referrers are listed too: `procedures/credit-note.md`
/// (line 25, column 5) names `proc-dunning`, a soft referrer of `def-grace-period`.
#[test]
fn impact_soft_lists_mentions_of_soft_referrers() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), dir.path());
    replace(
        dir.path(),
        "procedures/credit-note.md",
        "needs no new approval.\n",
        "needs no new approval.\n\nSee proc-dunning.\n",
    );
    let out = assert_deterministic(&["impact", "def-grace-period"], dir.path());
    assert_eq!(
        out.stdout,
        "queried def-grace-period\nplumb impact: review if `def-grace-period` changes: 0 direct dependents, 0 transitive dependents\nCovers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
    let out = assert_deterministic(&["impact", "--soft", "def-grace-period"], dir.path());
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        "queried def-grace-period\n\
         soft 1 proc-dunning (soft) via procedures/dunning.md:8\n\
         soft 1 rule-late-interest (soft) via rules/late-interest.md:7\n\
         soft 1 rule-payment-terms#grace-period (soft) via rules/payment-terms.md:24\n\
         named without a declared reference: procedures/credit-note.md:25:5  proc-credit-note#step-2 names proc-dunning (address), no declared reference\n  \
         link:  plumb link proc-credit-note#step-2 '<requires|see-also|uses-term>' proc-dunning\n  \
         or mark as a plain mention:  <!-- plumb:mention proc-dunning -->\n  \
         or record as not a link:  plumb notlink proc-credit-note#step-2 proc-dunning --text proc-dunning --reason '<why it is not a link>'\n\
         plumb impact: review if `def-grace-period` changes: 0 direct dependents, 0 transitive dependents, 3 soft referrers; 1 unlinked mention of these items (advisory)\n\
         Covers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
}
