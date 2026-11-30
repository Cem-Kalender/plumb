//! 007 US2 (T017): emphasis-line definitions and their entries (spec FR-010–FR-015,
//! contracts/syntax.md "Emphasis-line definitions" and "Emphasis-line entries"). Every expected
//! key, line and entry text is written by hand from the inputs below.

use std::fs;

use plumb_core::Corpus;
use plumb_core::mentions::{self, MentionKind};
use plumb_core::model::RelPath;
use plumb_core::numbering::{self, KeyIndex};
use plumb_core::schema::{DefiningForm, parse_schema};
use plumb_core::validate::validate;

/// The example schema plus `extra` (TOML text).
fn corpus_with(extra: &str, files: &[(&str, &str)]) -> Corpus {
    let example = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/schema/plumb.toml"),
    )
    .unwrap();
    let schema = parse_schema(&format!("{example}\n{extra}")).unwrap();
    let mut corpus = Corpus::new(schema);
    for (path, text) in files {
        corpus.insert_file(RelPath::new(path).unwrap(), text);
    }
    corpus
}

fn rfc(forms: &str, extra: &str) -> String {
    format!(
        "[numberings.rfc]\ndescription = \"Decisions.\"\npattern = \"RFC-[1-9][0-9]*\"\nregisters = [\"rule-log\"]\nundefined = \"finding\"\nforms = [{forms}]\n{extra}"
    )
}

/// Every definition as (numbering, key, line, defining form), in index order.
fn definitions(corpus: &Corpus) -> Vec<(String, String, u32, DefiningForm)> {
    let parsed = corpus.parse();
    let compiled = numbering::compile(&corpus.schema);
    let docs = &parsed.documents;
    let index = KeyIndex::build(&compiled, docs, |di| {
        corpus.files().get(&docs[di].path).map(String::as_str)
    });
    let mut v: Vec<_> = index
        .defs
        .values()
        .flatten()
        .map(|d| (d.numbering.clone(), d.key.clone(), d.line, d.defining_form))
        .collect();
    v.sort_by_key(|d| d.2);
    v
}

/// (rule, line, value) of every finding of `corpus`.
fn findings(corpus: &Corpus) -> Vec<(String, u32, String)> {
    validate(corpus)
        .result
        .findings
        .iter()
        .map(|f| (f.rule.as_str().to_string(), f.line, f.value.clone()))
        .collect()
}

/// One paragraph per row of the contracts/syntax.md table, each with its own key.
const TABLE: &str = "---
id: rule-log
type: rule
title: Log
---
# Log

*RFC-1 · accepted*

**RFC-2** · accepted

***RFC-3 · accepted***

*`RFC-4` · accepted*

*[RFC-5](#rfc-5) · accepted*

*RFC-6 · accepted*
Decision text.

See *RFC-7*

[*RFC-8*](#x)

*Status: RFC-9*

*RFC-10a*

*RFC*-11

> *RFC-12 · accepted*

- *RFC-13 · accepted*

_RFC-14 · accepted_
";

/// FR-010: every row of the table under `forms = [\"emphasis-line\"]`; the keys that do not
/// define are citations (undefined here).
#[test]
fn emphasis_line_table() {
    let corpus = corpus_with(&rfc("\"emphasis-line\"", ""), &[("rules/log.md", TABLE)]);
    let e = DefiningForm::EmphasisLine;
    let want: Vec<(String, String, u32, DefiningForm)> = [
        ("RFC-1", 8),
        ("RFC-2", 10),
        ("RFC-3", 12),
        ("RFC-4", 14),
        ("RFC-5", 16),
        ("RFC-6", 18),
        ("RFC-14", 35),
    ]
    .into_iter()
    .map(|(k, l)| ("rfc".to_string(), k.to_string(), l, e))
    .collect();
    assert_eq!(definitions(&corpus), want);
    let undefined = |k: &str, l: u32| ("citation.undefined".to_string(), l, k.to_string());
    assert_eq!(
        findings(&corpus),
        [
            undefined("RFC-7", 21),
            undefined("RFC-8", 23),
            undefined("RFC-9", 25),
            undefined("RFC-11", 29),
            undefined("RFC-12", 31),
            undefined("RFC-13", 33),
        ]
    );
}

/// FR-011: without `emphasis-line`, emphasized paragraphs define nothing (the list item defines
/// as a list item under the default forms).
#[test]
fn emphasis_line_is_opt_in() {
    let corpus = corpus_with(
        "[numberings.rfc]\ndescription = \"Decisions.\"\npattern = \"RFC-[1-9][0-9]*\"\nregisters = [\"rule-log\"]\n",
        &[("rules/log.md", TABLE)],
    );
    assert_eq!(
        definitions(&corpus),
        [(
            "rfc".to_string(),
            "RFC-13".to_string(),
            33,
            DefiningForm::ListItem
        )]
    );
    let corpus = corpus_with(
        &rfc("\"table-row\", \"list-item\", \"heading\"", ""),
        &[("rules/log.md", TABLE)],
    );
    assert_eq!(definitions(&corpus).len(), 1);
}

const DUPLICATE: &str = "---
id: rule-log
type: rule
title: Log
---
# Log

*RFC-5 · accepted*
Payment terms.

| Key | Text |
|-----|------|
| RFC-5 | again |
";

/// FR-014: an emphasis line and a table row defining the same key are both duplicates.
#[test]
fn duplicate_across_emphasis_line_and_table_row() {
    let corpus = corpus_with(
        &rfc("\"table-row\", \"emphasis-line\"", ""),
        &[("rules/log.md", DUPLICATE)],
    );
    let got: Vec<(String, u32)> = findings(&corpus)
        .into_iter()
        .map(|(r, l, _)| (r, l))
        .collect();
    assert_eq!(
        got,
        [
            ("numbering.duplicate".to_string(), 8),
            ("numbering.duplicate".to_string(), 13),
        ]
    );
}

const ENTRIES: &str = "---
id: rule-log
type: rule
title: Log
---
# Log

## Decisions
<!-- plumb:anchor decisions -->

*RFC-1 · accepted*
First text.

A second paragraph.

---

| Currency | Decimals |
|----------|----------|
| EUR | 2 |

*Not a key · note*

*RFC-2 · accepted*
Second text.

#### Deep heading

Outside every entry.

*RFC-3 · accepted*
Third text.

| Key | Text |
|-----|------|
| T-1 | a row of another numbering |

*RFC-4 · accepted*
Fourth text.

# Back to level one

*RFC-5 · accepted*
Last text.
";

/// contracts/syntax.md "Emphasis-line entries": an entry ends at a heading of any level, at the
/// next counting definition of another numbering sharing the register, or at the document end;
/// a second paragraph, a thematic break, a non-defining table and an emphasized non-key
/// paragraph stay inside.
#[test]
fn emphasis_line_entry_ranges() {
    let extra = "entries = true\n[numberings.t]\ndescription = \"Tables.\"\npattern = \"T-[0-9]+\"\nregisters = [\"rule-log\"]\nforms = [\"table-row\"]\n";
    let corpus = corpus_with(
        &rfc("\"emphasis-line\"", extra),
        &[("rules/log.md", ENTRIES)],
    );
    let parsed = corpus.parse();
    let doc = &parsed.documents[0];
    let src = plumb_core::normalize(ENTRIES);
    let mut got: Vec<(&str, &str, u32, Option<&str>)> = doc
        .entries
        .iter()
        .map(|e| {
            (
                e.key.as_str(),
                &src[e.range.clone()],
                e.line,
                e.owner.map(|i| doc.sections[i].anchor.as_str()),
            )
        })
        .collect();
    got.sort_by_key(|g| g.2);
    assert_eq!(
        got,
        [
            (
                "RFC-1",
                "*RFC-1 · accepted*\nFirst text.\n\nA second paragraph.\n\n---\n\n| Currency | Decimals |\n|----------|----------|\n| EUR | 2 |\n\n*Not a key · note*\n\n",
                11,
                Some("decisions")
            ),
            (
                "RFC-2",
                "*RFC-2 · accepted*\nSecond text.\n\n",
                24,
                Some("decisions")
            ),
            (
                "RFC-3",
                "*RFC-3 · accepted*\nThird text.\n\n| Key | Text |\n|-----|------|\n",
                31,
                Some("decisions")
            ),
            (
                "RFC-4",
                "*RFC-4 · accepted*\nFourth text.\n\n",
                38,
                Some("decisions")
            ),
            ("RFC-5", "*RFC-5 · accepted*\nLast text.\n", 43, None),
        ]
    );
    // The other numbering's row is no entry (no `entries` there).
    assert!(doc.entries.iter().all(|e| e.numbering == "rfc"));
    assert_eq!(findings(&corpus), []);
}

/// FR-015: without `entries`, a citation of an emphasis-line key is a key mention of the
/// innermost anchored section containing the paragraph, or the file.
#[test]
fn citation_without_entries_names_the_section_or_file() {
    let guide = "---\nid: rule-guide\ntype: rule\ntitle: Guide\n---\n# Guide\n\nAs RFC-1 and RFC-5 decide.\n";
    let corpus = corpus_with(
        &format!(
            "[mentions]\naddresses = \"see-also\"\n{}",
            rfc("\"emphasis-line\"", "")
        ),
        &[("rules/log.md", ENTRIES), ("rules/guide.md", guide)],
    );
    let parsed = corpus.parse();
    let (all, undefined) = mentions::all_with_undefined(&corpus, &parsed);
    let got: Vec<(String, String)> = all
        .iter()
        .filter(|m| m.kind == MentionKind::Key)
        .map(|m| (m.text.clone(), m.target.to_string()))
        .collect();
    assert_eq!(
        got,
        [
            ("RFC-1".to_string(), "rule-log#decisions".to_string()),
            ("RFC-5".to_string(), "rule-log".to_string()),
        ]
    );
    assert!(undefined.is_empty(), "{undefined:?}");
    // With entries, the same citations name the entries.
    let corpus = corpus_with(
        &format!(
            "[mentions]\naddresses = \"see-also\"\n{}",
            rfc("\"emphasis-line\"", "entries = true\n")
        ),
        &[("rules/log.md", ENTRIES), ("rules/guide.md", guide)],
    );
    let parsed = corpus.parse();
    let (all, _) = mentions::all_with_undefined(&corpus, &parsed);
    let got: Vec<String> = all
        .iter()
        .filter(|m| m.kind == MentionKind::Key)
        .map(|m| m.target.to_string())
        .collect();
    assert_eq!(got, ["rule-log@RFC-1", "rule-log@RFC-5"]);
}

/// 0.1.4: the title-line layouts of FR-010 (b) rule 2, with their negatives.
const TITLES: &str = "---
id: rule-log
type: rule
title: Log
---
# Log

**Records are kept for seven years.**
*RFC-1 · accepted · 2026-03-01*

Body text of the first decision.

**Retention rules** (who may delete what)
*RFC-2 · accepted*

**RFC-3 · the title defines**
*RFC-4 · not a second definition*

**Three lines**
Plain second line.
*RFC-5 · third line*

Plain first line.
*RFC-6 · second line*

*Italic title*
*RFC-7 · second line*

**Title**
See *RFC-8*

**Title**  
*`RFC-9` · hard break and code span*
";

/// 0.1.4 FR-010 (b): a key at the start of the emphasis on the second line of a paragraph whose
/// first line starts with strong emphasis defines; on a third line, after a plain or italic
/// first line, or after text on the second line it is a citation. One definition per
/// paragraph: a key in the title wins.
#[test]
fn emphasis_line_under_a_title() {
    let corpus = corpus_with(&rfc("\"emphasis-line\"", ""), &[("rules/log.md", TITLES)]);
    let e = DefiningForm::EmphasisLine;
    let want: Vec<(String, String, u32, DefiningForm)> =
        [("RFC-1", 9), ("RFC-2", 14), ("RFC-3", 16), ("RFC-9", 33)]
            .into_iter()
            .map(|(k, l)| ("rfc".to_string(), k.to_string(), l, e))
            .collect();
    assert_eq!(definitions(&corpus), want);
    let undefined = |k: &str, l: u32| ("citation.undefined".to_string(), l, k.to_string());
    assert_eq!(
        findings(&corpus),
        [
            undefined("RFC-4", 17),
            undefined("RFC-5", 21),
            undefined("RFC-6", 24),
            undefined("RFC-7", 27),
            undefined("RFC-8", 30),
        ]
    );
    // Without `emphasis-line` nothing here defines.
    let corpus = corpus_with(
        &rfc("\"table-row\", \"list-item\", \"heading\"", ""),
        &[("rules/log.md", TITLES)],
    );
    assert_eq!(definitions(&corpus), []);
}

const TITLE_ENTRIES: &str = "---
id: rule-log
type: rule
title: Log
---
# Log

**Records are kept for seven years.**
*RFC-1 · accepted*

Body of the first decision.

**Retention rules** (who may delete what)
*RFC-2 · accepted*

Body of the second decision.

*RFC-3 · accepted*
Third text.
";

/// 0.1.4 FR-012: an entry defined under a title starts at its paragraph (the title belongs to
/// it) and the previous entry ends at the start of that paragraph, not at the key.
#[test]
fn title_line_entry_ranges() {
    let corpus = corpus_with(
        &rfc("\"emphasis-line\"", "entries = true\n"),
        &[("rules/log.md", TITLE_ENTRIES)],
    );
    let parsed = corpus.parse();
    let doc = &parsed.documents[0];
    let src = plumb_core::normalize(TITLE_ENTRIES);
    let mut got: Vec<(&str, &str, u32)> = doc
        .entries
        .iter()
        .map(|e| (e.key.as_str(), &src[e.range.clone()], e.line))
        .collect();
    got.sort_by_key(|g| g.2);
    assert_eq!(
        got,
        [
            (
                "RFC-1",
                "**Records are kept for seven years.**\n*RFC-1 · accepted*\n\nBody of the first decision.\n\n",
                9
            ),
            (
                "RFC-2",
                "**Retention rules** (who may delete what)\n*RFC-2 · accepted*\n\nBody of the second decision.\n\n",
                14
            ),
            ("RFC-3", "*RFC-3 · accepted*\nThird text.\n", 18),
        ]
    );
    assert_eq!(findings(&corpus), []);
}

/// 0.1.4 review round 3: under the title-line rule the key must start on the second physical
/// line. Second-line emphasis that opens with a hard break or with content rendering as
/// whitespace or nothing, then a line ending, puts the key on line 3: a citation. Rule 1 keeps
/// 0.1.3's behaviour (`RFC-98`, `RFC-99` define).
const LINE_THREE: &str = "---
id: rule-log
type: rule
title: Log
---
# Log

**T**
*\\
RFC-89*

**T**
*&#32;
RFC-92*

**T**
*&nbsp;
RFC-93*

**T**
*&#32;  
RFC-94*

**T**
***\\
RFC-95***

**T**
*[](
/u)RFC-96*

**T**
*RFC-97 · on the second line*

*&#32;
RFC-98 · x*

*\\
RFC-99 · x*
";

#[test]
fn title_line_key_starts_on_the_second_line() {
    let e = DefiningForm::EmphasisLine;
    for (name, text) in [
        ("lf", LINE_THREE.to_string()),
        ("crlf", LINE_THREE.replace('\n', "\r\n")),
    ] {
        let corpus = corpus_with(&rfc("\"emphasis-line\"", ""), &[("rules/log.md", &text)]);
        let got: Vec<(String, u32)> = definitions(&corpus)
            .into_iter()
            .map(|d| {
                assert_eq!(d.3, e);
                (d.1, d.2)
            })
            .collect();
        let want: Vec<(String, u32)> = [("RFC-97", 33), ("RFC-98", 36), ("RFC-99", 39)]
            .into_iter()
            .map(|(k, l)| (k.to_string(), l))
            .collect();
        assert_eq!(got, want, "{name}");
        let undefined: Vec<(String, u32)> = findings(&corpus)
            .into_iter()
            .map(|(r, l, v)| {
                assert_eq!(r, "citation.undefined");
                (v, l)
            })
            .collect();
        let want: Vec<(String, u32)> = [
            ("RFC-89", 10),
            ("RFC-92", 14),
            ("RFC-93", 18),
            ("RFC-94", 22),
            ("RFC-95", 26),
            ("RFC-96", 30),
        ]
        .into_iter()
        .map(|(k, l)| (k.to_string(), l))
        .collect();
        assert_eq!(undefined, want, "{name}");
    }
}
