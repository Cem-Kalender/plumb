//! 010 T022 (spec US4, FR-040, FR-041, rows X1–X10): `plumb sections` on
//! `tests/fixtures/semantic-related/` (README.md locates each row; `notes/quay.md` and
//! `notes/wharf.md` were added for X5, X7 and X8). One test per row, written by hand from the
//! spec table and the planted files. Row X10 (MCP equals the CLI) and SC-004 (every listed
//! `anchor_command` succeeds on a copy) need the binary: `crates/plumb/tests/cli_sections.rs`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use plumb_core::Corpus;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_related::rank::Context;
use plumb_related::sections::{
    MentionSignal, RefSignal, SectionSegment, SectionsResult, UNKNOWN, sections,
};
use plumb_related::segments::words;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/semantic-related")
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            walk(&p, root, out);
        } else {
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.push(rel);
        }
    }
}

/// The fixture as an in-memory corpus (its `.md` files but README.md and `expected/`), files
/// inserted in `order`.
fn corpus_in(order: impl Fn(&mut Vec<String>)) -> Corpus {
    let root = fixture();
    let schema = parse_schema(&std::fs::read_to_string(root.join("plumb.toml")).unwrap()).unwrap();
    let mut c = Corpus::new(schema);
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    order(&mut files);
    for rel in files {
        if rel.ends_with(".md") && rel != "README.md" && !rel.starts_with("expected/") {
            let text = std::fs::read_to_string(root.join(&rel)).unwrap();
            c.insert_file(RelPath::new(&rel).unwrap(), &text);
        }
    }
    c
}

fn corpus() -> Corpus {
    corpus_in(|f| f.sort())
}

/// The export of `targets` (all documents when empty), not refused.
fn export(c: &Corpus, targets: &[&str]) -> SectionsResult {
    let r = sections(c, targets);
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(r.complete);
    assert!(r.result.refused.is_none(), "{:?}", r.result.refused);
    r.result
}

/// The segment of `path` starting at `line`.
fn at<'r>(r: &'r SectionsResult, path: &str, line: u32) -> &'r SectionSegment {
    r.segments
        .iter()
        .find(|s| s.segment.path.as_str() == path && s.segment.lines[0] == line)
        .unwrap_or_else(|| panic!("no segment at {path}:{line}"))
}

fn of_path<'r>(r: &'r SectionsResult, path: &str) -> Vec<&'r SectionSegment> {
    r.segments
        .iter()
        .filter(|s| s.segment.path.as_str() == path)
        .collect()
}

fn reference(address: &str, ref_type: &str) -> RefSignal {
    RefSignal {
        address: address.to_string(),
        ref_type: ref_type.to_string(),
    }
}

fn mention(kind: &str, target: &str, text: &str) -> MentionSignal {
    MentionSignal {
        kind: kind.to_string(),
        target: target.to_string(),
        text: text.to_string(),
    }
}

#[test]
fn x01_anchored_section_has_its_address() {
    let r = export(&corpus(), &[]);
    let s = at(&r, "policies/retention.md", 9);
    let c = &s.segment;
    assert_eq!(c.id, "policy-retention");
    assert_eq!(c.doc_type.as_deref(), Some("policy"));
    assert_eq!(
        c.address.as_deref(),
        Some("policy-retention#retention-periods")
    );
    assert_eq!(c.within, None);
    assert_eq!(c.anchor_command, None);
    assert!(!c.anchor_name_required);
    assert_eq!(c.level, 2);
    assert_eq!(c.heading.as_deref(), Some("Retention periods"));
    assert_eq!(c.heading_path, ["Retention periods"]);
    assert_eq!(c.lines, [9, 13]);
    // The heading and the paragraph; the anchor marker is not text.
    assert_eq!(
        s.prose,
        "Retention periods\nKeep every tape in cold storage seven years."
    );
}

#[test]
fn x02_unanchored_heading_has_within_and_anchor_command() {
    let r = export(&corpus(), &[]);
    let c = &at(&r, "policies/retention.md", 14).segment;
    assert_eq!(c.address, None);
    assert_eq!(c.within.as_deref(), Some("policy-retention"));
    assert_eq!(
        c.anchor_command.as_deref(),
        Some("plumb anchor -- policy-retention 'Offsite copies'")
    );
    assert!(!c.anchor_name_required);
    assert_eq!(c.heading_path, ["Offsite copies"]);
    assert_eq!(c.lines, [14, 17]);
    // A heading with no ASCII name (R30's `Übersicht`): no command, a name is required.
    let c = &at(&r, "notes/archiv.md", 9).segment;
    assert_eq!(c.address, None);
    assert_eq!(c.within.as_deref(), Some("note-archiv"));
    assert_eq!(c.anchor_command, None);
    assert!(c.anchor_name_required);
}

#[test]
fn x03_heading_text_twice_in_within_gets_line() {
    let r = export(&corpus(), &[]);
    for line in [18, 22] {
        let c = &at(&r, "policies/retention.md", line).segment;
        assert_eq!(c.address, None);
        assert_eq!(c.within.as_deref(), Some("policy-retention"));
        assert_eq!(
            c.anchor_command,
            Some(format!(
                "plumb anchor --line {line} -- policy-retention Exceptions"
            ))
        );
    }
}

#[test]
fn x04_text_before_the_first_heading_is_the_head_segment() {
    let r = export(&corpus(), &[]);
    let s = at(&r, "policies/retention.md", 1);
    let c = &s.segment;
    assert_eq!(c.level, 0);
    assert_eq!(c.heading, None);
    assert!(c.heading_path.is_empty());
    assert_eq!(c.address.as_deref(), Some("policy-retention"));
    assert_eq!(c.within, None);
    assert_eq!(c.anchor_command, None);
    assert_eq!(c.lines, [1, 8]);
    // Frontmatter is not prose; the link text is, its destination is not.
    assert_eq!(
        s.prose,
        "Retention rules for tape media. See cold storage guidance."
    );
    // Every document with a usable ID has exactly one head segment, first.
    let heads: Vec<&str> = r
        .segments
        .iter()
        .filter(|s| s.segment.level == 0)
        .map(|s| s.segment.path.as_str())
        .collect();
    let docs: BTreeSet<&str> = r.segments.iter().map(|s| s.segment.path.as_str()).collect();
    assert_eq!(heads.len(), docs.len());
    for d in docs {
        assert_eq!(of_path(&r, d)[0].segment.level, 0, "{d}");
    }
}

#[test]
fn x05_unanchored_subheading_below_an_anchored_section() {
    let r = export(&corpus(), &[]);
    let archive = &at(&r, "notes/quay.md", 9).segment;
    assert_eq!(archive.address.as_deref(), Some("note-quay#archive"));
    assert_eq!(archive.lines, [9, 13]);
    let s = at(&r, "notes/quay.md", 14);
    let c = &s.segment;
    assert_eq!(c.level, 3);
    assert_eq!(c.address, None);
    assert_eq!(c.within.as_deref(), Some("note-quay#archive"));
    assert_eq!(c.heading_path, ["Archive", "Old berths"]);
    assert_eq!(
        c.anchor_command.as_deref(),
        Some("plumb anchor -- note-quay#archive 'Old berths'")
    );
    assert_eq!(c.lines, [14, 17]);
    assert_eq!(s.prose, "Old berths\nPier pilings rotted.");
    // The anchored section's own segment ends where the subheading starts: no word twice.
    assert_eq!(
        at(&r, "notes/quay.md", 9).prose,
        "Archive\nBerth drawings stored."
    );
}

/// FR-033: a reference's `refs_out` end lands on the smallest segment holding its declaration
/// line (a marker's line; frontmatter: the head segment), and `plumb related`'s neighbourhood
/// evidence places the same raw source end on the same segment. Checked for every reference of
/// the fixture against the declaration lines of the graph, by (path, line) alone.
#[test]
fn reference_ends_land_on_the_segment_holding_the_declaration_line() {
    use plumb_core::graph::EdgeKind;
    let c = corpus();
    let r = export(&c, &[]);
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    let holding = |path: &str, line: u32| -> usize {
        r.segments
            .iter()
            .rposition(|s| s.segment.path.as_str() == path && s.segment.lines[0] <= line)
            .unwrap_or_else(|| panic!("{path}:{line}"))
    };
    let mut n = 0;
    for (from, to, kind) in parsed.graph.edges() {
        let EdgeKind::Ref { ref_type, loc, .. } = kind else {
            continue;
        };
        n += 1;
        let i = holding(loc.path.as_str(), loc.line);
        assert!(
            r.segments[i]
                .signals
                .refs_out
                .contains(&reference(to.as_str(), ref_type)),
            "{from} → {to} at {}:{}",
            loc.path,
            loc.line
        );
        let ends = &ctx.signals.in_refs[&ctx_node(&ctx, to)][&ctx_node(&ctx, from)];
        assert!(ends.contains(&(i as u32)), "{from} → {to}: {ends:?}");
    }
    assert!(n >= 8, "{n}");
}

/// X5's situation with a marker under the unanchored `### Old berths`: 001 ignores it (a
/// heading that declares references needs an anchor), so it is no reference and appears in no
/// `refs_out`; the same marker in the anchored `## Archive`'s marker block is `## Archive`'s.
#[test]
fn marker_under_an_unanchored_heading_is_no_reference() {
    let quay = std::fs::read_to_string(fixture().join("notes/quay.md")).unwrap();
    let marker = "<!-- plumb:see-also note-wharf#crane -->";
    for (text, archive, berths) in [
        (
            quay.replace("### Old berths\n\n", &format!("### Old berths\n{marker}\n")),
            vec![],
            vec![],
        ),
        (
            quay.replace(
                "<!-- plumb:anchor archive -->\n",
                &format!("<!-- plumb:anchor archive -->\n{marker}\n"),
            ),
            vec![reference("note-wharf#crane", "see-also")],
            vec![],
        ),
    ] {
        assert_ne!(text, quay);
        let mut c = corpus();
        c.insert_file(RelPath::new("notes/quay.md").unwrap(), &text);
        let r = export(&c, &[]);
        let at_line = |line: u32| {
            r.segments
                .iter()
                .find(|s| s.segment.path.as_str() == "notes/quay.md" && s.segment.lines[0] == line)
                .map(|s| s.signals.refs_out.clone())
                .unwrap_or_else(|| panic!("{line}"))
        };
        assert_eq!(at_line(9), archive);
        // The berths heading moves one line down when the marker is in `## Archive`.
        let berths_line = if archive.is_empty() { 14 } else { 15 };
        assert_eq!(at_line(berths_line), berths);
    }
}

/// The segment node of graph node `a` (the exclusion and evidence key of US3).
fn ctx_node(ctx: &Context<'_>, a: &plumb_core::model::Address) -> plumb_core::model::Address {
    plumb_related::signals::SegmentNodes::new(ctx.parsed, &ctx.segs).node(a)
}

#[test]
fn x06_file_without_a_usable_id_is_skipped() {
    let c = corpus();
    let r = export(&c, &[]);
    assert!(of_path(&r, "notes/scratch.md").is_empty());
    assert_eq!(r.skipped, [RelPath::new("notes/scratch.md").unwrap()]);
    // Named by its path: no segments, skipped, not refused.
    let r = export(&c, &["notes/scratch.md"]);
    assert!(r.segments.is_empty());
    assert_eq!(r.skipped, [RelPath::new("notes/scratch.md").unwrap()]);
    // Not named: not counted.
    assert!(export(&c, &["policy-retention"]).skipped.is_empty());
}

#[test]
fn x07_segment_with_only_a_table_of_links() {
    let r = export(&corpus(), &[]);
    let s = at(&r, "notes/quay.md", 18);
    assert_eq!(s.segment.address.as_deref(), Some("note-quay#sources"));
    assert_eq!(s.segment.lines, [18, 27]);
    // The prose is the heading and the cells' text: the link texts, no destination.
    assert_eq!(words(&s.prose), ["sources", "source", "gantry", "hoist"]);
    assert!(!s.prose.contains("wharf"), "{:?}", s.prose);
    assert_eq!(
        s.signals.refs_out,
        [
            reference("note-wharf", "see-also"),
            reference("note-wharf#crane", "see-also")
        ]
    );
    assert!(s.signals.refs_in.is_empty());
    assert_eq!(
        s.signals.mentions,
        [
            mention("path", "note-wharf", "wharf.md"),
            mention("path", "note-wharf#crane", "wharf.md")
        ]
    );
    assert!(s.signals.keys.is_empty() && s.signals.terms.is_empty());
    // The other ends: each wharf segment has the reference in.
    let head = at(&r, "notes/wharf.md", 1);
    assert_eq!(
        head.signals.refs_in,
        [reference("note-quay#sources", "see-also")]
    );
    assert!(head.signals.refs_out.is_empty());
    let crane = at(&r, "notes/wharf.md", 9);
    assert_eq!(crane.segment.address.as_deref(), Some("note-wharf#crane"));
    assert_eq!(
        crane.signals.refs_in,
        [reference("note-quay#sources", "see-also")]
    );
}

#[test]
fn x08_heading_inside_a_list_item_stays_in_the_enclosing_segment() {
    let r = export(&corpus(), &[]);
    let quay: Vec<(u32, Option<&str>)> = of_path(&r, "notes/quay.md")
        .iter()
        .map(|s| (s.segment.lines[0], s.segment.heading.as_deref()))
        .collect();
    assert_eq!(
        quay,
        [
            (1, None),
            (9, Some("Archive")),
            (14, Some("Old berths")),
            (18, Some("Sources")),
            (28, Some("Tasks"))
        ]
    );
    let s = at(&r, "notes/quay.md", 28);
    assert_eq!(s.segment.lines, [28, 34]);
    assert_eq!(
        words(&s.prose),
        [
            "tasks", "fender", "tarring", "due", "inside", "item", "caulk", "seams"
        ]
    );
    assert_eq!(
        s.segment.anchor_command.as_deref(),
        Some("plumb anchor -- note-quay Tasks")
    );
}

#[test]
fn x09_argument_naming_nothing_is_refused() {
    let c = corpus();
    for targets in [
        &["nothing-here"][..],
        &["policy-retention", "nothing-here"][..],
        // A section address is not a file or a document ID.
        &["policy-retention#retention-periods"][..],
        &["notes/missing.md"][..],
    ] {
        let r = sections(&c, targets);
        assert!(r.errors.is_empty());
        let refused = r
            .result
            .refused
            .as_ref()
            .unwrap_or_else(|| panic!("{targets:?}"));
        assert_eq!(refused.rule, UNKNOWN);
        assert_eq!(refused.value, *targets.last().unwrap());
        assert!(refused.hint.contains("document ID"), "{}", refused.hint);
        assert!(r.result.segments.is_empty() && r.result.skipped.is_empty());
    }
    // A section address (or an entry address) inside a document names that document (US4
    // review): `sections` exports whole documents.
    for (arg, doc) in [
        ("policy-retention#retention-periods", "policy-retention"),
        ("policy-retention#no-such-anchor", "policy-retention"),
        ("policy-retention@KEY-1", "policy-retention"),
    ] {
        let hint = sections(&c, &[arg]).result.refused.unwrap().hint;
        assert_eq!(
            hint,
            format!(
                "`{arg}` is an address inside the document `{doc}`; `plumb sections` exports whole documents: pass its document ID `{doc}`"
            )
        );
    }
    // The closest document ID is suggested.
    let r = sections(&c, &["policy-retentoin"]);
    assert!(
        r.result
            .refused
            .unwrap()
            .hint
            .contains("did you mean `policy-retention`"),
    );
}

/// US4 scenario 1: every segment of every document with a usable ID, by (path, line), its
/// `prose` exactly the text `plumb related` indexes.
#[test]
fn every_segment_sorted_with_the_indexed_prose() {
    let c = corpus();
    let r = export(&c, &[]);
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    assert_eq!(r.segments.len(), ctx.segs.len());
    for (i, (s, seg)) in r.segments.iter().zip(&ctx.segs).enumerate() {
        assert_eq!(s.segment.path, seg.path);
        assert_eq!(s.segment.lines, [seg.lines.0, seg.lines.1]);
        assert_eq!(s.prose, seg.prose, "{}:{}", seg.path, seg.lines.0);
        assert_eq!(words(&s.prose), seg.words);
        assert_eq!(s.segment, ctx.candidate(i as u32));
    }
    let keys: Vec<(&str, u32)> = r
        .segments
        .iter()
        .map(|s| (s.segment.path.as_str(), s.segment.lines[0]))
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
    // 40 documents with an ID.
    let docs: BTreeSet<&str> = keys.iter().map(|k| k.0).collect();
    assert_eq!(docs.len(), 40);
}

/// US4 scenario 2: narrowing to a document, by ID or path; several arguments, in any order,
/// each document once.
#[test]
fn narrowing_by_id_and_path() {
    let c = corpus();
    let all = export(&c, &[]);
    let by_id = export(&c, &["policy-retention"]);
    assert_eq!(
        by_id.segments,
        of_path(&all, "policies/retention.md")
            .into_iter()
            .cloned()
            .collect::<Vec<_>>()
    );
    assert_eq!(by_id.segments.len(), 6);
    assert_eq!(export(&c, &["policies/retention.md"]), by_id);
    let two = export(
        &c,
        &["policies/retention.md", "note-quay", "policy-retention"],
    );
    let paths: Vec<&str> = two
        .segments
        .iter()
        .map(|s| s.segment.path.as_str())
        .collect();
    assert_eq!(paths.iter().filter(|p| **p == "notes/quay.md").count(), 5);
    assert_eq!(paths.len(), 11);
    assert!(paths.is_sorted());
}

/// US4 scenario 4 (must fail): no prose holds frontmatter, a marker, code or a link destination.
#[test]
fn prose_never_holds_frontmatter_markers_code_or_destinations() {
    let r = export(&corpus(), &[]);
    for s in &r.segments {
        for bad in [
            "plumb:",
            "<!--",
            "id:",
            "type:",
            "](",
            ".md",
            "zebrafish",
            "`",
        ] {
            assert!(
                !s.prose.contains(bad),
                "{}:{}: {bad:?} in {:?}",
                s.segment.path,
                s.segment.lines[0],
                s.prose
            );
        }
    }
    // R19's file: frontmatter title, code span, fenced code and anchor name are all absent.
    let code = of_path(&r, "notes/code.md");
    assert_eq!(code[0].prose.trim_end(), "Plain words only.");
    assert_eq!(code[1].prose, "Tank\nGlass.");
}

/// FR-040 signals: mentions (kind, target, text), keys cited or defined, references in and out
/// of the segment's node; frontmatter references belong to the head segment.
#[test]
fn signals_of_mentions_keys_and_frontmatter_references() {
    let r = export(&corpus(), &[]);
    let invoices = at(&r, "notes/invoices.md", 1);
    assert_eq!(
        invoices.signals.mentions,
        [
            mention("address", "rule-payment-terms", "rule-payment-terms"),
            mention("key", "policy-exceptions", "E4")
        ]
    );
    assert_eq!(invoices.signals.keys, ["E4"]);
    // The key's definition: the register's head segment.
    assert_eq!(at(&r, "policies/exceptions.md", 1).signals.keys, ["E4"]);
    // Frontmatter references: the head segment's, out; the targets' head segments, in.
    let links = at(&r, "notes/links.md", 1);
    assert_eq!(
        links.signals.refs_out,
        [
            reference("reg-vault-act", "cites"),
            reference("rule-payment-terms", "see-also")
        ]
    );
    assert!(
        at(&r, "rules/payment-terms.md", 1)
            .signals
            .refs_in
            .contains(&reference("note-links", "see-also"))
    );
    // A marker reference in an anchored section: that section's segment (R6).
    assert_eq!(
        at(&r, "policies/disposal.md", 9).signals.refs_out,
        [reference("proc-archive", "see-also")]
    );
}

/// FR-040 signals: terms a segment cites, and the terms its document declares (head segment).
#[test]
fn signals_of_terms() {
    let schema = parse_schema(
        "schema_version = 1\n\n[terms]\nfield = \"defines\"\ndescription = \"Terms defined here.\"\n\n[doc_types.note]\ndescription = \"A note.\"\nid_prefix = \"note\"\ndir = \"notes\"\n[doc_types.note.fields.title]\ndescription = \"Title.\"\nrequired = true\nkind = \"string\"\n\n[ref_types.see-also]\ndescription = \"Related.\"\nclass = \"soft\"\n\n[mentions]\nterms = \"see-also\"\n",
    )
    .unwrap();
    let mut c = Corpus::new(schema);
    c.insert_file(
        RelPath::new("notes/glossary.md").unwrap(),
        "---\nid: note-glossary\ntype: note\ntitle: Glossary\ndefines:\n  - Tidal window\n---\n\nShort.\n",
    );
    c.insert_file(
        RelPath::new("notes/pilot.md").unwrap(),
        "---\nid: note-pilot\ntype: note\ntitle: Pilot\n---\n\nIntro.\n\n## Boarding\n\nWait for the tidal window.\n",
    );
    let r = export(&c, &[]);
    assert_eq!(
        at(&r, "notes/glossary.md", 1).signals.terms,
        ["Tidal window"]
    );
    let boarding = at(&r, "notes/pilot.md", 9);
    // A term is named as declared, wherever it is cited (one item, one name).
    assert_eq!(boarding.signals.terms, ["Tidal window"]);
    assert_eq!(
        boarding.signals.mentions,
        [mention("term", "note-glossary", "tidal window")]
    );
    assert!(at(&r, "notes/pilot.md", 1).signals.terms.is_empty());
}

/// FR-062: the same export whatever the file order.
#[test]
fn file_order_does_not_change_the_export() {
    let a = export(&corpus(), &[]);
    let b = export(&corpus_in(|f| f.sort_by(|x, y| y.cmp(x))), &[]);
    assert_eq!(a, b);
}

/// US4 review: an inline entry reference (a marker in a register row, 006 entries) under an
/// unanchored heading is a reference whose source is the entry (`<id>@<key>`); its `refs_out`
/// lands on the unanchored heading's segment, the smallest segment holding the declaration
/// line, not on the document's head segment. On the 006 entries fixture with `## Log` of
/// `docs/decisions.md` unanchored.
#[test]
fn inline_entry_reference_under_an_unanchored_heading_lands_on_that_segment() {
    let root = fixture().join("../entries");
    let schema = parse_schema(&std::fs::read_to_string(root.join("plumb.toml")).unwrap()).unwrap();
    let mut c = Corpus::new(schema);
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    for rel in files {
        if rel.ends_with(".md") && rel != "README.md" && !rel.starts_with("expected/") {
            let mut text = std::fs::read_to_string(root.join(&rel)).unwrap();
            if rel == "docs/decisions.md" {
                let anchored = "## Log\n<!-- plumb:anchor log -->\n";
                assert!(text.contains(anchored));
                text = text.replace(anchored, "## Log\n");
            }
            c.insert_file(RelPath::new(&rel).unwrap(), &text);
        }
    }
    let parsed = c.parse();
    assert!(
        parsed.graph.edges().iter().any(|(from, to, _)| {
            from.as_str() == "register-decisions@ADR-3" && to.as_str() == "rule-logging"
        }),
        "the inline entry reference is a reference"
    );
    let r = export(&c, &["register-decisions"]);
    let log = at(&r, "docs/decisions.md", 10);
    assert_eq!(log.segment.address, None);
    assert_eq!(log.segment.heading.as_deref(), Some("Log"));
    assert_eq!(
        log.signals.refs_out,
        [reference("rule-logging", "requires")]
    );
    let head = at(&r, "docs/decisions.md", 1);
    assert!(
        head.signals.refs_out.is_empty(),
        "{:?}",
        head.signals.refs_out
    );
}
