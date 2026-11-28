//! US6 (T094): `new`, `link` and `rename-id` edit plans against hand-written expectations
//! (`tests/fixtures/{scaffold,renames,moved-sections}/expected/*.expected`): Story 6 scenarios 1–7,
//! idempotent `link`, and "a rename alone makes nothing stale and nothing touched" (FR-005a).

mod common;

use std::collections::BTreeMap;

use common::{fixture_dir, load_fixture};
use plumb_core::Corpus;
use plumb_core::canon::source_hash;
use plumb_core::edit::{Edit, link, new_doc, rename_id};
use plumb_core::lockfile::{read_lock, render};
use plumb_core::model::RelPath;
use plumb_core::stale::stale;
use plumb_core::validate::validate;

/// A hand-written expected file: `expected/<rel>.expected` (the suffix keeps it out of the
/// corpus, which includes every `.md` file).
fn expected(fixture: &str, rel: &str) -> String {
    std::fs::read_to_string(
        fixture_dir(fixture)
            .join("expected")
            .join(format!("{rel}.expected")),
    )
    .unwrap()
}

fn with_acks(name: &str, mut c: Corpus) -> Corpus {
    if let Ok(t) = std::fs::read_to_string(fixture_dir(name).join("plumb.acks")) {
        c.acks = Some(t);
    }
    c
}

/// The fixture with a lock written from its current files (real fingerprints).
fn locked(name: &str) -> Corpus {
    let mut c = with_acks(name, load_fixture(name));
    let (lock, errors) = read_lock(&render(&c));
    assert!(errors.is_empty());
    c.lock = Some(lock);
    c
}

fn rel(p: &str) -> RelPath {
    RelPath::new(p).unwrap()
}

/// Paths the plan writes, with their kind, as plain strings.
fn edits(e: &Edit) -> Vec<(String, &'static str)> {
    e.result
        .edits
        .iter()
        .map(|x| (x.path.to_string(), x.kind))
        .collect()
}

fn refused(e: &Edit) -> (String, Option<String>, Option<u32>, String, Option<String>) {
    let r = e.result.refused.as_ref().expect("refused");
    (
        r.rule.as_str().to_string(),
        r.path.as_ref().map(|p| p.to_string()),
        r.line,
        r.value.clone(),
        r.suggestion.clone(),
    )
}

/// Files whose lock `src` differs from their content (touched, FR-024).
fn touched(c: &Corpus) -> Vec<String> {
    let lock = c.lock.as_ref().unwrap();
    let mut out: Vec<String> = c
        .files()
        .iter()
        .filter(|(p, text)| {
            !lock
                .nodes
                .values()
                .any(|n| n.path == **p && n.src.as_deref() == Some(source_hash(text).as_str()))
        })
        .map(|(p, _)| p.to_string())
        .collect();
    out.sort();
    out
}

// ---------------------------------------------------------------- new (scenarios 1–2)

/// Scenario 1: an ID in the schema's format, the file in the type's `dir`, every required
/// field present; required values the user must fill in are listed (and are the only findings).
#[test]
fn new_creates_a_valid_file_with_required_fields() {
    let c = load_fixture("scaffold");
    let e = new_doc(&c, "rule", "Late fees", None);
    assert!(e.result.refused.is_none());
    assert_eq!(edits(&e), [("rules/late-fees.md".to_string(), "create")]);
    assert_eq!(
        e.new.as_ref().unwrap().id.as_deref(),
        Some("rule-late-fees")
    );
    assert_eq!(e.new.as_ref().unwrap().fill_in, ["owner"]);
    let after = e.plan.apply(&c);
    assert_eq!(
        after.files()[&rel("rules/late-fees.md")],
        expected("scaffold", "new-late-fees.md")
    );
    let findings: Vec<_> = validate(&after)
        .result
        .findings
        .iter()
        .map(|f| (f.rule.as_str(), f.path.to_string(), f.line, f.value.clone()))
        .collect();
    assert_eq!(
        findings,
        [(
            "field.missing",
            "rules/late-fees.md".to_string(),
            5,
            "owner".to_string()
        )]
    );
}

/// A new procedure lists the constraint it does not meet yet (at least one `requires`).
#[test]
fn new_lists_unmet_constraints() {
    let c = load_fixture("scaffold");
    let e = new_doc(&c, "procedure", "Collect payments", None);
    let after = e.plan.apply(&c);
    assert_eq!(
        after.files()[&rel("procedures/collect-payments.md")],
        expected("scaffold", "new-procedure.md")
    );
    let n = e.new.as_ref().unwrap();
    assert!(n.fill_in.is_empty());
    assert_eq!(
        n.constraints,
        ["Every procedure carries out at least one rule."]
    );
}

/// R6: non-ASCII characters are separators; an explicit `--id` works where the slug is empty;
/// a long slug is cut at a hyphen within `slug_max_len`.
#[test]
fn new_slugs_per_r6() {
    let c = load_fixture("scaffold");
    let e = new_doc(&c, "rule", "Zahlungsfrist für Überweisungen", None);
    let after = e.plan.apply(&c);
    assert_eq!(
        after.files()[&rel("rules/zahlungsfrist-f-r-berweisungen.md")],
        expected("scaffold", "new-non-ascii.md")
    );
    let e = new_doc(&c, "rule", "€", Some("rule-euro"));
    assert_eq!(
        e.plan.apply(&c).files()[&rel("rules/euro.md")],
        expected("scaffold", "new-euro.md")
    );
    let title =
        "A very long title that keeps going and going well beyond the sixty character limit";
    let e = new_doc(&c, "rule", title, None);
    assert_eq!(
        e.new.as_ref().unwrap().id.as_deref(),
        Some("rule-a-very-long-title-that-keeps-going-and-going-well-beyond-the")
    );
}

/// Scenario 2 and the other refusals of `new`: nothing is written.
#[test]
fn new_refusals() {
    let c = load_fixture("scaffold");
    type Want = (
        &'static str,
        Option<&'static str>,
        Option<u32>,
        &'static str,
        Option<&'static str>,
    );
    let cases: [(&str, &str, Option<&str>, Want); 5] = [
        // The generated ID exists: refused with the colliding file named.
        (
            "rule",
            "Payment Terms",
            None,
            (
                "id.duplicate",
                Some("rules/payment-terms.md"),
                Some(2),
                "rule-payment-terms",
                None,
            ),
        ),
        // An explicit ID that exists.
        (
            "rule",
            "X",
            Some("rule-discounts"),
            (
                "id.duplicate",
                Some("rules/discounts.md"),
                Some(2),
                "rule-discounts",
                None,
            ),
        ),
        // No ASCII letter or digit: empty slug, `--id` required.
        ("rule", "€ — ✓", None, ("id.format", None, None, "", None)),
        // An explicit ID with the wrong prefix.
        (
            "rule",
            "X",
            Some("proc-x"),
            ("id.format", None, None, "proc-x", None),
        ),
        // Unknown type, with the hint validation would give.
        (
            "rulle",
            "X",
            None,
            ("type.unknown", None, None, "rulle", Some("rule")),
        ),
    ];
    for (t, title, id, want) in cases {
        let e = new_doc(&c, t, title, id);
        let got = refused(&e);
        let want = (
            want.0.to_string(),
            want.1.map(str::to_string),
            want.2,
            want.3.to_string(),
            want.4.map(str::to_string),
        );
        assert_eq!(got, want, "{t} {title} {id:?}");
        assert!(e.result.edits.is_empty());
        assert!(e.plan.is_empty());
    }
    let e = new_doc(&c, "rule", "Payment Terms", None);
    assert!(
        e.result
            .refused
            .as_ref()
            .unwrap()
            .message
            .contains("rules/payment-terms.md"),
        "{:?}",
        e.result.refused
    );
}

// ---------------------------------------------------------------- link (scenarios 3–5)

/// Scenario 3: a file source gets a frontmatter `refs` entry, a section source a marker in
/// its heading's marker block; validation passes afterwards.
#[test]
fn link_inserts_frontmatter_refs_and_markers() {
    let c = load_fixture("scaffold");
    assert!(validate(&c).result.findings.is_empty());
    for (source, t, target, path, file) in [
        (
            "rule-payment-terms",
            "uses-term",
            "def-invoice",
            "rules/payment-terms.md",
            "link-file-new-refs.md",
        ),
        (
            "rule-payment-terms#limits",
            "requires",
            "reg-act#a1",
            "rules/payment-terms.md",
            "link-section.md",
        ),
        // Writing into an existing list sorts it; the other lists keep their order.
        (
            "rule-discounts",
            "requires",
            "reg-act#a1",
            "rules/discounts.md",
            "link-sorted-list.md",
        ),
        // A new reference type is appended to the `refs` map.
        (
            "rule-discounts",
            "uses-term",
            "def-invoice",
            "rules/discounts.md",
            "link-new-type.md",
        ),
    ] {
        let e = link(&c, source, t, target);
        assert!(e.result.refused.is_none(), "{:?}", e.result.refused);
        assert_eq!(edits(&e), [(path.to_string(), "modify")]);
        let after = e.plan.apply(&c);
        assert_eq!(
            after.files()[&rel(path)],
            expected("scaffold", file),
            "{source} {t} {target}"
        );
        assert!(
            validate(&after).result.findings.is_empty(),
            "{:#?}",
            validate(&after).result.findings
        );
    }
}

/// Scenario 4: the same link again changes nothing.
#[test]
fn link_is_idempotent() {
    let c = load_fixture("scaffold");
    for (source, t, target) in [
        ("rule-discounts", "requires", "rule-payment-terms"),
        ("rule-discounts", "see-also", "def-invoice"),
    ] {
        let e = link(&c, source, t, target);
        assert!(e.result.refused.is_none());
        assert!(
            e.result.edits.is_empty() && e.plan.is_empty(),
            "{source} {t} {target}"
        );
    }
    let once = link(&c, "rule-payment-terms#limits", "requires", "reg-act#a1")
        .plan
        .apply(&c);
    let twice = link(&once, "rule-payment-terms#limits", "requires", "reg-act#a1");
    assert!(twice.result.edits.is_empty() && twice.plan.is_empty());
}

/// Scenario 5: unknown ID, anchor or reference type is refused with the finding and
/// suggestion validation would give for that reference (at the line it would be written on);
/// an unknown or malformed source is refused without a location.
#[test]
fn link_refusals_match_validation() {
    let c = load_fixture("scaffold");
    type Want = (
        &'static str,
        Option<&'static str>,
        Option<u32>,
        &'static str,
        Option<&'static str>,
    );
    let cases: [(&str, &str, &str, Want); 6] = [
        // def-invoice gets a new refs block: `refs:` 5, `see-also:` 6, item 7.
        (
            "def-invoice",
            "see-also",
            "rule-payment-term",
            (
                "ref.unknown-target",
                Some("definitions/invoice.md"),
                Some(7),
                "rule-payment-term",
                Some("rule-payment-terms"),
            ),
        ),
        (
            "def-invoice",
            "see-also",
            "rule-payment-terms#limts",
            (
                "ref.unknown-anchor",
                Some("definitions/invoice.md"),
                Some(7),
                "rule-payment-terms#limts",
                Some("rule-payment-terms#limits"),
            ),
        ),
        (
            "def-invoice",
            "sea-also",
            "rule-payment-terms",
            (
                "ref.unknown-type",
                Some("definitions/invoice.md"),
                Some(7),
                "sea-also",
                Some("see-also"),
            ),
        ),
        // Regulations never depend on procedures (forbid): the constraint finding.
        (
            "reg-act",
            "requires",
            "proc-pay",
            (
                "constraint.forbid",
                Some("regulations/act.md"),
                Some(7),
                "proc-pay",
                None,
            ),
        ),
        // The source must exist.
        (
            "rule-nope",
            "requires",
            "def-invoice",
            ("ref.unknown-target", None, None, "rule-nope", None),
        ),
        // A target that cannot be written as a reference.
        (
            "def-invoice",
            "see-also",
            "Rule Payment",
            ("ref.malformed", None, None, "Rule Payment", None),
        ),
    ];
    for (source, t, target, want) in cases {
        let e = link(&c, source, t, target);
        let want = (
            want.0.to_string(),
            want.1.map(str::to_string),
            want.2,
            want.3.to_string(),
            want.4.map(str::to_string),
        );
        assert_eq!(refused(&e), want, "{source} {t} {target}");
        assert!(e.plan.is_empty());
    }
}

// ---------------------------------------------------------------- rename-id (scenarios 6–7)

fn assert_files(after: &Corpus, fixture: &str, case: &str, paths: &[&str]) {
    for p in paths {
        assert_eq!(
            after.files()[&rel(p)],
            expected(fixture, &format!("{case}/{p}")),
            "{case} {p}"
        );
    }
}

/// Scenario 6: the file, every reference (frontmatter and markers), the acknowledgements and
/// the lock are rewritten in one plan; validation passes, nothing is stale or touched; lock
/// entries keep their fingerprints under the new addresses.
#[test]
fn rename_id_rewrites_everything_in_one_plan() {
    let c = locked("renames");
    let before_lock = c.lock.clone().unwrap();
    let e = rename_id(&c, "rule-payment-terms", "rule-payment-conditions");
    assert!(e.result.refused.is_none(), "{:?}", e.result.refused);
    assert_eq!(
        edits(&e),
        [
            // 003 T027: listed only for its inline mention marker.
            ("definitions/invoice.md".to_string(), "modify"),
            ("plumb.acks".to_string(), "modify"),
            ("plumb.lock".to_string(), "modify"),
            ("procedures/collect.md".to_string(), "modify"),
            ("rules/late-fees.md".to_string(), "modify"),
            ("rules/payment-terms.md".to_string(), "modify"),
        ]
    );
    let after = e.plan.apply(&c);
    // 003 T027 (FR-038): mention markers, in the marker block and inline (two on one line), are
    // rewritten in the same step as the reference markers; the text is not.
    assert_files(
        &after,
        "renames",
        "rename-id",
        &[
            "rules/payment-terms.md",
            "rules/late-fees.md",
            "procedures/collect.md",
            "definitions/invoice.md",
        ],
    );
    assert_eq!(
        after.acks.as_deref(),
        Some(expected("renames", "rename-id/plumb.acks").as_str())
    );
    // Lock: the same fingerprints under the new addresses; every other node unchanged.
    let lock = after.lock.as_ref().unwrap();
    let rename = |a: &str| a.replacen("rule-payment-terms", "rule-payment-conditions", 1);
    let want: BTreeMap<String, String> = before_lock
        .nodes
        .iter()
        .map(|(a, n)| (rename(a.as_str()), n.fp.clone()))
        .collect();
    let got: BTreeMap<String, String> = lock
        .nodes
        .iter()
        .map(|(a, n)| (a.to_string(), n.fp.clone()))
        .collect();
    assert_eq!(got, want);
    assert!(
        lock.edges
            .iter()
            .all(|x| !x.from.as_str().starts_with("rule-payment-terms")
                && !x.to.as_str().starts_with("rule-payment-terms"))
    );
    assert_eq!(lock.edges.len(), before_lock.edges.len());
    // A rename alone: no findings, nothing stale, nothing touched.
    assert!(
        validate(&after).result.findings.is_empty(),
        "{:#?}",
        validate(&after).result.findings
    );
    assert!(stale(&after).result.entries.is_empty());
    assert_eq!(touched(&after), Vec::<String>::new());
}

/// FR-005a: a file that was already touched before the rename stays touched.
#[test]
fn rename_keeps_touched_files_touched() {
    let mut c = locked("renames");
    let p = rel("rules/late-fees.md");
    let text = c.files()[&p].replace("Charged after", "Charged only after");
    c.insert_file(p, &text);
    assert_eq!(touched(&c), ["rules/late-fees.md"]);
    let after = rename_id(&c, "rule-payment-terms", "rule-payment-conditions")
        .plan
        .apply(&c);
    assert_eq!(touched(&after), ["rules/late-fees.md"]);
}

/// FR-005b within one file: the anchor marker and every reference are rewritten; a list
/// whose items do not change is not rewritten (keeps its order).
#[test]
fn rename_anchor_within_a_file() {
    let c = locked("renames");
    let e = rename_id(
        &c,
        "rule-payment-terms#grace-period",
        "rule-payment-terms#grace",
    );
    assert!(e.result.refused.is_none(), "{:?}", e.result.refused);
    let after = e.plan.apply(&c);
    assert_files(
        &after,
        "renames",
        "rename-anchor",
        &[
            "rules/payment-terms.md",
            "rules/late-fees.md",
            "procedures/collect.md",
        ],
    );
    assert_eq!(
        after.acks.as_deref(),
        Some(expected("renames", "rename-anchor/plumb.acks").as_str())
    );
    let lock = after.lock.as_ref().unwrap();
    let fp = |l: &plumb_core::lockfile::Lock, a: &str| {
        l.nodes[&plumb_core::model::Address::parse(a).unwrap()]
            .fp
            .clone()
    };
    assert_eq!(
        fp(lock, "rule-payment-terms#grace"),
        fp(c.lock.as_ref().unwrap(), "rule-payment-terms#grace-period")
    );
    assert!(validate(&after).result.findings.is_empty());
    assert!(stale(&after).result.entries.is_empty());
    assert_eq!(touched(&after), Vec::<String>::new());
}

/// Scenario 7 and the other refusals of rename-id: nothing is changed.
#[test]
fn rename_refusals() {
    let c = locked("renames");
    type Want = (
        &'static str,
        Option<&'static str>,
        Option<u32>,
        &'static str,
        Option<&'static str>,
    );
    let cases: [(&str, &str, Want); 6] = [
        // The new ID already exists.
        (
            "rule-payment-terms",
            "rule-late-fees",
            (
                "id.duplicate",
                Some("rules/late-fees.md"),
                Some(2),
                "rule-late-fees",
                None,
            ),
        ),
        // The new anchor already exists in the file.
        (
            "rule-payment-terms#grace-period",
            "rule-payment-terms#scope",
            (
                "anchor.duplicate",
                Some("rules/payment-terms.md"),
                Some(17),
                "scope",
                None,
            ),
        ),
        // Not in the schema's format for the document's type.
        (
            "rule-payment-terms",
            "proc-payment",
            ("id.format", None, None, "proc-payment", None),
        ),
        // Unknown old ID, with the closest one.
        (
            "rule-paymnt-terms",
            "rule-x",
            (
                "ref.unknown-target",
                None,
                None,
                "rule-paymnt-terms",
                Some("rule-payment-terms"),
            ),
        ),
        // An ID cannot become a section address.
        (
            "rule-payment-terms",
            "rule-x#y",
            ("ref.malformed", None, None, "rule-x#y", None),
        ),
        // A section is not moved by rename-id: the new address must already exist.
        (
            "rule-payment-terms#scope",
            "rule-late-fees#scope",
            (
                "ref.unknown-anchor",
                None,
                None,
                "rule-late-fees#scope",
                None,
            ),
        ),
    ];
    for (old, new, want) in cases {
        let e = rename_id(&c, old, new);
        let want = (
            want.0.to_string(),
            want.1.map(str::to_string),
            want.2,
            want.3.to_string(),
            want.4.map(str::to_string),
        );
        assert_eq!(refused(&e), want, "{old} -> {new}");
        assert!(e.plan.is_empty() && e.result.edits.is_empty());
    }
}

/// FR-005b across files: the section was moved by hand (validation reports the deleted target
/// with the rename-id suggestion); running exactly that command rewrites the reference, the
/// acknowledgement and the lock entry (same fingerprint, new path), and validation passes.
#[test]
fn moved_section_then_rename() {
    let mut c = with_acks("moved-sections", load_fixture("moved-sections"));
    // The lock of the state before the move.
    let mut before = c.clone();
    for (p, f) in [("rules/a.md", "drafts/a.md"), ("rules/b.md", "drafts/b.md")] {
        before.insert_file(
            rel(p),
            &std::fs::read_to_string(fixture_dir("moved-sections").join(f)).unwrap(),
        );
    }
    let (lock, errors) = read_lock(&render(&before));
    assert!(errors.is_empty());
    let old_fp = lock.nodes[&plumb_core::model::Address::parse("rule-a#grace-period").unwrap()]
        .fp
        .clone();
    c.lock = Some(lock);
    let v = validate(&c);
    let f = v
        .result
        .findings
        .iter()
        .find(|f| f.rule.as_str() == "ref.deleted-target")
        .unwrap();
    assert_eq!(
        f.suggestion.as_deref(),
        Some("plumb rename-id rule-a#grace-period rule-b#grace-period")
    );

    let e = rename_id(&c, "rule-a#grace-period", "rule-b#grace-period");
    assert!(e.result.refused.is_none(), "{:?}", e.result.refused);
    assert_eq!(
        edits(&e),
        [
            ("plumb.acks".to_string(), "modify"),
            ("plumb.lock".to_string(), "modify"),
            ("rules/c.md".to_string(), "modify"),
        ]
    );
    let after = e.plan.apply(&c);
    assert_files(&after, "moved-sections", "move", &["rules/c.md"]);
    assert_eq!(
        after.acks.as_deref(),
        Some(expected("moved-sections", "move/plumb.acks").as_str())
    );
    let node = &after.lock.as_ref().unwrap().nodes
        [&plumb_core::model::Address::parse("rule-b#grace-period").unwrap()];
    assert_eq!(
        (node.path.as_str(), node.fp.as_str()),
        ("rules/b.md", old_fp.as_str())
    );
    assert!(
        validate(&after).result.findings.is_empty(),
        "{:#?}",
        validate(&after).result.findings
    );
    // rule-c's reference to the moved section is not stale: same text, same fingerprint.
    assert!(
        stale(&after)
            .result
            .entries
            .iter()
            .all(|s| s.dependency.as_str() != "rule-b#grace-period")
    );

    // Then an anchor rename within rule-a.
    let e = rename_id(&after, "rule-a#scope", "rule-a#coverage");
    let after2 = e.plan.apply(&after);
    assert_files(
        &after2,
        "moved-sections",
        "anchor",
        &["rules/a.md", "rules/c.md"],
    );
    assert!(validate(&after2).result.findings.is_empty());
}

/// The forms the hints suggest are accepted: id.format (wrong prefix) and anchor.format (an
/// anchor longer than `anchor.max_len`).
#[test]
fn rename_accepts_the_suggested_forms() {
    let mut c = locked("renames");
    // rule-late-fees declared with a wrong-prefix ID that another document references.
    let p = rel("rules/late-fees.md");
    c.insert_file(
        p.clone(),
        &c.files()[&p].replace("id: rule-late-fees", "id: proc-late-fees"),
    );
    let q = rel("procedures/collect.md");
    c.insert_file(
        q.clone(),
        &c.files()[&q].replace("rule-late-fees#fees", "proc-late-fees#fees"),
    );
    let v = validate(&c);
    let s = v
        .result
        .findings
        .iter()
        .find(|f| f.rule.as_str() == "id.format")
        .unwrap()
        .suggestion
        .clone()
        .unwrap();
    assert_eq!(s, "plumb rename-id proc-late-fees rule-proc-late-fees");
    let after = rename_id(&c, "proc-late-fees", "rule-proc-late-fees")
        .plan
        .apply(&c);
    assert!(
        validate(&after)
            .result
            .findings
            .iter()
            .all(|f| f.rule.as_str() != "id.format")
    );

    let mut c = locked("renames");
    let long = "a".repeat(41);
    let p = rel("rules/payment-terms.md");
    c.insert_file(
        p.clone(),
        &c.files()[&p].replace("plumb:anchor scope", &format!("plumb:anchor {long}")),
    );
    let addr = format!("rule-payment-terms#{long}");
    let e = rename_id(&c, &addr, "rule-payment-terms#scope");
    assert!(e.result.refused.is_none(), "{:?}", e.result.refused);
    let after = e.plan.apply(&c);
    assert!(validate(&after).result.findings.is_empty());
}

/// Review round 1: only the marker's argument is rewritten, never a matching token elsewhere
/// on the line — anchors named like the marker syntax (`anchor`, `plumb`), and a reference type
/// named like the renamed ID.
fn rename_anchor_named(name: &str) {
    {
        let mut c = locked("renames");
        let p = rel("rules/payment-terms.md");
        c.insert_file(
            p.clone(),
            &c.files()[&p].replace(
                "<!-- plumb:anchor scope -->",
                &format!("<!-- plumb:anchor {name} -->"),
            ),
        );
        let c = {
            let mut c = c;
            c.lock = Some(read_lock(&render(&c)).0);
            c
        };
        let e = rename_id(
            &c,
            &format!("rule-payment-terms#{name}"),
            "rule-payment-terms#scope2",
        );
        assert!(e.result.refused.is_none(), "{:?}", e.result.refused);
        let after = e.plan.apply(&c);
        let text = &after.files()[&p];
        assert!(
            text.contains("\n<!-- plumb:anchor scope2 -->\n"),
            "{name}: {text}"
        );
        assert!(
            validate(&after).result.findings.is_empty(),
            "{name}: {:#?}",
            validate(&after).result.findings
        );
    }
}

#[test]
fn rename_anchor_named_anchor() {
    rename_anchor_named("anchor");
}

#[test]
fn rename_anchor_named_plumb() {
    rename_anchor_named("plumb");
}

/// A reference type named exactly like the ID that is renamed: the marker keyword and the
/// frontmatter key stay; only the targets change.
#[test]
fn rename_id_named_like_a_ref_type() {
    let schema = std::fs::read_to_string(fixture_dir("renames").join("plumb.toml")).unwrap()
        + "\n[ref_types.rule-payment-terms]\ndescription = \"A type named like an ID.\"\nclass = \"soft\"\n";
    let mut c = Corpus::new(plumb_core::schema::parse_schema(&schema).unwrap());
    for (p, text) in load_fixture("renames").files() {
        c.insert_file(p.clone(), text);
    }
    let p = rel("rules/late-fees.md");
    let text = c.files()[&p]
        .replace(
            "<!-- plumb:requires rule-payment-terms#grace-period -->",
            "<!-- plumb:requires rule-payment-terms#grace-period -->\n<!-- plumb:rule-payment-terms rule-payment-terms -->",
        )
        .replace("refs:\n", "refs:\n  rule-payment-terms: [rule-payment-terms]\n");
    c.insert_file(p.clone(), &text);
    assert!(
        validate(&c).result.findings.is_empty(),
        "{:#?}",
        validate(&c).result.findings
    );
    let e = rename_id(&c, "rule-payment-terms", "rule-payment-conditions");
    assert!(e.result.refused.is_none(), "{:?}", e.result.refused);
    let after = e.plan.apply(&c);
    let text = &after.files()[&p];
    assert!(
        text.contains("\n<!-- plumb:rule-payment-terms rule-payment-conditions -->\n"),
        "{text}"
    );
    assert!(
        text.contains("\n  rule-payment-terms: [rule-payment-conditions]\n"),
        "{text}"
    );
    assert!(
        validate(&after).result.findings.is_empty(),
        "{:#?}",
        validate(&after).result.findings
    );
}

/// Review follow-up (a): when the `id:` line cannot be rewritten in place (here a folded block
/// scalar, which parses to the same ID), rename-id refuses and plans nothing instead of
/// silently leaving the declaration unchanged.
#[test]
fn rename_id_refuses_an_id_line_it_cannot_rewrite() {
    let mut c = locked("renames");
    let p = rel("rules/payment-terms.md");
    let text = c.files()[&p].replace("id: rule-payment-terms\n", "id: >-\n  rule-payment-terms\n");
    c.insert_file(p.clone(), &text);
    let (lock, _) = read_lock(&render(&c));
    c.lock = Some(lock);
    assert!(
        validate(&c).result.findings.iter().all(|f| f.path != p),
        "the block scalar is a valid ID"
    );
    let e = rename_id(&c, "rule-payment-terms", "rule-payment-conditions");
    let r = e.result.refused.as_ref().expect("refused");
    assert_eq!(
        r.path.as_ref().map(|p| p.as_str()),
        Some("rules/payment-terms.md")
    );
    assert!(r.message.contains("cannot rewrite"), "{}", r.message);
    assert!(e.plan.is_empty());
}

/// 002 T025 (FR-055): rename-id rewrites `plumb.escalations` in the same plan: a pair entry's
/// dependency (and, below, a dependent) under the new ID, a finding entry's path when the file
/// moved with its ID. Afterwards the pair is still escalated with the same question.
#[test]
fn rename_id_rewrites_escalations() {
    const H: &str = "{\"plumb_escalations\":1}\n";
    const Q: &str = "rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?";
    let files = common::layered_files("escalate-s5/base", Some("escalate-s5/escalated"));
    let c = common::corpus_from_files(&files);
    let e = rename_id(&c, "rule-retention", "rule-records");
    assert_eq!(e.result.refused, None);
    let written: Vec<String> = e.result.edits.iter().map(|x| x.path.to_string()).collect();
    assert_eq!(
        written,
        [
            "plumb.escalations",
            "plumb.lock",
            // 002 US2 (FR-055): the snapshot is re-keyed in the same plan.
            "plumb.snapshot",
            "procedures/archiving.md",
            "rules/retention.md"
        ]
    );
    let snapshot = e.plan.snapshot.as_deref().unwrap();
    assert!(snapshot.contains("\n@ rule-records#period 80523bdfeee83914e13edfbcf96ed2ae\n"));
    assert!(!snapshot.contains("@ rule-retention#"));
    assert_eq!(
        e.plan.escalations.as_deref(),
        Some(format!("{H}{{\"dependent\":\"proc-archiving#step-1\",\"dependency\":\"rule-records#period\",\"fp\":\"26106feedd8686021f00a3d291494085\",\"question\":{}}}\n", serde_json::to_string(Q).unwrap()).as_str())
    );
    let after = e.plan.apply(&c);
    let s = stale(&after);
    assert_eq!(s.result.entries.len(), 1);
    assert_eq!(
        s.result.entries[0].dependency.as_str(),
        "rule-records#period"
    );
    assert_eq!(s.result.entries[0].question.as_deref(), Some(Q));

    // The dependent's ID renamed: the pair entry follows; the finding entry (its file did not
    // move) is unchanged.
    let mut files =
        common::layered_files("escalate-s5/base", Some("escalate-s5/finding-escalated"));
    let c = common::corpus_from_files(&files);
    let e = rename_id(&c, "proc-archiving", "proc-archive");
    assert_eq!(
        e.plan.escalations.as_deref(),
        Some(format!("{H}{{\"dependent\":\"proc-archive#step-1\",\"dependency\":\"rule-retention#period\",\"fp\":\"26106feedd8686021f00a3d291494085\",\"question\":{}}}\n{{\"finding\":{{\"path\":\"procedures/disputes.md\",\"rule\":\"constraint.min\",\"value\":\"0\"}},\"question\":\"Which rule does the disputed-invoice procedure carry out? None exists yet.\"}}\n", serde_json::to_string(Q).unwrap()).as_str())
    );
    // The disputes file (with an escalated finding) locked at `procedures/disputes.md`, then
    // moved by hand to `procedures/disputes-handling.md` with a new ID: rename-id rewrites the
    // finding's path along with the lock.
    let mut lock_files = files.clone();
    lock_files.insert("plumb.acks".into(), "{\"plumb_acks\":1}\n{\"dependent\":\"proc-archiving#step-1\",\"dependency\":\"rule-retention#period\",\"fp\":\"26106feedd8686021f00a3d291494085\",\"reason\":\"r\"}\n".into());
    lock_files.insert("plumb.escalations".into(), H.into());
    let lock_text = plumb_core::lockfile::render(&common::corpus_from_files(&lock_files));
    files.insert("plumb.lock".into(), lock_text);
    let moved = files
        .remove("procedures/disputes.md")
        .unwrap()
        .replace("id: proc-disputes", "id: proc-dispute-handling");
    files.insert("procedures/disputes-handling.md".into(), moved);
    let c = common::corpus_from_files(&files);
    let e = rename_id(&c, "proc-disputes", "proc-dispute-handling");
    assert_eq!(e.result.refused, None);
    let out = e.plan.escalations.expect("escalations rewritten");
    assert!(
        out.contains("{\"finding\":{\"path\":\"procedures/disputes-handling.md\",\"rule\":\"constraint.min\",\"value\":\"0\"}"),
        "{out}"
    );
    assert!(
        !out.contains("\"path\":\"procedures/disputes.md\""),
        "{out}"
    );
}
