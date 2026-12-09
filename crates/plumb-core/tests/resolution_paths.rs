//! 008 T004 (US1; spec FR-001–FR-006, edge-case rows P1–P25; contracts/syntax.md "US1: path
//! readings"): one test per row of the spec's US1 table, on the synthetic fixture
//! `tests/fixtures/resolution-paths/` (its `README.md` locates every row). Every expectation is
//! written by hand from the spec table, not from the implementation; the results are read as
//! JSON so that the members 008 adds (`ambiguous_paths`) are checked by name.
//!
//! F is `services/billing/docs/guide/invoicing.md`, B is `services/billing/CLAUDE.md`; path
//! roots `services` and `services/billing`.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use plumb_core::mentions::{
    MentionsRequest, inbound_positions, mentions, resolve_path, unlinked_of,
};
use plumb_core::model::Address;
use serde_json::{Value, json};

const F: &str = "services/billing/docs/guide/invoicing.md";
const B: &str = "services/billing/CLAUDE.md";
/// The mentioning items of F's two sections and of B's section.
const F_DECISIONS: &str = "doc-billing-invoicing#decisions";
const F_REFERENCE: &str = "doc-billing-invoicing#reference";
const B_LAYOUT: &str = "agent-billing#layout";

/// `plumb mentions --all` on the fixture, as JSON.
fn result() -> &'static Value {
    static R: OnceLock<Value> = OnceLock::new();
    R.get_or_init(|| {
        let c = common::load_fixture("resolution-paths");
        let run = mentions(
            &c,
            &MentionsRequest {
                targets: &[],
                touched: false,
                all: true,
            },
        );
        serde_json::to_value(&run.result).unwrap()
    })
}

/// What the occurrence at `path:line:column` is.
#[derive(Debug, PartialEq)]
enum Outcome {
    /// A path mention: (source, target, status, text).
    Mention(String, String, String, String),
    /// An ambiguous path: (source, text, candidates as `[path, address, link_command]`).
    Ambiguous(String, String, Vec<Value>),
    /// Neither: a self mention or no path at all.
    Nothing,
}

fn at(path: &str, line: u64, column: u64) -> Outcome {
    let r = result();
    let here = |v: &&Value| v["path"] == path && v["line"] == line && v["column"] == column;
    let mentions: Vec<&Value> = r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(here)
        .collect();
    let ambiguous: Vec<&Value> = r["ambiguous_paths"]
        .as_array()
        .map(|a| a.iter().filter(here).collect())
        .unwrap_or_default();
    assert!(
        mentions.len() + ambiguous.len() <= 1,
        "{path}:{line}:{column}: {mentions:?} {ambiguous:?}"
    );
    let s = |v: &Value, k: &str| v[k].as_str().unwrap().to_string();
    if let Some(m) = mentions.first() {
        assert_eq!(m["kind"], "path", "{m}");
        return Outcome::Mention(s(m, "source"), s(m, "target"), s(m, "status"), s(m, "text"));
    }
    if let Some(a) = ambiguous.first() {
        let cands = a["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| json!([c["path"], c["address"], c["link_command"]]))
            .collect();
        return Outcome::Ambiguous(s(a, "source"), s(a, "text"), cands);
    }
    Outcome::Nothing
}

fn mention(source: &str, target: &str, status: &str, text: &str) -> Outcome {
    Outcome::Mention(source.into(), target.into(), status.into(), text.into())
}

/// The unused markers as (path, line, target, reason).
fn unused() -> Vec<(String, u64, String, String)> {
    result()["unused_markers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            (
                u["path"].as_str().unwrap().to_string(),
                u["line"].as_u64().unwrap(),
                u["target"].as_str().unwrap().to_string(),
                u["reason"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn unused_at(path: &str, line: u64) -> Vec<(String, String)> {
    unused()
        .into_iter()
        .filter(|u| u.0 == path && u.1 == line)
        .map(|u| (u.2, u.3))
        .collect()
}

/// The two candidates of P7 and P8: the root `CLAUDE.md`, and B itself (no link command).
fn claude_candidates() -> Vec<Value> {
    vec![
        json!([
            "CLAUDE.md",
            "agent-root",
            "plumb link agent-billing#layout see-also agent-root"
        ]),
        json!([B, "agent-billing", null]),
    ]
}

#[test]
fn p01_sub_project_path_names_the_nearest_root_file() {
    assert_eq!(
        at(F, 11, 9),
        mention(
            F_DECISIONS,
            "doc-billing-decisions",
            "unlinked",
            "docs/decisions.md"
        )
    );
}

#[test]
fn p02_occurrence_marker_selects_the_root_file() {
    assert_eq!(
        at(F, 12, 14),
        mention(F_DECISIONS, "doc-decisions", "marked", "docs/decisions.md")
    );
    assert_eq!(unused_at(F, 12), [], "the selecting marker is used");
}

#[test]
fn p03_references_never_select() {
    assert_eq!(
        at(F, 38, 43),
        mention(
            F_REFERENCE,
            "doc-billing-decisions",
            "unlinked",
            "docs/decisions.md"
        )
    );
}

#[test]
fn p04_leading_slash_reads_the_corpus_root_only() {
    assert_eq!(
        at(F, 13, 28),
        mention(
            F_DECISIONS,
            "doc-decisions",
            "unlinked",
            "/docs/decisions.md"
        )
    );
}

#[test]
fn p05_dot_dot_reads_the_file_directory_only() {
    assert_eq!(
        at(F, 14, 19),
        mention(
            F_DECISIONS,
            "doc-billing-decisions",
            "unlinked",
            "../decisions.md"
        )
    );
}

#[test]
fn p06_dot_slash_to_the_file_itself_is_a_self_mention() {
    assert_eq!(at(F, 15, 16), Outcome::Nothing);
}

#[test]
fn p07_self_tie_is_an_ambiguous_path() {
    assert_eq!(
        at(B, 11, 7),
        Outcome::Ambiguous(B_LAYOUT.into(), "CLAUDE.md".into(), claude_candidates())
    );
}

#[test]
fn p08_prose_after_the_path_is_not_read() {
    assert_eq!(
        at(B, 13, 37),
        Outcome::Ambiguous(B_LAYOUT.into(), "CLAUDE.md".into(), claude_candidates())
    );
}

#[test]
fn p09_marker_selects_the_root_file_in_a_self_tie() {
    assert_eq!(
        at(B, 15, 26),
        mention(B_LAYOUT, "agent-root", "marked", "CLAUDE.md")
    );
    assert_eq!(unused_at(B, 15), []);
}

#[test]
fn p10_marker_naming_the_file_itself_selects_a_self_mention() {
    assert_eq!(at(B, 17, 15), Outcome::Nothing);
    assert_eq!(unused_at(B, 17), [], "the marker counts as used");
}

#[test]
fn p11_sole_candidate_is_a_self_mention() {
    // `docs/CLAUDE.md` exists, but no reading of `CLAUDE.md` in the root file names it.
    assert_eq!(at("CLAUDE.md", 8, 7), Outcome::Nothing);
}

#[test]
fn p12_self_tie_with_a_longer_path() {
    assert_eq!(
        at(F, 16, 22),
        Outcome::Ambiguous(
            F_DECISIONS.into(),
            "docs/guide/invoicing.md".into(),
            vec![
                json!([
                    "docs/guide/invoicing.md",
                    "doc-invoicing",
                    "plumb link doc-billing-invoicing#decisions see-also doc-invoicing"
                ]),
                json!([F, "doc-billing-invoicing", null]),
            ]
        )
    );
}

#[test]
fn p13_only_the_corpus_root_names_a_file() {
    assert_eq!(
        at(F, 17, 14),
        mention(F_DECISIONS, "doc-policies", "unlinked", "docs/policies.md")
    );
}

#[test]
fn p14_outer_path_root_is_a_reading() {
    assert_eq!(
        at(F, 18, 17),
        mention(
            F_DECISIONS,
            "doc-services-shared",
            "unlinked",
            "docs/shared.md"
        )
    );
}

#[test]
fn p15_nested_roots_nearest_first() {
    assert_eq!(
        at(F, 19, 11),
        mention(
            F_DECISIONS,
            "doc-billing-common",
            "unlinked",
            "docs/common.md"
        )
    );
}

#[test]
fn p16_marker_selects_the_outer_root_file() {
    assert_eq!(
        at(F, 20, 20),
        mention(
            F_DECISIONS,
            "doc-services-common",
            "marked",
            "docs/common.md"
        )
    );
    assert_eq!(unused_at(F, 20), []);
}

/// P17, replaced by 012 FR-033 (row PA12): the marker names `doc-policies`, which is no
/// candidate and no suffix match of the block's path, so it selects nothing and is
/// `not-a-candidate`, with the block's path and its candidates' paths.
#[test]
fn p17_marker_naming_no_candidate_selects_nothing() {
    assert_eq!(
        at(F, 21, 29),
        mention(
            F_DECISIONS,
            "doc-billing-decisions",
            "unlinked",
            "docs/decisions.md"
        )
    );
    assert_eq!(
        unused_at(F, 21),
        [("doc-policies".to_string(), "not-a-candidate".to_string())]
    );
    let marker: Vec<&Value> = result()["unused_markers"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|u| u["path"] == F && u["line"] == 21)
        .collect();
    assert_eq!(
        marker[0]["paths"],
        json!([{
            "text": "docs/decisions.md",
            "candidates": ["docs/decisions.md", "services/billing/docs/decisions.md"],
        }])
    );
}

#[test]
fn p18_link_destination_read_like_a_code_span() {
    assert_eq!(
        at(F, 22, 24),
        mention(
            F_DECISIONS,
            "doc-billing-decisions",
            "unlinked",
            "docs/decisions.md"
        )
    );
}

#[test]
fn p19_fragment_names_the_section() {
    assert_eq!(
        at(F, 23, 32),
        mention(
            F_DECISIONS,
            "doc-billing-decisions#adr-log",
            "unlinked",
            "../decisions.md"
        )
    );
}

#[test]
fn p20_percent_escapes_are_decoded() {
    assert_eq!(
        at(F, 24, 11),
        mention(
            F_DECISIONS,
            "doc-billing-notes",
            "unlinked",
            "my%20notes.md"
        )
    );
    // The inbound scan (impact, the post-edit hook) compares the decoded last segment, so the
    // impact of the target lists the mention.
    let c = common::load_fixture("resolution-paths");
    let parsed = c.parse();
    let target = BTreeSet::from([Address::parse("doc-billing-notes").unwrap()]);
    let inbound: Vec<(String, u32, u32)> = inbound_positions(&c, &parsed, &target)
        .into_iter()
        .map(|(p, l, col, _)| (p.to_string(), l, col))
        .collect();
    assert_eq!(inbound, [(F.to_string(), 24, 11)]);
    let listed: Vec<String> = unlinked_of(&c, &parsed, &target)
        .iter()
        .map(|m| m.text.clone())
        .collect();
    assert_eq!(listed, ["my%20notes.md"]);
    let impact = plumb_core::impact::impact(
        &c,
        &plumb_core::impact::ImpactRequest {
            target: "doc-billing-notes",
            soft: false,
        },
    );
    let v = serde_json::to_value(&impact.result).unwrap();
    let texts: Vec<&str> = v["mentions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["my%20notes.md"]);
}

#[test]
fn p21_decoded_dot_dot_reads_the_file_directory_only() {
    assert_eq!(
        at(F, 25, 18),
        mention(
            F_DECISIONS,
            "doc-billing-decisions",
            "unlinked",
            "%2E%2E/decisions.md"
        )
    );
}

#[test]
fn p22_id_less_file_is_no_candidate() {
    assert_eq!(
        at(F, 26, 32),
        mention(F_DECISIONS, "doc-notes", "unlinked", "docs/notes.md")
    );
}

#[test]
fn p23_line_suffix_glob_and_fenced_code_are_no_paths() {
    assert_eq!(at(F, 27, 15), Outcome::Nothing);
    assert_eq!(at(F, 27, 42), Outcome::Nothing);
    assert_eq!(at(F, 31, 2), Outcome::Nothing);
}

#[test]
fn p24_instruction_file_of_the_sub_project() {
    assert_eq!(
        at(B, 19, 13),
        mention(
            B_LAYOUT,
            "doc-billing-decisions",
            "unlinked",
            "docs/decisions.md"
        )
    );
}

#[test]
fn p25_markers_selecting_different_candidates_select_none() {
    assert_eq!(
        at(F, 28, 26),
        mention(
            F_DECISIONS,
            "doc-billing-decisions",
            "marked",
            "docs/decisions.md"
        )
    );
    assert_eq!(
        unused_at(F, 28),
        [("doc-decisions".to_string(), "covers-nothing".to_string())]
    );
}

/// The truth set is complete: the fixture's path outcomes are exactly the rows above (no other
/// path mention or ambiguous path), and `expected/outcomes.json` agrees with them.
#[test]
fn outcomes_json_is_the_whole_truth_set() {
    let text = std::fs::read_to_string(
        common::fixture_dir("resolution-paths").join("expected/outcomes.json"),
    )
    .unwrap();
    let want: Value = serde_json::from_str(&text).unwrap();
    let r = result();
    let mut got_mentions = BTreeSet::new();
    for m in r["entries"].as_array().unwrap() {
        if m["kind"] == "path" {
            got_mentions.insert((
                m["path"].as_str().unwrap().to_string(),
                m["line"].as_u64().unwrap(),
                m["column"].as_u64().unwrap(),
                m["target"].as_str().unwrap().to_string(),
                m["status"].as_str().unwrap().to_string(),
            ));
        }
    }
    let mut got_ambiguous = BTreeSet::new();
    for a in r["ambiguous_paths"].as_array().unwrap() {
        got_ambiguous.insert((
            a["path"].as_str().unwrap().to_string(),
            a["line"].as_u64().unwrap(),
            a["column"].as_u64().unwrap(),
        ));
    }
    let (mut want_mentions, mut want_ambiguous) = (BTreeSet::new(), BTreeSet::new());
    for row in want["rows"].as_array().unwrap() {
        let place = (
            row["file"].as_str().unwrap().to_string(),
            row["line"].as_u64().unwrap(),
            row["column"].as_u64().unwrap(),
        );
        let outcome = match row["outcome"].as_str().unwrap() {
            "mention" => {
                want_mentions.insert((
                    place.0.clone(),
                    place.1,
                    place.2,
                    row["target"].as_str().unwrap().to_string(),
                    row["status"].as_str().unwrap().to_string(),
                ));
                mention(
                    row["source"].as_str().unwrap(),
                    row["target"].as_str().unwrap(),
                    row["status"].as_str().unwrap(),
                    row["text"].as_str().unwrap(),
                )
            }
            "ambiguous" => {
                want_ambiguous.insert(place.clone());
                Outcome::Ambiguous(
                    row["source"].as_str().unwrap().into(),
                    row["text"].as_str().unwrap().into(),
                    row["candidates"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|c| json!([c["path"], c["address"], c["link_command"]]))
                        .collect(),
                )
            }
            // US2 rows: an unresolved path is neither a mention nor an ambiguous path
            // (resolution_unresolved.rs checks them).
            "self" | "nothing" | "unresolved" => Outcome::Nothing,
            other => panic!("unknown outcome {other}"),
        };
        assert_eq!(at(&place.0, place.1, place.2), outcome, "{}", row["row"]);
    }
    assert_eq!(got_mentions, want_mentions);
    assert_eq!(got_ambiguous, want_ambiguous);
    let want_unused: BTreeSet<(String, u64, String, String)> = want["unused_markers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            (
                u["path"].as_str().unwrap().to_string(),
                u["line"].as_u64().unwrap(),
                u["target"].as_str().unwrap().to_string(),
                u["reason"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(unused().into_iter().collect::<BTreeSet<_>>(), want_unused);
    // Counts: P7, P8 and P12 are the ambiguous paths.
    assert_eq!(r["counts"]["ambiguous_paths"], 3);
}

/// FR-001 decoding, on the resolver alone (nearest-ranked candidate, no marker, no self tie):
/// `%` and two hex digits (either case) decode per segment; any other `%` stays; a segment
/// decoding to invalid UTF-8 or containing `/`, or a decoded last segment `.` or `..`, names
/// nothing; decoding happens before the `/`, `.`, `..` classification.
#[test]
fn decoding_rules() {
    let index: BTreeMap<&str, usize> = [
        ("docs/my notes.md", 1),
        ("docs/a%zz.md", 2),
        ("docs/x.md", 3),
        ("x.md", 4),
        ("docs/sub/x.md", 5),
        ("docs/É.md", 6),
    ]
    .into_iter()
    .collect();
    let r = |from: &str, c: &str| resolve_path(&index, &[], from, c);
    assert_eq!(r("docs/a.md", "my%20notes.md"), Some(1));
    assert_eq!(r("a.md", "docs/my%20notes.md"), Some(1));
    // Upper- and lower-case hex digits.
    assert_eq!(r("a.md", "docs/%c3%89.md"), Some(6));
    assert_eq!(r("a.md", "docs/%C3%89.md"), Some(6));
    // A `%` not followed by two hex digits stays as written.
    assert_eq!(r("a.md", "docs/a%zz.md"), Some(2));
    // `%2F` decodes to `/` inside a segment: the occurrence names nothing.
    assert_eq!(r("a.md", "docs%2Fx.md"), None);
    // Invalid UTF-8 after decoding: nothing.
    assert_eq!(r("a.md", "docs/%FF.md"), None);
    // A decoded last segment `.` or `..`: nothing.
    assert_eq!(r("a.md", "docs/x.md/%2E"), None);
    assert_eq!(r("a.md", "docs/x.md/%2E%2E"), None);
    assert_eq!(r("a.md", "docs/x.md/.%2E"), None);
    assert_eq!(r("a.md", "docs/sub/.%2E"), None);
    // A decoded first segment `..` or `.`: the file's directory only.
    assert_eq!(r("docs/sub/y.md", "%2E%2E/x.md"), Some(3));
    assert_eq!(r("docs/sub/y.md", "%2E/x.md"), Some(5));
    assert_eq!(r("docs/a.md", "%2E/my%20notes.md"), Some(1));
    // `./x.md` in `docs/`: only `docs/x.md`; never the root's `x.md`.
    assert_eq!(r("docs/a.md", "./x.md"), Some(3));
    assert_eq!(r("other/a.md", "./x.md"), None);
    assert_eq!(r("other/a.md", "x.md"), Some(4));
}

/// FR-001 readings with nested roots, on the resolver alone: every containing root is a
/// reading, longest first; `.`/`..`-leading paths read the file's directory only (C2); equal
/// readings are one.
#[test]
fn nested_roots_are_all_readings() {
    let index: BTreeMap<&str, usize> = [
        ("services/shared.md", 1),
        ("services/billing/notes.md", 2),
        ("docs/policies.md", 3),
        ("services/docs/x.md", 4),
    ]
    .into_iter()
    .collect();
    let roots = vec!["services/billing".to_string(), "services".to_string()];
    let r = |from: &str, c: &str| resolve_path(&index, &roots, from, c);
    // The outer root `services` is a reading too (C6).
    assert_eq!(r("services/billing/docs/x.md", "shared.md"), Some(1));
    assert_eq!(r("services/billing/CLAUDE.md", "shared.md"), Some(1));
    assert_eq!(
        r("services/billing/docs/guide/x.md", "billing/notes.md"),
        Some(2)
    );
    assert_eq!(r("services/billing/docs/guide/x.md", "docs/x.md"), Some(4));
    // A `..`-leading path reads only the file's directory (no fallback to a root; C2).
    assert_eq!(r("services/billing/docs/guide/x.md", "../shared.md"), None);
    assert_eq!(r("services/billing/docs/x.md", "../../shared.md"), Some(1));
    assert_eq!(
        r("services/billing/docs/guide/x.md", "../../docs/policies.md"),
        None
    );
    assert_eq!(
        r(
            "services/billing/docs/guide/x.md",
            "../../../../docs/policies.md"
        ),
        Some(3)
    );
}
