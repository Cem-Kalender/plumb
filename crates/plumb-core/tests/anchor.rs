//! 010 T006 (spec US1, FR-001–FR-008, rows A1–A23): `plumb anchor` on
//! `tests/fixtures/semantic-anchor/`, one test per row, each on its own in-memory copy of the
//! fixture. The expectations are `expected/outcomes.json`, written by hand from the spec table
//! and the fixture's line numbers: the result (`address`, `path`, `line`, `created`) or the
//! refusal (`rule`, `path`, `line`, `value`, `candidates`, part of the `hint`), and for a success
//! the written bytes: the file before with exactly the one marker line inserted at `line`.
//! Every success is checked to introduce no validation finding (SC-001) and every refusal to
//! write nothing.

mod common;

use std::collections::BTreeMap;

use common::{fixture_dir, load_fixture};
use plumb_core::Corpus;
use plumb_core::edit::anchor::{AnchorRequest, AnchorRun, anchor};
use plumb_core::lockfile::{read_lock, render};
use plumb_core::model::RelPath;
use plumb_core::stale::stale;
use plumb_core::status::status;
use plumb_core::validate::validate;
use serde_json::{Value, json};

const FIXTURE: &str = "semantic-anchor";

fn outcomes() -> Value {
    let text =
        std::fs::read_to_string(fixture_dir(FIXTURE).join("expected/outcomes.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn row(id: &str) -> Value {
    outcomes()["rows"][id].clone()
}

/// A step of a row as a request.
fn request(step: &Value) -> AnchorRequest<'_> {
    AnchorRequest {
        scope: step["scope"].as_str().unwrap(),
        heading: step["heading"].as_str().unwrap(),
        line: step["line"].as_u64().map(|n| n as u32),
        anchor: step["anchor"].as_str(),
        dry_run: false,
    }
}

/// The findings of `c` as (rule, path, value) with their counts.
fn findings(c: &Corpus) -> BTreeMap<(String, String, String), usize> {
    let mut m = BTreeMap::new();
    for f in validate(c).result.findings {
        *m.entry((
            f.rule.as_str().to_string(),
            f.path.to_string(),
            f.value.clone(),
        ))
        .or_default() += 1;
    }
    m
}

/// `text` with `line` inserted so that it becomes line `n` (1-based).
fn inserted(text: &str, n: u32, line: &str) -> String {
    let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
    let new = format!("{line}\n");
    lines.insert(n as usize - 1, &new);
    lines.concat()
}

/// What one row did: the corpus before and after its last step, and that step's run.
struct Outcome {
    before: Corpus,
    after: Corpus,
    run: AnchorRun,
}

/// Run the steps of row `id` on a fresh copy of the fixture (each step's plan applied before the
/// next) and check the last step against the row's expectation.
fn check(id: &str) -> Outcome {
    let r = row(id);
    assert!(r.is_object(), "row {id} is in outcomes.json");
    let mut corpus = load_fixture(FIXTURE);
    let steps = r["steps"].as_array().unwrap();
    let mut last = None;
    for (i, step) in steps.iter().enumerate() {
        let run = anchor(&corpus, &request(step));
        assert!(
            run.complete && run.errors.is_empty(),
            "{id}: {:?}",
            run.errors
        );
        let after = run.plan.apply(&corpus);
        if i + 1 == steps.len() {
            last = Some(Outcome {
                before: corpus.clone(),
                after: after.clone(),
                run,
            });
        }
        corpus = after;
    }
    let o = last.unwrap();
    let got = serde_json::to_value(&o.run.result).unwrap();
    if let Some(want) = r.get("result") {
        assert_eq!(got, *want, "{id}: result");
        let path = RelPath::new(want["path"].as_str().unwrap()).unwrap();
        if want["created"] == true {
            // Exactly the one marker line, nothing else (FR-006).
            assert_eq!(o.run.plan.files.len(), 1, "{id}: one file");
            assert!(o.run.plan.lock.is_none() && o.run.plan.acks.is_none());
            let f = &o.run.plan.files[0];
            assert_eq!(f.path, path, "{id}: written file");
            let before = &o.before.files()[&path];
            let line = want["line"].as_u64().unwrap() as u32;
            assert_eq!(
                f.after(),
                inserted(before, line, r["marker"].as_str().unwrap()),
                "{id}: written bytes"
            );
            // SC-001: no new finding.
            let (b, a) = (findings(&o.before), findings(&o.after));
            for (k, n) in &a {
                assert!(b.get(k).is_some_and(|m| m >= n), "{id}: new finding {k:?}");
            }
        } else {
            assert!(o.run.plan.is_empty(), "{id}: nothing written");
        }
    } else {
        let want = &r["refused"];
        assert!(o.run.plan.is_empty(), "{id}: a refusal writes nothing");
        assert_eq!(got["address"], Value::Null, "{id}: address");
        assert_eq!(got["created"], false, "{id}: created");
        assert_eq!(got["already_anchored"], false, "{id}: already_anchored");
        assert!(
            got.get("path").is_none() && got.get("line").is_none(),
            "{id}"
        );
        let refused = &got["refused"];
        for k in ["rule", "path", "line", "value", "candidates"] {
            assert_eq!(refused[k], want[k], "{id}: refused.{k}");
        }
        let hint = refused["hint"].as_str().unwrap();
        assert!(!hint.is_empty(), "{id}: a refusal has a hint");
        if let Some(part) = want["hint_contains"].as_str() {
            assert!(hint.contains(part), "{id}: hint {hint:?} lacks {part:?}");
        }
    }
    o
}

/// (heading line, anchor line, references as (type, target)).
type Section = (u32, u32, Vec<(String, String)>);

/// The section of `c` with address `addr`: (heading line, anchor line, references as
/// (type, target)).
fn section(c: &Corpus, path: &str, anchor: &str) -> Option<Section> {
    let parsed = c.parse();
    let d = parsed.documents.iter().find(|d| d.path.as_str() == path)?;
    let s = d.sections.iter().find(|s| s.anchor.as_str() == anchor)?;
    Some((
        s.heading_line,
        s.anchor_line,
        s.refs
            .iter()
            .map(|r| (r.ref_type.clone(), r.target.clone()))
            .collect(),
    ))
}

#[test]
fn a01_unique_unanchored_heading_gets_its_derived_anchor() {
    let o = check("A1");
    assert_eq!(
        section(&o.after, "policies/retention.md", "retention-periods"),
        Some((11, 12, vec![]))
    );
}

#[test]
fn a02_already_anchored_heading_is_reported_and_nothing_written() {
    let o = check("A2");
    assert_eq!(o.after.files(), o.before.files());
}

#[test]
fn a03_already_anchored_with_another_anchor_is_anchor_exists() {
    let o = check("A3");
    // The existing anchor is never renamed.
    assert_eq!(
        section(&o.after, "policies/retention.md", "retention"),
        Some((15, 16, vec![]))
    );
}

#[test]
fn a04_taken_derived_name_gets_suffix_2() {
    let o = check("A4");
    // The anchor `exceptions` of another heading is unchanged.
    assert_eq!(
        section(&o.after, "policies/retention.md", "exceptions").map(|s| s.0),
        Some(34)
    );
}

#[test]
fn a05_taken_name_and_suffix_2_give_suffix_3() {
    check("A5");
}

#[test]
fn a06_two_headings_with_the_text_are_ambiguous() {
    check("A6");
}

#[test]
fn a07_line_of_the_second_heading_anchors_it() {
    let o = check("A7");
    assert_eq!(
        section(&o.after, "policies/retention.md", "exceptions-2").map(|s| s.0),
        Some(29)
    );
}

#[test]
fn a08_section_scope_with_one_of_them_anchors_that_one() {
    let o = check("A8");
    assert_eq!(
        section(&o.after, "policies/retention.md", "exceptions-2").map(|s| s.0),
        Some(25)
    );
}

#[test]
fn a09_heading_in_a_blockquote_is_not_a_section() {
    check("A9");
}

#[test]
fn a10_level_1_heading_is_marker_level1() {
    check("A10");
}

#[test]
fn a11_empty_derived_name_is_name_required() {
    check("A11");
}

#[test]
fn a12_non_ascii_heading_is_name_required_unless_anchor_given() {
    check("A12");
    let o = check("A12-anchor");
    assert_eq!(
        section(&o.after, "policies/retention.md", "ueberpruefung").map(|s| s.0),
        Some(46)
    );
}

#[test]
fn a13_invalid_anchor_argument_is_anchor_format() {
    check("A13");
}

#[test]
fn a14_anchor_argument_already_in_the_file_is_anchor_duplicate() {
    let o = check("A14");
    assert_eq!(
        section(&o.after, "policies/retention.md", "retention"),
        Some((15, 16, vec![]))
    );
}

#[test]
fn a15_long_heading_is_cut_to_48_bytes_at_a_hyphen() {
    let o = check("A15");
    let address = o.run.result.address.unwrap();
    let name = address.split_once('#').unwrap().1;
    assert!(name.len() <= 48, "{name}");
    // The next word of the full name starts right after the cut.
    let full = "retention-schedule-for-scanned-paper-records-held-offsite-by-the-storage-vendors";
    assert!(full.starts_with(&format!("{name}-")), "{name}");
}

#[test]
fn a16_code_span_content_is_part_of_the_heading_text() {
    check("A16");
}

#[test]
fn a17_setext_heading_gets_the_marker_after_its_underline() {
    let o = check("A17");
    assert_eq!(
        section(&o.after, "policies/retention.md", "storage-tiers"),
        Some((58, 60, vec![]))
    );
}

#[test]
fn a18_heading_with_references_and_no_anchor_gets_it_first() {
    let o = check("A18");
    let required = |c: &Corpus| {
        findings(c)
            .keys()
            .any(|(rule, path, _)| rule == "anchor.required" && path == "policies/retention.md")
    };
    assert!(required(&o.before), "the fixture has the finding");
    assert!(!required(&o.after), "the finding disappears");
    // The marker went before the existing reference marker, which is now read.
    assert_eq!(
        section(&o.after, "policies/retention.md", "legal-basis"),
        Some((
            63,
            64,
            vec![("implements".to_string(), "reg-storage-act".to_string())]
        ))
    );
}

#[test]
fn a19_crlf_file_gets_one_line_inserted() {
    // The core plans against the normalized text (the CLI writes the file's own line ending:
    // cli_anchor.rs `a19_crlf_file_keeps_crlf`).
    let raw = std::fs::read(fixture_dir(FIXTURE).join("policies/crlf.md")).unwrap();
    assert!(
        raw.windows(2).any(|w| w == b"\r\n"),
        "the fixture file is CRLF"
    );
    let o = check("A19");
    assert_eq!(
        section(&o.after, "policies/crlf.md", "scope"),
        Some((9, 10, vec![]))
    );
}

#[test]
fn a20_heading_only_inside_a_fenced_code_block_is_no_heading() {
    check("A20");
}

#[test]
fn a21_file_without_a_usable_id_is_no_document() {
    check("A21");
}

#[test]
fn a23_heading_whose_anchor_is_declared_twice_is_refused_as_duplicate() {
    check("A23");
}

#[test]
fn a22_fingerprints_and_staleness_are_unchanged_and_status_names_the_new_node() {
    // The fixture with a lock of its current files.
    let mut base = load_fixture(FIXTURE);
    let (lock, errors) = read_lock(&render(&base));
    assert!(errors.is_empty());
    base.lock = Some(lock);
    let r = row("A22");
    let run = anchor(&base, &request(&r["steps"][0]));
    assert_eq!(serde_json::to_value(&run.result).unwrap(), r["result"]);
    let after = run.plan.apply(&base);
    // Staleness unchanged.
    let s = |c: &Corpus| serde_json::to_value(stale(c).result).unwrap();
    assert_eq!(s(&after), s(&base));
    // Every fingerprint of the lock unchanged (`fp`; the file's source hash `src` covers the
    // marker line, as any edit): the lock rendered after the run has every node of the lock
    // before with the same fingerprint, plus only the new node.
    let fps = |c: &Corpus| -> BTreeMap<String, String> {
        render(c)
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter_map(|v| {
                Some((
                    v["node"].as_str()?.to_string(),
                    v["fp"].as_str()?.to_string(),
                ))
            })
            .collect()
    };
    let (old, new) = (fps(&base), fps(&after));
    assert!(old.len() >= 5, "{old:?}");
    for (node, fp) in &old {
        assert_eq!(new.get(node), Some(fp), "fingerprint of {node}");
    }
    let added: Vec<&String> = new.keys().filter(|k| !old.contains_key(*k)).collect();
    assert_eq!(added, vec!["policy-retention#retention-periods"]);
    // `status` names the unlocked node, and nothing else as changed.
    let st = status(&after);
    assert_eq!(
        serde_json::to_value(&st.result.changed).unwrap(),
        r["status_changed"]
    );
    assert_eq!(
        serde_json::to_value(&status(&base).result.changed).unwrap(),
        json!([])
    );
}

/// The closest heading text is the hint of `anchor.no-heading` (FR-002, `hints::closest`).
#[test]
fn no_heading_hint_names_the_closest_heading() {
    let c = load_fixture(FIXTURE);
    let run = anchor(
        &c,
        &AnchorRequest {
            scope: "policy-retention",
            heading: "Retention period",
            ..AnchorRequest::default()
        },
    );
    let r = run.result.refused.expect("refused");
    assert_eq!(r.rule, "anchor.no-heading");
    assert!(r.hint.contains("\"Retention periods\""), "{}", r.hint);
}

/// The fixture with `toml` appended to its schema and `files` written over it (review
/// 010-us1-1 item 2: inputs for the refusals that are not rows of the spec table).
fn variant(toml: &str, files: &[(&str, &str)]) -> Corpus {
    let base = load_fixture(FIXTURE);
    let text = std::fs::read_to_string(fixture_dir(FIXTURE).join("plumb.toml")).unwrap();
    let schema = plumb_core::schema::parse_schema(&format!("{text}{toml}")).unwrap();
    let mut c = Corpus::new(schema);
    for (p, t) in base.files() {
        c.insert_file(p.clone(), t);
    }
    for (p, t) in files {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    c
}

/// The refusal of a run as (rule, path, line, value), checked to write nothing.
fn refused(run: &AnchorRun) -> (String, Option<String>, Option<u32>, String) {
    assert!(run.plan.is_empty(), "a refusal writes nothing");
    let r = run.result.refused.as_ref().expect("refused");
    assert!(!r.hint.is_empty());
    (
        r.rule.to_string(),
        r.path.as_ref().map(|p| p.to_string()),
        r.line,
        r.value.clone(),
    )
}

/// An existing anchor marker under the heading whose anchor is not valid (`Bad_X`): refused as
/// `anchor.format` at the marker's line with the anchor as written; nothing is added beside it.
#[test]
fn invalid_existing_marker_is_refused_as_anchor_format() {
    let c = variant(
        "",
        &[(
            "policies/bad.md",
            "---\nid: policy-bad\ntype: policy\ntitle: Bad\n---\n\n# Bad\n\n## Broken\n\
             <!-- plumb:anchor Bad_X -->\n\nText.\n",
        )],
    );
    for name in [None, Some("broken")] {
        let req = AnchorRequest {
            scope: "policy-bad",
            heading: "Broken",
            anchor: name,
            ..AnchorRequest::default()
        };
        assert_eq!(
            refused(&anchor(&c, &req)),
            (
                "anchor.format".to_string(),
                Some("policies/bad.md".to_string()),
                Some(10),
                "Bad_X".to_string()
            ),
            "{name:?}"
        );
    }
}

/// A finding the anchor would introduce refuses under its own rule, located on disk: the new
/// anchor activates a hard reference from a regulation to the section, which a `forbid`
/// constraint rejects (`constraint.forbid` at the reference in the frontmatter, line 7).
#[test]
fn activated_reference_breaking_a_forbid_constraint_is_refused_under_its_rule() {
    let c = variant(
        "\n[[constraints]]\ndescription = \"Regulations never depend on policies.\"\n\
         from = \"regulation\"\nto = \"policy\"\nselector = \"class:hard\"\nforbid = true\n",
        &[(
            "regulations/storage-act.md",
            "---\nid: reg-storage-act\ntype: regulation\ntitle: Storage act\nrefs:\n  \
             implements:\n    - policy-retention#retention-periods\n---\n\n# Storage act\n\n\
             Records are kept for at least five years.\n",
        )],
    );
    let req = AnchorRequest {
        scope: "policy-retention",
        heading: "Retention periods",
        ..AnchorRequest::default()
    };
    let run = anchor(&c, &req);
    assert_eq!(
        refused(&run),
        (
            "constraint.forbid".to_string(),
            Some("regulations/storage-act.md".to_string()),
            Some(7),
            "policy-retention#retention-periods".to_string()
        )
    );
    assert!(
        run.result
            .refused
            .unwrap()
            .hint
            .contains("nothing was changed")
    );
}

/// The same in the edited file: the activated reference is declared below the new marker, so
/// after the insert it would be one line later; the refusal names its line on disk (17).
#[test]
fn introduced_finding_in_the_edited_file_names_its_line_on_disk() {
    let base = load_fixture(FIXTURE);
    let path = RelPath::new("policies/retention.md").unwrap();
    let text = base.files()[&path].replace(
        "<!-- plumb:anchor retention -->\n",
        "<!-- plumb:anchor retention -->\n<!-- plumb:implements policy-retention#retention-periods -->\n",
    );
    assert_eq!(
        text.lines().nth(16),
        Some("<!-- plumb:implements policy-retention#retention-periods -->")
    );
    let c = variant(
        "\n[[constraints]]\ndescription = \"Policies never depend on policies.\"\n\
         from = \"policy\"\nto = \"policy\"\nselector = \"class:hard\"\nforbid = true\n",
        &[("policies/retention.md", &text)],
    );
    let req = AnchorRequest {
        scope: "policy-retention",
        heading: "Retention periods",
        ..AnchorRequest::default()
    };
    assert_eq!(
        refused(&anchor(&c, &req)),
        (
            "constraint.forbid".to_string(),
            Some("policies/retention.md".to_string()),
            Some(17),
            "policy-retention#retention-periods".to_string()
        )
    );
}
