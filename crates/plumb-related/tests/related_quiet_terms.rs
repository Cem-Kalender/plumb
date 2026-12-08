//! 011 T018, row T18 (spec FR-024; research R5): a quiet term declared in one document and
//! written in others. `plumb related` vocabulary (as `plumb sections` exports it) holds the quiet
//! term for its declaring segment and for no segment that only writes it; `plumb status` counts
//! and the post-edit hook's data (`mentions::post_edit`) hold no quiet occurrence. Written by
//! hand from the spec table; plumb-core cannot depend on plumb-related, so the row lives here.

use std::collections::BTreeSet;

use plumb_core::Corpus;
use plumb_core::model::{Address, RelPath};
use plumb_core::schema::parse_schema;
use plumb_related::sections::sections;

const SCHEMA: &str = r#"schema_version = 1

[corpus]
include = ["**/*.md"]

[terms]
field = "defines"
description = "Terms this document defines."

[doc_types.note]
description = "Working notes."
id_prefix = "note"
dir = "notes"
[doc_types.note.fields.title]
description = "Short title."
required = true
kind = "string"

[ref_types.uses-term]
description = "The source uses a term defined by the target."
class = "soft"

[mentions]
terms = "uses-term"
"#;

/// `note-ledger` declares `Ledger` and `Batch`; `note-a` and `note-b` write both.
fn kb(quiet: &str) -> Corpus {
    let mut c = Corpus::new(parse_schema(&format!("{SCHEMA}{quiet}")).unwrap());
    for (p, t) in [
        (
            "notes/ledger.md",
            "---\nid: note-ledger\ntype: note\ntitle: Ledger\ndefines:\n  - Ledger\n  - Batch\n---\n\nThe book of postings.\n",
        ),
        (
            "notes/a.md",
            "---\nid: note-a\ntype: note\ntitle: A\n---\n\nThe Ledger takes a Batch.\n",
        ),
        (
            "notes/b.md",
            "---\nid: note-b\ntype: note\ntitle: B\n---\n\nEach Batch closes the Ledger.\n",
        ),
    ] {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    c
}

/// Per segment address: its `terms` signal and the texts of its term mentions.
fn signals(c: &Corpus) -> Vec<(String, Vec<String>, Vec<String>)> {
    let r = sections(c, &[]);
    assert!(r.result.refused.is_none());
    r.result
        .segments
        .iter()
        .map(|s| {
            let v = serde_json::to_value(s).unwrap();
            (
                v["address"].as_str().unwrap().to_string(),
                s.signals.terms.clone(),
                s.signals
                    .mentions
                    .iter()
                    .filter(|m| m.kind == "term")
                    .map(|m| m.text.clone())
                    .collect(),
            )
        })
        .collect()
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn t18_quiet_term_counts_its_declaration_only() {
    // Without quiet terms: both terms are cited by the writing notes.
    let loud = signals(&kb(""));
    assert_eq!(
        loud,
        vec![
            (
                "note-a".to_string(),
                s(&["Batch", "Ledger"]),
                s(&["Ledger", "Batch"])
            ),
            (
                "note-b".to_string(),
                s(&["Batch", "Ledger"]),
                s(&["Batch", "Ledger"])
            ),
            ("note-ledger".to_string(), s(&["Batch", "Ledger"]), s(&[])),
        ]
    );
    // `Ledger` quiet: its declaration still counts (the declaring head segment), none of its
    // occurrences does.
    let c = kb("quiet_terms = [\"Ledger\"]\n");
    assert_eq!(
        signals(&c),
        vec![
            ("note-a".to_string(), s(&["Batch"]), s(&["Batch"])),
            ("note-b".to_string(), s(&["Batch"]), s(&["Batch"])),
            ("note-ledger".to_string(), s(&["Batch", "Ledger"]), s(&[])),
        ]
    );

    // `plumb status`: two open mentions (the two `Batch`), not four.
    let st = serde_json::to_value(plumb_core::status::status(&c).result).unwrap();
    assert_eq!(st["mentions"]["corpus"], 2, "{}", st["mentions"]);
    let st = serde_json::to_value(plumb_core::status::status(&kb("")).result).unwrap();
    assert_eq!(st["mentions"]["corpus"], 4, "{}", st["mentions"]);

    // The post-edit hook's data: editing `notes/a.md` (outbound) and the declaring note
    // (inbound) shows no `Ledger` occurrence.
    let parsed = c.parse();
    let (out, inn) = plumb_core::mentions::post_edit(
        &c,
        &parsed,
        &RelPath::new("notes/a.md").unwrap(),
        &BTreeSet::new(),
    );
    assert_eq!(
        out.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
        ["Batch"]
    );
    assert!(inn.is_empty());
    let items: BTreeSet<Address> = [Address::parse("note-ledger").unwrap()].into();
    let (out, inn) = plumb_core::mentions::post_edit(
        &c,
        &parsed,
        &RelPath::new("notes/ledger.md").unwrap(),
        &items,
    );
    assert!(out.is_empty());
    assert_eq!(
        inn.iter()
            .map(|m| (m.path.as_str(), m.text.as_str()))
            .collect::<Vec<_>>(),
        [("notes/a.md", "Batch"), ("notes/b.md", "Batch")]
    );
}
