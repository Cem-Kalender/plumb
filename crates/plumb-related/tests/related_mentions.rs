//! 011 T001 (spec US1, FR-001–FR-003, rows R1–R13): `plumb related` lists only relations the
//! text does not state. One test per row, written by hand from the spec table; each builds a
//! small synthetic corpus in memory. The pair (s, c) shares the distinctive words `tern` and
//! `gannet` (lexical evidence), so c is a candidate with evidence whatever the mentions say;
//! filler notes keep those words distinctive (df² ≤ N).

use plumb_core::Corpus;
use plumb_core::mentions::MentionStatus;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_related::rank::{Excluded, RelatedEntry};
use plumb_related::{RelatedResult, related, related_all};
use serde_json::json;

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

[ref_types.see-also]
description = "Related reading."
class = "soft"

[mentions]
addresses = "see-also"
terms = "see-also"

[numberings.waiver]
description = "Waivers, defined in the waiver register. Cite one by its key, for example K1."
pattern = "K[1-9]"
registers = ["note-reg"]
"#;

/// Notes that share no word with anything (they keep `tern` and `gannet` distinctive).
const FILLER: [(&str, &str); 6] = [
    ("f1", "Anvil brook."),
    ("f2", "Cobalt drum."),
    ("f3", "Ember flute."),
    ("f4", "Garnet harp."),
    ("f5", "Iris jetty."),
    ("f6", "Kelp lantern."),
];

/// A note: its ID is `note-<name>`, `extra` more frontmatter lines, then `body`.
fn note(name: &str, extra: &str, body: &str) -> (String, String) {
    (
        format!("notes/{name}.md"),
        format!("---\nid: note-{name}\ntype: note\ntitle: {name}\n{extra}---\n\n{body}\n"),
    )
}

/// The corpus of `notes` plus the filler, with `notlinks` as `plumb.notlinks`.
fn kb_with(schema: &str, notes: &[(String, String)], notlinks: &str) -> Corpus {
    let mut c = Corpus::new(parse_schema(schema).unwrap());
    let filler = FILLER.iter().map(|(n, b)| note(n, "", b));
    for (path, text) in notes.iter().cloned().chain(filler) {
        c.insert_file(RelPath::new(&path).unwrap(), &text);
    }
    c.set_notlinks(&format!("{{\"plumb_notlinks\":1}}\n{notlinks}"), false);
    c
}

fn kb(notes: &[(String, String)], notlinks: &str) -> Corpus {
    kb_with(SCHEMA, notes, notlinks)
}

fn list(c: &Corpus, subject: &str) -> RelatedResult {
    let r = related(c, subject, Some(10_000));
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(r.result.refused.is_none(), "{:?}", r.result.refused);
    r.result
}

fn in_path<'r>(r: &'r RelatedResult, path: &str) -> Vec<&'r RelatedEntry> {
    r.entries
        .iter()
        .filter(|e| e.candidate.path.as_str() == path)
        .collect()
}

fn families(e: &RelatedEntry) -> Vec<&'static str> {
    e.families.iter().map(|(n, _)| n).collect()
}

fn excluded(linked: usize, notlinked: usize, mentioned: usize) -> Excluded {
    Excluded {
        linked,
        notlinked,
        mentioned,
    }
}

/// The status of every mention from `source` to `target` (a precondition of a row).
fn statuses(c: &Corpus, source: &str, target: &str) -> Vec<MentionStatus> {
    let parsed = c.parse();
    plumb_core::mentions::all(c, &parsed)
        .0
        .into_iter()
        .filter(|m| m.source.as_str() == source && m.target.as_str() == target)
        .map(|m| m.status)
        .collect()
}

/// R1: the subject has an unlinked mention of the candidate.
#[test]
fn r01_subject_mentions_candidate_unlinked() {
    let c = kb(
        &[
            note("s", "", "Tern gannet, see note-c."),
            note("c", "", "Tern gannet osprey."),
        ],
        "",
    );
    assert_eq!(statuses(&c, "note-s", "note-c"), [MentionStatus::Unlinked]);
    let r = list(&c, "note-s");
    assert!(in_path(&r, "notes/c.md").is_empty(), "{:?}", r.entries);
    assert_eq!(r.excluded, excluded(0, 0, 1));
}

/// R2: the candidate has an unlinked mention of the subject (the other orientation).
#[test]
fn r02_candidate_mentions_subject_unlinked() {
    let c = kb(
        &[
            note("s", "", "Tern gannet."),
            note("c", "", "Tern gannet osprey, see note-s."),
        ],
        "",
    );
    assert_eq!(statuses(&c, "note-c", "note-s"), [MentionStatus::Unlinked]);
    let r = list(&c, "note-s");
    assert!(in_path(&r, "notes/c.md").is_empty(), "{:?}", r.entries);
    assert_eq!(r.excluded, excluded(0, 0, 1));
}

/// R3: the mention is in a section of the subject document (containment).
#[test]
fn r03_mention_in_a_section_of_the_subject_document() {
    let c = kb(
        &[
            note(
                "s",
                "",
                "Tern gannet.\n\n## Part\n<!-- plumb:anchor part -->\n\nSee note-c.",
            ),
            note("c", "", "Tern gannet osprey."),
        ],
        "",
    );
    assert_eq!(
        statuses(&c, "note-s#part", "note-c"),
        [MentionStatus::Unlinked]
    );
    let r = list(&c, "note-s");
    assert!(in_path(&r, "notes/c.md").is_empty(), "{:?}", r.entries);
    assert_eq!(r.excluded, excluded(0, 0, 1));
}

/// R4: the subject is a section; the mention is in a sibling section of the same document: no
/// containment, so the candidate is listed, with no `mention` family.
#[test]
fn r04_mention_in_a_sibling_section_does_not_exclude() {
    let c = kb(
        &[
            note(
                "s",
                "",
                "Heron.\n\n## Birds\n<!-- plumb:anchor birds -->\n\nTern gannet.\n\n## Other\n<!-- plumb:anchor other -->\n\nSee note-c.",
            ),
            note("c", "", "Tern gannet osprey."),
        ],
        "",
    );
    assert_eq!(
        statuses(&c, "note-s#other", "note-c"),
        [MentionStatus::Unlinked]
    );
    let r = list(&c, "note-s#birds");
    let got = in_path(&r, "notes/c.md");
    assert_eq!(got.len(), 1, "{:?}", r.entries);
    assert_eq!(families(got[0]), ["lexical"]);
    assert_eq!(r.excluded, excluded(0, 0, 0));
}

/// R5: the mention targets a section inside the candidate's document; the candidate is that
/// document.
#[test]
fn r05_mention_of_a_section_excludes_its_document() {
    let c = kb(
        &[
            note("s", "", "Tern gannet, see note-c#tide."),
            note(
                "c",
                "",
                "Tern gannet osprey.\n\n## Tide\n<!-- plumb:anchor tide -->\n\nEbb flow.",
            ),
        ],
        "",
    );
    assert_eq!(
        statuses(&c, "note-s", "note-c#tide"),
        [MentionStatus::Unlinked]
    );
    let r = list(&c, "note-s");
    assert!(in_path(&r, "notes/c.md").is_empty(), "{:?}", r.entries);
    assert_eq!(r.excluded, excluded(0, 0, 1));
}

/// R6: a marked mention (a mention marker) between subject and candidate.
#[test]
fn r06_marked_mention_excludes() {
    let c = kb(
        &[
            note(
                "s",
                "",
                "Tern gannet, see note-c. <!-- plumb:mention note-c -->",
            ),
            note("c", "", "Tern gannet osprey."),
        ],
        "",
    );
    assert_eq!(statuses(&c, "note-s", "note-c"), [MentionStatus::Marked]);
    let r = list(&c, "note-s");
    assert!(in_path(&r, "notes/c.md").is_empty(), "{:?}", r.entries);
    assert_eq!(r.excluded, excluded(0, 0, 1));
}

/// R7: only a dismissed mention (a term the candidate defines), and the pair is lexically
/// related: listed, with no `mention` family, and the dismissed citation of the term gives no
/// vocabulary evidence.
#[test]
fn r07_dismissed_mention_is_no_evidence() {
    let notes = [
        note("s", "", "Tern gannet near the brine pump."),
        note("c", "defines: [brine pump]\n", "Tern gannet osprey."),
    ];
    let c = kb(
        &notes,
        r#"{"from":"note-s","to":"note-c","text":"brine pump","reason":"the machine, not the definition"}"#,
    );
    assert_eq!(statuses(&c, "note-s", "note-c"), [MentionStatus::Dismissed]);
    let r = list(&c, "note-s");
    let got = in_path(&r, "notes/c.md");
    assert_eq!(got.len(), 1, "{:?}", r.entries);
    assert_eq!(families(got[0]), ["lexical"]);
    assert_eq!(r.excluded, excluded(0, 0, 0));
}

/// R8: subject and candidate both cite key K1 (unlinked citations of a third item, the
/// register): vocabulary counts K1; the register itself is left to `mentions`.
#[test]
fn r08_unlinked_citations_of_a_third_item_count_for_vocabulary() {
    let c = kb(
        &[
            note("s", "", "Tern cites K1."),
            note("c", "", "Gannet notes K1."),
            note(
                "reg",
                "",
                "| Key | Waiver |\n|---|---|\n| K1 | Storm hold |",
            ),
        ],
        "",
    );
    assert_eq!(
        statuses(&c, "note-s", "note-reg"),
        [MentionStatus::Unlinked]
    );
    assert_eq!(
        statuses(&c, "note-c", "note-reg"),
        [MentionStatus::Unlinked]
    );
    let r = list(&c, "note-s");
    let got = in_path(&r, "notes/c.md");
    assert_eq!(got.len(), 1, "{:?}", r.entries);
    assert_eq!(families(got[0]), ["vocabulary"]);
    assert_eq!(got[0].families.vocabulary.as_ref().unwrap().reasons, ["K1"]);
    assert!(in_path(&r, "notes/reg.md").is_empty(), "{:?}", r.entries);
    assert_eq!(r.excluded, excluded(0, 0, 1));
}

/// R9: both cite K1, the candidate's citation dismissed: K1 does not count for the candidate's
/// side (a third note with an unlinked citation still shares it).
#[test]
fn r09_dismissed_citation_does_not_count_for_vocabulary() {
    let c = kb(
        &[
            note("s", "", "Tern cites K1."),
            note("c", "", "Gannet notes K1."),
            note("d", "", "Heron files K1."),
            note(
                "reg",
                "",
                "| Key | Waiver |\n|---|---|\n| K1 | Storm hold |",
            ),
        ],
        r#"{"from":"note-c","to":"note-reg","text":"K1","reason":"another register's K1"}"#,
    );
    assert_eq!(
        statuses(&c, "note-c", "note-reg"),
        [MentionStatus::Dismissed]
    );
    let r = list(&c, "note-s");
    assert!(in_path(&r, "notes/c.md").is_empty(), "{:?}", r.entries);
    let d = in_path(&r, "notes/d.md");
    assert_eq!(d.len(), 1, "{:?}", r.entries);
    assert_eq!(d[0].families.vocabulary.as_ref().unwrap().reasons, ["K1"]);
    // From the candidate's side: K1 is not its item, so neither s nor d is a candidate by it.
    let r = list(&c, "note-c");
    assert!(r.entries.is_empty(), "{:?}", r.entries);
}

/// R10: the pair is linked (the candidate references the subject) and also mentioned (the
/// subject's unlinked mention of the candidate): counted `linked` only.
#[test]
fn r10_linked_and_mentioned_counts_linked() {
    let c = kb(
        &[
            note("s", "", "Tern gannet, see note-c."),
            note(
                "c",
                "refs:\n  see-also:\n    - note-s\n",
                "Tern gannet osprey.",
            ),
        ],
        "",
    );
    assert_eq!(statuses(&c, "note-s", "note-c"), [MentionStatus::Unlinked]);
    let r = list(&c, "note-s");
    assert!(in_path(&r, "notes/c.md").is_empty(), "{:?}", r.entries);
    assert_eq!(r.excluded, excluded(1, 0, 0));
}

/// R11: the pair is recorded `notlink --related` and also unlinked-mentioned: counted
/// `notlinked` only.
#[test]
fn r11_notlinked_and_mentioned_counts_notlinked() {
    let c = kb(
        &[
            note("s", "", "Tern gannet, see note-c."),
            note("c", "", "Tern gannet osprey."),
        ],
        r#"{"from":"note-c","to":"note-s","kind":"related","reason":"birds, no dependency"}"#,
    );
    assert_eq!(statuses(&c, "note-s", "note-c"), [MentionStatus::Unlinked]);
    let r = list(&c, "note-s");
    assert!(in_path(&r, "notes/c.md").is_empty(), "{:?}", r.entries);
    assert_eq!(r.excluded, excluded(0, 1, 0));
}

/// R12: `--all`: a document pair with an unlinked mention in any segment is never listed, and
/// counted `mentioned`. Subject b alone still lists a's other section (no containment with the
/// mentioning section), as for a declared reference (010 FR-037).
#[test]
fn r12_all_never_lists_a_mentioned_document_pair() {
    let c = kb(
        &[
            note(
                "a",
                "",
                "Heron.\n\n## Birds\n<!-- plumb:anchor birds -->\n\nTern gannet.\n\n## Other\n<!-- plumb:anchor other -->\n\nSee note-b.",
            ),
            note("b", "", "Tern gannet osprey."),
        ],
        "",
    );
    assert_eq!(
        statuses(&c, "note-a#other", "note-b"),
        [MentionStatus::Unlinked]
    );
    let one = list(&c, "note-b");
    assert!(
        one.entries
            .iter()
            .any(|e| e.candidate.address.as_deref() == Some("note-a#birds")),
        "{:?}",
        one.entries
    );
    let all = related_all(&c, Some(1000)).result;
    assert!(
        !all.pairs.iter().any(|p| {
            let k = [p.subject.path.as_str(), p.candidate.path.as_str()];
            k.contains(&"notes/a.md") && k.contains(&"notes/b.md")
        }),
        "{:?}",
        all.pairs
    );
    // Subject a: b's head segment (lexical evidence) is excluded as mentioned; subject b: no
    // excluded segment of a has evidence.
    assert_eq!(all.excluded, excluded(0, 0, 1));
}

/// R13: a corpus without `[mentions]` and without mentions: the output as before, with no
/// `mention` family and `excluded.mentioned: 0`.
#[test]
fn r13_corpus_without_mentions() {
    let schema = SCHEMA.split("[mentions]").next().unwrap();
    let c = kb_with(
        schema,
        &[
            note("s", "", "Tern gannet."),
            note("c", "", "Tern gannet osprey."),
        ],
        "",
    );
    let parsed = c.parse();
    assert!(plumb_core::mentions::all(&c, &parsed).0.is_empty());
    let r = list(&c, "note-s");
    let v = serde_json::to_value(&r).unwrap();
    assert_eq!(
        v["excluded"],
        json!({"linked": 0, "notlinked": 0, "mentioned": 0})
    );
    assert_eq!(v["entries"].as_array().unwrap().len(), 1);
    assert_eq!(v["entries"][0]["path"], "notes/c.md");
    assert_eq!(v["entries"][0]["score"], "0.016393");
    assert_eq!(
        v["entries"][0]["families"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["lexical"]
    );
    let all = serde_json::to_value(related_all(&c, None).result).unwrap();
    assert_eq!(
        all["excluded"],
        json!({"linked": 0, "notlinked": 0, "mentioned": 0})
    );
}
