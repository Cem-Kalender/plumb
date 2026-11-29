//! 006 T027 (US2; FR-010–FR-014; contracts/syntax.md "Path mentions"): path mentions in the core.
//! Every expectation is written by hand from the corpus text below: resolution order (the
//! mentioning file's directory, then the corpus root; a leading `/` the root only), byte-exact
//! matching, fragments, the linked/marked/self rules of 003, the inbound scan (impact, post-edit)
//! and the places that never produce a path mention (frontmatter, code blocks, plumb's managed
//! block, autolinks, raw HTML).

use std::collections::{BTreeMap, BTreeSet};

use plumb_core::Corpus;
use plumb_core::mentions::{
    Mention, MentionKind, MentionStatus, all, inbound_positions, post_edit, resolve_path,
    unlinked_in, unlinked_of,
};
use plumb_core::model::{Address, RelPath};
use plumb_core::schema::parse_schema;

const SCHEMA: &str = r#"schema_version = 1

[corpus]
include = ["**/*.md"]
exclude = ["drafts/**"]

[doc_types.note]
description = "A note."
id_prefix = "note"
dir = "."
[doc_types.note.fields.title]
description = "Title."
required = true
kind = "string"

[ref_types.requires]
description = "Hard."
class = "hard"

[ref_types.see-also]
description = "Soft."
class = "soft"
"#;

fn doc(id: &str, extra: &str, body: &str) -> String {
    format!("---\nid: {id}\ntype: note\ntitle: T\n{extra}---\n# T\n\n{body}")
}

fn corpus(files: &[(&str, String)]) -> Corpus {
    let mut c = Corpus::new(parse_schema(SCHEMA).unwrap());
    for (p, t) in files {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    c
}

/// (path, line, column, source, target, text, status) of every path mention.
type Row = (String, u32, u32, String, String, String, MentionStatus);

fn rows(ms: &[Mention]) -> Vec<Row> {
    ms.iter()
        .filter(|m| m.kind == MentionKind::Path)
        .map(|m| {
            (
                m.path.to_string(),
                m.line,
                m.column,
                m.source.to_string(),
                m.target.to_string(),
                m.text.clone(),
                m.status,
            )
        })
        .collect()
}

fn row(p: &str, l: u32, c: u32, s: &str, t: &str, text: &str, st: MentionStatus) -> Row {
    (p.into(), l, c, s.into(), t.into(), text.into(), st)
}

fn paths(c: &Corpus) -> Vec<Row> {
    rows(&all(c, &c.parse()).0)
}

use MentionStatus::{Linked, Marked, Unlinked};

#[test]
fn resolver_order_and_rules() {
    let index: BTreeMap<&str, usize> = [
        ("docs/x.md", 1),
        ("x.md", 2),
        ("docs/sub/y.md", 3),
        ("my file.md", 4),
        ("a.b/c.md", 5),
    ]
    .into_iter()
    .collect();
    let r = |from: &str, c: &str| resolve_path(&index, from, c);
    // (1) relative to the mentioning file's directory wins over (2) the corpus root.
    assert_eq!(r("docs/a.md", "x.md"), Some(1));
    assert_eq!(r("other/a.md", "x.md"), Some(2));
    assert_eq!(r("a.md", "x.md"), Some(2));
    // A leading `/`: the root only.
    assert_eq!(r("docs/a.md", "/x.md"), Some(2));
    assert_eq!(r("docs/a.md", "/sub/y.md"), None);
    assert_eq!(r("docs/a.md", "sub/y.md"), Some(3));
    // `.` and `..` normalized; leaving the root resolves to nothing (no second chance).
    assert_eq!(r("docs/sub/y.md", "../x.md"), Some(1));
    assert_eq!(r("docs/sub/y.md", "./../../x.md"), Some(2));
    assert_eq!(r("docs/a.md", "../../x.md"), None);
    assert_eq!(r("a.md", "../x.md"), None);
    assert_eq!(r("a.md", "/../x.md"), None);
    // Byte-exact: no case folding, no percent-decoding.
    assert_eq!(r("a.md", "Docs/X.md"), None);
    assert_eq!(r("a.md", "my%20file.md"), None);
    // Not candidates.
    for c in [
        "my file.md",
        "docs/x.md:12",
        "docs/*.md",
        "docs/",
        "docs\\x.md",
        "see docs/x.md",
        "https://example.com/x.md",
        "x.md?raw",
        "docs/[x].md",
        "docs//x.md",
        // A last segment of `.` or `..` is no file name, even where it would normalize to one.
        "docs/x.md/.",
        "docs/x.md/..",
        "docs/x.md/sub/..",
        "/x.md/.",
        "x.md/./.",
        "//docs/x.md",
        "docs",
        "a.b/c",
        "",
        "/",
    ] {
        assert_eq!(r("a.md", c), None, "{c:?}");
    }
    // A `.` in a directory name is fine; only the last segment needs one.
    assert_eq!(r("a.md", "a.b/c.md"), Some(5));
}

/// Spec US2 scenarios 1–6 on one corpus.
#[test]
fn path_mentions_in_a_corpus() {
    let c = corpus(&[
        (
            "CLAUDE.md",
            doc(
                "note-claude",
                "",
                "## Layout\n<!-- plumb:anchor layout -->\n\n- `docs/decisions.md`\n- `CLAUDE.md` is this file.\n- `docs/decisions.md:12`, `docs/*.md`, `docs/`, `Docs/Decisions.md`, `../x.md`\n- `<!-- plumb:requires note-other -->` stays code.\n",
            ),
        ),
        (
            "docs/decisions.md",
            doc(
                "note-decisions",
                "",
                "## Log\n<!-- plumb:anchor adr-log -->\n\nText.\n",
            ),
        ),
        (
            "docs/overview.md",
            doc(
                "note-overview",
                "",
                "- `decisions.md` next to me.\n- `other.md` from the root.\n- `missing.md` nowhere.\n",
            ),
        ),
        (
            "other.md",
            doc(
                "note-other",
                "refs:\n  see-also:\n    - note-decisions\n",
                "Read [the log](docs/decisions.md#adr-log) and [the top](docs/decisions.md#top).\n\n- `docs/overview.md`<!-- plumb:mention note-overview -->\n",
            ),
        ),
    ]);
    assert_eq!(
        paths(&c),
        [
            // Scenario 1: mentioning item the enclosing section, column of the content.
            row(
                "CLAUDE.md",
                11,
                4,
                "note-claude#layout",
                "note-decisions",
                "docs/decisions.md",
                Unlinked
            ),
            // Scenario 3: relative to `docs/` first, then the root.
            row(
                "docs/overview.md",
                8,
                4,
                "note-overview",
                "note-decisions",
                "decisions.md",
                Unlinked
            ),
            row(
                "docs/overview.md",
                9,
                4,
                "note-overview",
                "note-other",
                "other.md",
                Unlinked
            ),
            // Scenario 2: an anchor fragment names the section, another fragment the file;
            // scenario 6: a declared reference links both (the text stays without fragment).
            row(
                "other.md",
                11,
                16,
                "note-other",
                "note-decisions#adr-log",
                "docs/decisions.md",
                Linked
            ),
            row(
                "other.md",
                11,
                57,
                "note-other",
                "note-decisions",
                "docs/decisions.md",
                Linked
            ),
            // A code-span-only list item: the inline mention marker of the item applies.
            row(
                "other.md",
                13,
                4,
                "note-other",
                "note-overview",
                "docs/overview.md",
                Marked
            ),
        ]
    );
    // Scenario 5: a `plumb:` comment in a code span is content, not a marker or reference.
    let parsed = c.parse();
    assert!(parsed.documents.iter().all(|d| d.findings.is_empty()));
    let claude = Address::parse("note-claude").unwrap();
    let edges = parsed
        .graph
        .node(&claude)
        .map(|n| {
            parsed
                .graph
                .outgoing(n)
                .iter()
                .filter(|(_, k)| matches!(k, plumb_core::graph::EdgeKind::Ref { .. }))
                .count()
        })
        .unwrap();
    assert_eq!(edges, 0, "a code span or link declares nothing");

    // The inbound scan (impact, post-edit) finds exactly the full scan's path mentions of a
    // target; the requirements list is the item's own unlinked mentions.
    let target = BTreeSet::from([Address::parse("note-decisions").unwrap()]);
    let want: Vec<_> = all(&c, &parsed)
        .0
        .into_iter()
        .filter(|m| target.contains(&m.target))
        .map(|m| (m.path, m.line, m.column, m.target))
        .collect();
    assert_eq!(want.len(), 3);
    assert_eq!(inbound_positions(&c, &parsed, &target), want);
    let unlinked: Vec<_> = unlinked_of(&c, &parsed, &target)
        .iter()
        .map(|m| (m.path.to_string(), m.line))
        .collect();
    assert_eq!(
        unlinked,
        [
            ("CLAUDE.md".to_string(), 11),
            ("docs/overview.md".into(), 8)
        ]
    );
    assert_eq!(
        rows(&unlinked_in(
            &c,
            &parsed,
            &Address::parse("note-overview").unwrap()
        ))
        .len(),
        2
    );
    let (outbound, inbound) = post_edit(
        &c,
        &parsed,
        &RelPath::new("docs/decisions.md").unwrap(),
        &target,
    );
    assert!(outbound.is_empty());
    assert_eq!(inbound.len(), 2);
}

/// (Excluded files are not loaded into a `Corpus` at all; the CLI fixture `path-mentions`
/// covers them.) FR-012: a target without a usable, unambiguous ID yields nothing; FR-004: a self mention is
/// not reported; frontmatter, code blocks, autolinks, raw HTML and plumb's managed block are no
/// sources; CRLF files report the same positions.
#[test]
fn what_is_no_path_mention() {
    let block = "<!-- >>> plumb (generated by plumb plugin; edit plumb.toml, not this block) >>> -->\nRead `a.md` and [b](b.md).\n<!-- <<< plumb <<< -->\n";
    let body = format!(
        "This is `me.md` and [me](./me.md).\n\n```\n`a.md`\n```\n\n    `a.md`\n\n<https://example.com/a.md> and <a href=\"a.md\">x</a>.\n\nAmbiguous `dup1.md` and `dup2.md`, no ID `noid.md`.\n\n{block}"
    );
    let c = corpus(&[
        ("me.md", doc("note-me", "summary: see `a.md`\n", &body)),
        ("a.md", doc("note-a", "", "")),
        ("b.md", doc("note-b", "", "")),
        ("dup1.md", doc("note-dup", "", "")),
        ("dup2.md", doc("note-dup", "", "")),
        ("noid.md", "# No frontmatter\n".to_string()),
    ]);
    assert_eq!(paths(&c), Vec::<Row>::new());

    // CRLF: same lines and columns as LF.
    let lf = doc(
        "note-me",
        "",
        "## S\n<!-- plumb:anchor s -->\n\nSee `a.md` and [b](b.md).\n",
    );
    let crlf = lf.replace('\n', "\r\n");
    for text in [lf, crlf] {
        let c = corpus(&[
            ("me.md", text),
            ("a.md", doc("note-a", "", "")),
            ("b.md", doc("note-b", "", "")),
        ]);
        assert_eq!(
            paths(&c),
            [
                row("me.md", 11, 6, "note-me#s", "note-a", "a.md", Unlinked),
                row("me.md", 11, 20, "note-me#s", "note-b", "b.md", Unlinked),
            ]
        );
    }
}

/// Review fix (FR-011): the last segment is the file name, so `.`/`..` there never resolve; the
/// inbound scan (impact, post-edit), which prefilters on the raw last segment, agrees with the
/// full scan on every form, including `.`/`..` in directory steps.
#[test]
fn dot_segments_and_the_inbound_scan() {
    let c = corpus(&[
        (
            "rules/x.md",
            doc(
                "note-x",
                "",
                "- `docs/decisions.md/.` no\n- `docs/decisions.md/x/..` no\n- [no](../docs/decisions.md/.)\n- `docs/sub/../decisions.md` yes\n- `./docs/./decisions.md` yes\n- [yes](../docs/decisions.md)\n",
            ),
        ),
        ("docs/decisions.md", doc("note-decisions", "", "")),
    ]);
    assert_eq!(
        paths(&c),
        [
            row(
                "rules/x.md",
                11,
                4,
                "note-x",
                "note-decisions",
                "docs/sub/../decisions.md",
                Unlinked
            ),
            row(
                "rules/x.md",
                12,
                4,
                "note-x",
                "note-decisions",
                "./docs/./decisions.md",
                Unlinked
            ),
            row(
                "rules/x.md",
                13,
                9,
                "note-x",
                "note-decisions",
                "../docs/decisions.md",
                Unlinked
            ),
        ]
    );
    let parsed = c.parse();
    let target = BTreeSet::from([Address::parse("note-decisions").unwrap()]);
    let full: Vec<_> = all(&c, &parsed)
        .0
        .into_iter()
        .filter(|m| target.contains(&m.target))
        .map(|m| (m.path, m.line, m.column, m.target))
        .collect();
    assert_eq!(full.len(), 3);
    assert_eq!(inbound_positions(&c, &parsed, &target), full);
    assert_eq!(unlinked_of(&c, &parsed, &target).len(), 3);
}
