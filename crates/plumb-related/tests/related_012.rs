//! 012 T010 (US1; spec FR-002, rows D13 and D25): records by containment and `plumb related` on
//! `tests/fixtures/ab012-anchor` with `note-quay` sharing rare words with `## Crossing` (its
//! line 7 rewritten). Written by hand from the spec table; plumb-core cannot depend on
//! plumb-related, so the rows live here.

use std::collections::BTreeMap;
use std::path::Path;

use plumb_core::Corpus;
use plumb_core::edit::anchor::{AnchorRequest, anchor};
use plumb_core::mentions::MentionStatus;
use plumb_core::model::{Address, RelPath};
use plumb_core::schema::parse_schema;
use plumb_related::rank::Context;
use plumb_related::{RelatedResult, related};

fn fixture() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ab012-anchor")
}

/// The fixture with `note-quay` sharing the words of `## Crossing` ("Boarding", "timetable"),
/// and `notlinks` as `plumb.notlinks`.
fn kb(notlinks: &[&str]) -> Corpus {
    let root = fixture();
    let schema = parse_schema(&std::fs::read_to_string(root.join("plumb.toml")).unwrap()).unwrap();
    let mut c = Corpus::new(schema);
    let mut files: BTreeMap<&str, String> = BTreeMap::new();
    for p in [
        "notes/ferry.md",
        "notes/quay.md",
        "notes/pier.md",
        "regs/decisions.md",
    ] {
        files.insert(p, std::fs::read_to_string(root.join(p)).unwrap());
    }
    let quay = files.get_mut("notes/quay.md").unwrap();
    assert!(quay.contains("The quay opens at six.\n"));
    *quay = quay.replace(
        "The quay opens at six.\n",
        "Boarding and the old timetable wait for the harbour master.\n",
    );
    for (p, t) in files {
        c.insert_file(RelPath::new(p).unwrap(), &t);
    }
    let mut text = String::from("{\"plumb_notlinks\":1}\n");
    for l in notlinks {
        text.push_str(l);
        text.push('\n');
    }
    c.set_notlinks(&text, false);
    c
}

/// `plumb anchor note-ferry Crossing`, applied.
fn anchor_crossing(c: &Corpus) -> Corpus {
    let run = anchor(
        c,
        &AnchorRequest {
            scope: "note-ferry",
            heading: "Crossing",
            ..AnchorRequest::default()
        },
    );
    assert!(run.result.refused.is_none(), "{:?}", run.result.refused);
    run.plan.apply(c)
}

fn list(c: &Corpus, subject: &str) -> RelatedResult {
    let r = related(c, subject, Some(10_000));
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(r.result.refused.is_none(), "{:?}", r.result.refused);
    r.result
}

fn quay_entries(r: &RelatedResult) -> usize {
    r.entries
        .iter()
        .filter(|e| e.candidate.path.as_str() == "notes/quay.md")
        .count()
}

/// D13: a `related` record of the documents excludes `note-quay` from the new section's
/// candidates, counted in `excluded.notlinked`, as for `note-ferry` before the anchor.
#[test]
fn d13_related_record_survives_anchor() {
    let c = kb(&[r#"{"from":"note-ferry","to":"note-quay","reason":"r","kind":"related"}"#]);
    let before = list(&c, "note-ferry");
    assert_eq!(quay_entries(&before), 0, "{:?}", before.entries);
    assert!(before.excluded.notlinked >= 1, "{:?}", before.excluded);
    let after = anchor_crossing(&c);
    let r = list(&after, "note-ferry#crossing");
    assert_eq!(quay_entries(&r), 0, "{:?}", r.entries);
    assert_eq!(
        r.excluded.notlinked, before.excluded.notlinked,
        "{:?}",
        r.excluded
    );
}

/// D25: D1's record (`note-ferry`, `note-quay`, `note-quay`) dismisses the occurrence under the
/// new section, so it is no evidence (011 FR-002): no mention pair, and `note-quay` is listed.
#[test]
fn d25_dismissed_by_containment_excludes_nothing() {
    let c = kb(&[r#"{"from":"note-ferry","to":"note-quay","text":"note-quay","reason":"r"}"#]);
    let after = anchor_crossing(&c);
    let parsed = after.parse();
    let statuses: Vec<MentionStatus> = plumb_core::mentions::all(&after, &parsed)
        .0
        .into_iter()
        .filter(|m| m.source.as_str() == "note-ferry#crossing" && m.target.as_str() == "note-quay")
        .map(|m| m.status)
        .collect();
    assert_eq!(statuses, [MentionStatus::Dismissed]);
    let ctx = Context::build(&after, &parsed);
    let crossing = Address::parse("note-ferry#crossing").unwrap();
    let quay = Address::parse("note-quay").unwrap();
    let pairs = ctx.signals.mentioned.get(&crossing);
    assert!(
        pairs.is_none_or(|p| !p.contains(&quay)),
        "{:?}",
        ctx.signals.mentioned
    );
    let r = list(&after, "note-ferry#crossing");
    assert!(quay_entries(&r) >= 1, "{:?} {:?}", r.entries, r.excluded);
    assert_eq!(r.excluded.mentioned, 0, "{:?}", r.excluded);
}
