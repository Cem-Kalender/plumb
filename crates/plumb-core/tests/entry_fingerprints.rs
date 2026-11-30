//! Entry fingerprints depend only on the tokens of the entry's own range (006 FR-050, 007
//! FR-012, SC-005), whatever the layout around it. The canonical token stream is not ordered by
//! offset inside tables and lists (an end token carries its element's start), so a range that
//! starts or ends inside one must not pick up tokens of the rows or items around it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use plumb_core::Corpus;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(rel)
}

/// The fingerprint of every entry of the one document at `path` in a corpus of that file alone.
fn entry_fps(schema: &str, path: &str, text: &str) -> BTreeMap<String, String> {
    let mut c = Corpus::new(parse_schema(schema).expect("schema"));
    c.insert_file(RelPath::new(path).unwrap(), text);
    let parsed = c.parse();
    let doc = &parsed.documents[0];
    assert!(!doc.entries.is_empty(), "no entries in {path}");
    doc.entries
        .iter()
        .map(|e| (e.key.clone(), e.fingerprint.clone()))
        .collect()
}

/// The keys whose fingerprint differs between `a` and `b` (both with the same keys).
fn changed(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> Vec<String> {
    assert_eq!(
        a.keys().collect::<Vec<_>>(),
        b.keys().collect::<Vec<_>>(),
        "same entries"
    );
    a.iter()
        .filter(|(k, v)| b[*k] != **v)
        .map(|(k, _)| k.clone())
        .collect()
}

/// 007 review: the billing register of `register-precision` with `rfc` defined by table rows
/// and emphasized lines; after `RFC-8`'s text, `padding` paragraphs and a table whose row defines
/// `RFC-50`. `RFC-8`'s entry ends at that row, so editing the row's text changes only `RFC-50`.
#[test]
fn emphasis_line_entry_ending_at_a_table_row() {
    let schema = fs::read_to_string(fixture("register-precision/plumb.toml"))
        .unwrap()
        .replace(
            "forms = [\"emphasis-line\"]\nentries = true",
            "forms = [\"table-row\", \"emphasis-line\"]\nentries = true",
        );
    assert!(schema.contains("forms = [\"table-row\", \"emphasis-line\"]"));
    let register = fs::read_to_string(fixture(
        "register-precision/services/billing/docs/decisions.md",
    ))
    .unwrap();
    let anchor = "Credit notes reference the original invoice.\n";
    assert!(register.contains(anchor));
    for padding in 0..=8 {
        let mut insert = String::from(anchor);
        for i in 1..=padding {
            insert.push_str(&format!("\nNote {i}.\n"));
        }
        insert.push_str("\n| Key | Rule |\n|---|---|\n| RFC-50 | Credits expire. |\n");
        let before = register.replacen(anchor, &insert, 1);
        let after = before.replacen("Credits expire.", "Credits expire yearly.", 1);
        let path = "services/billing/docs/decisions.md";
        let (a, b) = (
            entry_fps(&schema, path, &before),
            entry_fps(&schema, path, &after),
        );
        assert!(a.contains_key("RFC-50") && a.contains_key("RFC-8"));
        assert_eq!(changed(&a, &b), ["RFC-50"], "padding {padding}");
    }
}

/// 006 table-row and list-item entries: in a register with `rows` table rows (and as many list
/// items) after `padding` paragraphs, editing one row or item changes only its own entry.
#[test]
fn table_row_and_list_item_entries_change_alone() {
    let schema = format!(
        "{}\n[doc_types.register]\ndescription = \"A register.\"\nid_prefix = \"register\"\ndir = \"docs\"\n[doc_types.register.fields.title]\ndescription = \"Title.\"\nrequired = true\nkind = \"string\"\n\n[numberings.adr]\ndescription = \"Decisions.\"\npattern = \"ADR-[1-9][0-9]*\"\nregisters = [\"register-log\"]\nentries = true\n\n[numberings.chk]\ndescription = \"Checks.\"\npattern = \"CHK-[1-9][0-9]*\"\nregisters = [\"register-log\"]\nentries = true\n",
        fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/schema/plumb.toml")
        )
        .unwrap()
    );
    let path = "docs/log.md";
    for padding in 0..=4 {
        for rows in 1..=9 {
            let mut text = String::from(
                "---\nid: register-log\ntype: register\ntitle: Log\n---\n# Log\n\n## Decisions\n\n",
            );
            for i in 1..=padding {
                text.push_str(&format!("Note {i}.\n\n"));
            }
            text.push_str("| Key | Decision |\n|---|---|\n");
            for r in 1..=rows {
                text.push_str(&format!("| ADR-{r} | Decision {r} text. |\n"));
            }
            text.push_str("\nAfter the table.\n\n");
            for r in 1..=rows {
                text.push_str(&format!("- CHK-{r} check {r} text.\n"));
            }
            text.push_str("\nAfter the list.\n");
            let base = entry_fps(&schema, path, &text);
            for r in 1..=rows {
                for (key, from, to) in [
                    (
                        format!("ADR-{r}"),
                        format!("Decision {r} text."),
                        format!("Decision {r} edited."),
                    ),
                    (
                        format!("CHK-{r}"),
                        format!("check {r} text."),
                        format!("check {r} edited."),
                    ),
                ] {
                    let edited = text.replacen(&from, &to, 1);
                    assert_ne!(edited, text);
                    assert_eq!(
                        changed(&base, &entry_fps(&schema, path, &edited)),
                        std::slice::from_ref(&key),
                        "padding {padding}, rows {rows}, {key}"
                    );
                }
            }
        }
    }
}

/// 0.1.4 (FR-010 (b) rule 2, FR-012): in `register-precision-titles`, every emphasis-line entry
/// under a bold title line owns its title: editing a title line, the text after a title, or an
/// entry's body changes exactly that entry's fingerprint (never the previous entry's).
#[test]
fn title_line_entries_change_alone() {
    let schema = fs::read_to_string(fixture("register-precision-titles/plumb.toml")).unwrap();
    let path = "docs/decisions.md";
    let register =
        fs::read_to_string(fixture("register-precision-titles/docs/decisions.md")).unwrap();
    let base = entry_fps(&schema, path, &register);
    assert_eq!(
        base.keys().collect::<Vec<_>>(),
        ["RFC-1", "RFC-2", "RFC-3", "RFC-4", "RFC-7", "RFC-8"]
    );
    for (key, from, to) in [
        (
            "RFC-1",
            "**Invoices are numbered without gaps.**",
            "**Invoices are numbered.**",
        ),
        ("RFC-1", "previous one.", "previous one, always."),
        ("RFC-2", "**Retention rules**", "**Deletion rules**"),
        ("RFC-2", "(who may delete what)", "(who deletes what)"),
        (
            "RFC-3",
            "**Exports run monthly.**",
            "**Exports run weekly.**",
        ),
        (
            "RFC-4",
            "***Refunds need a reason.***",
            "***Refunds need a code.***",
        ),
        ("RFC-4", "Plain first line.", "Plain first line, edited."),
        ("RFC-8", "**Credit notes**", "**Credit memos**"),
    ] {
        let edited = register.replacen(from, to, 1);
        assert_ne!(edited, register, "{from}");
        assert_eq!(
            changed(&base, &entry_fps(&schema, path, &edited)),
            [key],
            "{from}"
        );
    }
}
