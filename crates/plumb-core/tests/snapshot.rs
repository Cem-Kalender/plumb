//! `plumb.snapshot` (002 T033; FR-014, FR-015, FR-055; contracts/files.md). Expected snapshot
//! bytes are written by hand: inline below for snapshot-basic and snapshot-file-target, and in
//! `tests/fixtures/invoicing/plumb.snapshot` (each entry's heading-to-section-end lines copied
//! from the source files, fingerprints from the committed lock).

mod snapshot_common;

use plumb_core::edit::rename_id;
use plumb_core::lockfile;
use plumb_core::model::Address;
use plumb_core::snapshot::{Index, read, render, render_corpus};
use snapshot_common::{corpus, files, fixture_dir, load};

const BASIC: &str = "plumb-snapshot 1
@ rule-late-interest#rate 999c83c85581c7833157c72429cfea21
| ## Rate
| <!-- plumb:anchor rate -->
|
| Overdue amounts bear interest at 8% per year.
| Interest is calculated daily.
|
";

fn written(c: &plumb_core::Corpus) -> String {
    render_corpus(c, &c.parse())
}

#[test]
fn snapshot_basic_bytes() {
    let c = load("snapshot-basic", None);
    assert_eq!(written(&c), BASIC);
    assert_eq!(
        c.snapshot.as_deref(),
        Some(BASIC),
        "the fixture holds the same bytes"
    );
}

/// A file-level hard target holds the whole normalized file, frontmatter included.
#[test]
fn file_target_holds_the_whole_file() {
    let c = load("snapshot-file-target", None);
    let want = "plumb-snapshot 1
@ rule-late-interest 0f5ea900c9e21c8040868a72ce63a07e
| ---
| id: rule-late-interest
| type: rule
| title: Charge interest on late payments
| ---
| # Late-payment interest
|
| ## Rate
| <!-- plumb:anchor rate -->
|
| Overdue amounts bear interest at 8% per year.
| Interest is calculated daily.
|
| ## Waivers
| <!-- plumb:anchor waivers -->
|
| The finance lead may waive interest below 25 EUR.
";
    assert_eq!(written(&c), want);
}

/// The invoicing fixture after lock: header, 16 entries (every `requires` target; `uses-term`
/// is soft) sorted by address, `| ` lines, `|` for empty lines.
#[test]
fn invoicing_bytes() {
    let dir = fixture_dir("invoicing");
    let c = corpus(&files(&dir, None));
    let want = std::fs::read_to_string(dir.join("plumb.snapshot")).unwrap();
    assert_eq!(written(&c), want);
    let headers: Vec<&str> = want.lines().filter(|l| l.starts_with("@ ")).collect();
    assert_eq!(headers.len(), 16);
    assert_eq!(
        headers[0],
        "@ reg-late-payment-act#article-3 9753b001e7cd4f43b5eeb15bf410f24f"
    );
    assert_eq!(
        headers[15],
        "@ rule-retention#storage af8f8a2f7d608eaa9ed65bebff4c2fba"
    );
    let mut sorted = headers.clone();
    sorted.sort();
    assert_eq!(headers, sorted);
    assert!(want.starts_with("plumb-snapshot 1\n@ reg-late-payment-act#article-3 "));
    assert!(want.contains("\n| ## Rate\n| <!-- plumb:anchor rate -->\n"));
}

/// Regeneration is byte-identical, also when the files are added in another order and with
/// CRLF line endings and a BOM (normalized before parsing).
#[test]
fn byte_identical_regeneration() {
    let dir = fixture_dir("invoicing");
    let fs = files(&dir, None);
    let a = written(&corpus(&fs));
    assert_eq!(a, written(&corpus(&fs)));
    let crlf: std::collections::BTreeMap<String, String> = fs
        .iter()
        .map(|(p, t)| {
            let t = if p.ends_with(".md") {
                format!("\u{feff}{}", t.replace('\n', "\r\n"))
            } else {
                t.clone()
            };
            (p.clone(), t)
        })
        .collect();
    assert_eq!(a, written(&corpus(&crlf)));
}

#[test]
fn read_round_trips() {
    let s = read(BASIC).unwrap();
    assert_eq!(s.entries.len(), 1);
    let e = &s.entries[&Address::parse("rule-late-interest#rate").unwrap()];
    assert_eq!(e.fp, "999c83c85581c7833157c72429cfea21");
    assert_eq!(
        e.text,
        "## Rate\n<!-- plumb:anchor rate -->\n\nOverdue amounts bear interest at 8% per year.\nInterest is calculated daily.\n\n"
    );
    assert_eq!(render(&s), BASIC);
    // Lines that look like entry headers or are empty survive inside text.
    let tricky = "plumb-snapshot 1\n@ a#b 0123456789abcdef0123456789abcdef\n| @ c d\n|\n| |\n@ c 0123456789abcdef0123456789abcdef\n";
    let s = read(tricky).unwrap();
    assert_eq!(
        s.entries[&Address::parse("a#b").unwrap()].text,
        "@ c d\n\n|\n"
    );
    assert_eq!(s.entries[&Address::parse("c").unwrap()].text, "");
    assert_eq!(render(&s), tricky);
}

fn errors(text: &str) -> Vec<(u32, String)> {
    match Index::new(text) {
        Ok(_) => vec![],
        Err(es) => es.into_iter().map(|e| (e.line, e.message)).collect(),
    }
}

#[test]
fn malformed_snapshots() {
    let dir = fixture_dir("snapshot-malformed/snapshots");
    let no_prefix = std::fs::read_to_string(dir.join("no-prefix.snapshot")).unwrap();
    assert_eq!(
        errors(&no_prefix),
        [(
            6,
            "a line must start with `@ ` or `| ` (an empty text line is `|`)".to_string()
        )]
    );
    let duplicate = std::fs::read_to_string(dir.join("duplicate.snapshot")).unwrap();
    assert_eq!(
        errors(&duplicate),
        [(
            9,
            "duplicate entry for `rule-late-interest#rate`".to_string()
        )]
    );
    let bad_header = "plumb-snapshot 2\n";
    assert_eq!(
        errors(bad_header),
        [(1, "the first line must be `plumb-snapshot 1`".to_string())]
    );
    assert_eq!(
        errors(""),
        [(1, "the first line must be `plumb-snapshot 1`".to_string())]
    );
    let bad_fp = "plumb-snapshot 1\n@ a#b 0123\n| x\n";
    assert_eq!(
        errors(bad_fp),
        [(
            2,
            "an entry header must be `@ <address> <32-hex fp>`".to_string()
        )]
    );
    let outside = "plumb-snapshot 1\n| x\n";
    assert_eq!(
        errors(outside),
        [(2, "a text line outside an entry".to_string())]
    );
}

/// `lock --check` regenerates the snapshot and compares bytes (FR-015).
#[test]
fn lock_check_compares_the_snapshot() {
    let mut c = load("snapshot-basic", None);
    let r = lockfile::check(&c).result;
    assert_eq!((r.check, r.snapshot_check), (Some("match"), Some("match")));
    // Edited by hand: 8% → 9%.
    c.snapshot = Some(BASIC.replace("8%", "9%"));
    let r = lockfile::check(&c).result;
    assert_eq!(
        (r.check, r.snapshot_check),
        (Some("match"), Some("mismatch"))
    );
    // Missing.
    c.snapshot = None;
    let r = lockfile::check(&c).result;
    assert_eq!(r.snapshot_check, Some("mismatch"));
}

/// `lock` returns the snapshot with the lock, and also writes over a malformed one.
#[test]
fn lock_writes_the_snapshot_and_ignores_a_malformed_one() {
    let mut c = load("snapshot-basic", None);
    c.snapshot = Some("not a snapshot\n".into());
    let run = lockfile::lock(&c);
    assert!(run.result.written && run.result.snapshot_written);
    assert!(run.errors.is_empty(), "{:?}", run.errors);
    assert_eq!(run.snapshot.as_deref(), Some(BASIC));
}

fn renamed(c: &plumb_core::Corpus, old: &str, new: &str) -> String {
    let e = rename_id(c, old, new);
    assert!(e.result.refused.is_none() && e.errors.is_empty(), "{e:?}");
    assert!(
        e.result
            .edits
            .iter()
            .any(|x| x.path.as_str() == "plumb.snapshot")
    );
    e.plan.snapshot.expect("the snapshot is rewritten")
}

/// `rename-id` re-keys entries (FR-055). An entry whose node is unchanged since the lock takes
/// the renamed text, exactly what `plumb lock` would write after the rename.
#[test]
fn rename_id_rekeys_entries() {
    let c = load("snapshot-basic", None);
    let want = "plumb-snapshot 1
@ rule-late-interest#interest-rate 999c83c85581c7833157c72429cfea21
| ## Rate
| <!-- plumb:anchor interest-rate -->
|
| Overdue amounts bear interest at 8% per year.
| Interest is calculated daily.
|
";
    assert_eq!(
        renamed(
            &c,
            "rule-late-interest#rate",
            "rule-late-interest#interest-rate"
        ),
        want
    );
    let want = "plumb-snapshot 1
@ rule-interest#rate 999c83c85581c7833157c72429cfea21
| ## Rate
| <!-- plumb:anchor rate -->
|
| Overdue amounts bear interest at 8% per year.
| Interest is calculated daily.
|
";
    assert_eq!(renamed(&c, "rule-late-interest", "rule-interest"), want);
}

/// An entry whose text changed since the lock keeps its old text and fingerprint under the
/// new address.
#[test]
fn rename_id_keeps_old_text_of_changed_entries() {
    let c = load("snapshot-basic", Some("rate-10"));
    let got = renamed(
        &c,
        "rule-late-interest#rate",
        "rule-late-interest#interest-rate",
    );
    assert_eq!(
        got,
        BASIC.replace(
            "@ rule-late-interest#rate ",
            "@ rule-late-interest#interest-rate "
        )
    );
}
