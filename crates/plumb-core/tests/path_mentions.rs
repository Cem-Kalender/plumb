//! 006 T027 (US2; FR-010–FR-014; contracts/syntax.md "Path mentions"): path mentions in the core.
//! Updated by 008 US1 (research R6): percent-decoding (C1), `./`/`../` paths read from the
//! file's directory only (C2), every containing path root a reading (C6).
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
    let r = |from: &str, c: &str| resolve_path(&index, &[], from, c);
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
    // Byte-exact: no case folding. 008 FR-001 (C1): percent-escapes are decoded.
    assert_eq!(r("a.md", "Docs/X.md"), None);
    assert_eq!(r("a.md", "my%20file.md"), Some(4));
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
                "- `docs/decisions.md/.` no\n- `docs/decisions.md/x/..` no\n- [no](../docs/decisions.md/.)\n- `docs/sub/../decisions.md` yes\n- `./docs/./decisions.md` no (008: `./` reads `rules/` only)\n- [yes](../docs/decisions.md)\n",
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
    assert_eq!(full.len(), 2);
    assert_eq!(inbound_positions(&c, &parsed, &target), full);
    assert_eq!(unlinked_of(&c, &parsed, &target).len(), 2);
}

// ---- 007 T024 (US3; FR-020, FR-021; contracts/syntax.md "Path resolution") ----

fn roots(dirs: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = dirs.iter().map(|d| d.to_string()).collect();
    // data-model.md `MentionIndex.path_roots`: sorted by descending length.
    v.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    v
}

/// Every row of contracts/syntax.md "Path resolution", with the contract's example corpus plus
/// files for the nested-root, own-directory and whole-segment rows.
#[test]
fn resolver_with_path_roots() {
    let index: BTreeMap<&str, usize> = [
        ("docs/decisions.md", 1),
        ("docs/policies.md", 2),
        ("services/billing/docs/decisions.md", 3),
        ("services/docs/decisions.md", 4),
        ("services/billing/CLAUDE.md", 5),
        ("CLAUDE.md", 6),
        ("services/billingx/docs/notes.md", 7),
        ("services/billing/notes.md", 8),
        ("services/shared.md", 9),
    ]
    .into_iter()
    .collect();
    let billing = roots(&["services/billing"]);
    let r = |rs: &[String], from: &str, c: &str| resolve_path(&index, rs, from, c);
    let guide = "services/billing/docs/guide/invoicing.md";
    // The contract's example table.
    assert_eq!(r(&billing, guide, "docs/decisions.md"), Some(3)); // step 2
    assert_eq!(r(&billing, guide, "../decisions.md"), Some(3)); // step 1
    assert_eq!(r(&billing, guide, "docs/policies.md"), Some(2)); // step 3
    assert_eq!(r(&billing, guide, "/docs/decisions.md"), Some(1)); // root only
    assert_eq!(r(&billing, guide, "../../../../docs/decisions.md"), Some(1)); // step 1
    // Without the root, step 2 does not exist: the corpus root's file.
    assert_eq!(r(&[], guide, "docs/decisions.md"), Some(1));
    // Step order: step 1 wins over step 2.
    assert_eq!(
        r(&billing, "services/billing/docs/x.md", "decisions.md"),
        Some(3)
    );
    // 008 FR-001 (C2): a `..`-leading path reads only the file's directory (no root reading).
    assert_eq!(r(&billing, guide, "../shared.md"), None);
    assert_eq!(
        r(&billing, "services/billing/docs/x.md", "../../shared.md"),
        Some(9)
    ); // step 1
    assert_eq!(
        r(&billing, "services/billing/docs/guide/x.md", "../shared.md"),
        None
    );
    assert_eq!(
        r(
            &billing,
            "services/billing/docs/guide/x.md",
            "../../docs/policies.md"
        ),
        None // the file's directory only: services/billing/docs/policies.md
    );
    assert_eq!(
        r(
            &billing,
            "services/billing/docs/guide/x.md",
            "../../../../x/CLAUDE.md"
        ),
        None
    );
    // Nested roots (008 FR-001, C6): every containing root is a reading, nearest first.
    let nested = roots(&["services", "services/billing"]);
    assert_eq!(r(&nested, guide, "docs/decisions.md"), Some(3));
    assert_eq!(
        r(&roots(&["services"]), guide, "docs/decisions.md"),
        Some(4)
    );
    // `billing/notes.md` exists below `services`: the outer root's reading names it.
    assert_eq!(r(&nested, guide, "billing/notes.md"), Some(8));
    assert_eq!(r(&roots(&["services"]), guide, "billing/notes.md"), Some(8));
    // A file directly in the inner root's directory: the inner root is the directory's own
    // reading, the outer root still a reading.
    assert_eq!(
        r(&nested, "services/billing/CLAUDE.md", "shared.md"),
        Some(9)
    );
    assert_eq!(
        r(
            &roots(&["services"]),
            "services/billing/CLAUDE.md",
            "shared.md"
        ),
        Some(9)
    );
    // A deeper file reads the inner root, then the outer one.
    assert_eq!(
        r(&nested, "services/billing/docs/x.md", "shared.md"),
        Some(9)
    );
    assert_eq!(
        r(&nested, "services/billing/docs/x.md", "notes.md"),
        Some(8)
    );
    // A root equal to the file's own directory: step 1 already looked there; step 3 follows.
    assert_eq!(
        r(&billing, "services/billing/README.md", "CLAUDE.md"),
        Some(5)
    );
    assert_eq!(
        r(&billing, "services/billing/README.md", "docs/policies.md"),
        Some(2)
    );
    // A root that is a prefix of the directory but not a whole segment does not contain it.
    assert_eq!(
        r(&billing, "services/billingx/docs/a.md", "docs/decisions.md"),
        Some(1)
    );
    assert_eq!(
        r(&roots(&["services/bill"]), guide, "docs/decisions.md"),
        Some(1)
    );
    // A file outside every root: 006's order.
    assert_eq!(r(&billing, "docs/a.md", "CLAUDE.md"), Some(6));
    // A root file itself (directory `services/billing` is the root): `CLAUDE.md` in step 1.
    assert_eq!(
        r(&billing, "services/billing/CLAUDE.md", "CLAUDE.md"),
        Some(5)
    );
    // Not a candidate stays not a candidate.
    assert_eq!(r(&billing, guide, "docs/"), None);
}

/// The roots reach the mention scan: `[mentions] path_roots` in the schema changes which
/// document a path mention names, and nothing else.
#[test]
fn path_mentions_follow_the_declared_roots() {
    let files = |schema: &str| {
        let mut c = Corpus::new(parse_schema(schema).unwrap());
        for (p, t) in [
            (
                "docs/decisions.md",
                doc("note-decisions", "", "Root log.\n"),
            ),
            (
                "services/billing/docs/decisions.md",
                doc("note-billing-decisions", "", "Billing log.\n"),
            ),
            (
                "services/billing/docs/guide/a.md",
                doc(
                    "note-guide",
                    "",
                    "See `docs/decisions.md` and `/docs/decisions.md`.\n",
                ),
            ),
        ] {
            c.insert_file(RelPath::new(p).unwrap(), &t);
        }
        c
    };
    let with = format!(
        "{SCHEMA}\n[mentions]\npath_roots = [\n  {{ dir = \"services/billing\", description = \"Billing.\" }},\n]\n"
    );
    let guide = |t: &str, col: u32, text: &str| {
        row(
            "services/billing/docs/guide/a.md",
            8,
            col,
            "note-guide",
            t,
            text,
            Unlinked,
        )
    };
    assert_eq!(
        paths(&files(&with)),
        [
            guide("note-billing-decisions", 6, "docs/decisions.md"),
            guide("note-decisions", 30, "/docs/decisions.md"),
        ]
    );
    assert_eq!(
        paths(&files(SCHEMA)),
        [
            guide("note-decisions", 6, "docs/decisions.md"),
            guide("note-decisions", 30, "/docs/decisions.md"),
        ]
    );
}

/// 007 T028 (contracts/cli.md "Guide text"): with `path_roots`, a section "Paths in
/// sub-projects" directly after "Unlinked mentions", in both guides; without, none.
#[test]
fn guide_paths_in_sub_projects() {
    use plumb_core::guide::{Access, CorpusRoot, generate_for};
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/register-precision/variants/"
    );
    let schema =
        |f: &str| parse_schema(&std::fs::read_to_string(format!("{fixture}{f}")).unwrap()).unwrap();
    let section = |g: &str| -> Option<String> {
        let start = g.find("## Paths in sub-projects\n")?;
        let end = start + 3 + g[start + 3..].find("\n## ").unwrap() + 1;
        // Directly after "Unlinked mentions".
        let before = &g[..start];
        let prev = before.rfind("## ").unwrap();
        assert!(
            before[prev..].starts_with("## Unlinked mentions\n"),
            "{}",
            &before[prev..]
        );
        Some(g[start..end].to_string())
    };
    let us3 = schema("us3.toml");
    let root = CorpusRoot::default_location();
    let cli = section(&generate_for(&us3, &root, Access::Cli)).expect("section");
    let mcp = section(&generate_for(&us3, &root, Access::Mcp)).expect("section");
    assert_eq!(cli, mcp);
    insta::assert_snapshot!("guide_paths_in_sub_projects", cli);
    let none = schema("none.toml");
    for access in [Access::Cli, Access::Mcp] {
        assert_eq!(section(&generate_for(&none, &root, access)), None);
    }
}
