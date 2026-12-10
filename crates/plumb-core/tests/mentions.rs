//! 003 mentions in the core (T017–T020, T033; FR-001–FR-007, FR-009; contracts/syntax.md
//! "What a mention is", "Linked and marked"; data-model.md `Mention`, `UnusedMarker`,
//! `AmbiguousName`). Every expected mention is written by hand from the fixture text: line and
//! column (1-based, Unicode scalar values) of the occurrence's first character, the mentioning
//! item (innermost anchored section, else the file), the mentioned item, the kind, the matched
//! text (whitespace runs as one space), the status and the suggestions of the contract.

mod common;

use std::collections::BTreeSet;

use common::{corpus_from_files, layered_files, load_fixture};
use plumb_core::Corpus;
use plumb_core::mentions::{
    AmbiguousName, MarkerScope, Mention, MentionKind, MentionStatus, MentionsRequest, UnusedMarker,
    UnusedReason, all, ambiguous_names, inbound_positions, mentions, post_edit,
};
use plumb_core::model::{Address, RelPath};

use MentionKind::{Address as A, Name as N, Term as T};
use MentionStatus::{Linked, Marked, Unlinked};

/// One hand-written expectation: (line, column, source, target, kind, text, status).
type Exp<'a> = (
    u32,
    u32,
    &'a str,
    &'a str,
    MentionKind,
    &'a str,
    MentionStatus,
);

/// The suggestions of the contract: `ref_type` from `[mentions]` (`addresses` for address and
/// name mentions, `terms` for term mentions), the link command with that type or the
/// placeholder naming the hard and soft types (shell-quoted), and the marker.
struct Config<'a> {
    addresses: Option<&'a str>,
    terms: Option<&'a str>,
    placeholder: &'a str,
}

fn expect(path: &str, cfg: &Config<'_>, list: &[Exp<'_>]) -> Vec<Mention> {
    list.iter()
        .map(|&(line, column, source, target, kind, text, status)| {
            let ref_type = match kind {
                A | MentionKind::Key | N | MentionKind::Path => cfg.addresses,
                T => cfg.terms,
            };
            let ty = match ref_type {
                Some(t) => t.to_string(),
                None => format!("'{}'", cfg.placeholder),
            };
            Mention {
                path: RelPath::new(path).unwrap(),
                line,
                column,
                source: Address::parse(source).unwrap(),
                target: Address::parse(target).unwrap(),
                kind,
                text: text.to_string(),
                status,
                ref_type: ref_type.map(str::to_string),
                link_command: Some(format!("plumb link {source} {ty} {target}")),
                marker: Some(format!("<!-- plumb:mention {target} -->")),
                // 012 FR-030: none in these fixtures (no path with several readings).
                other_candidates: Vec::new(),
                // 012 FR-045: no generated files in these fixtures.
                generated: false,
                // 006: the third resolution; the text is quoted unless it is a plain word.
                notlink_command: format!(
                    "plumb notlink {source} {target} --text {} --reason '<why it is not a link>'",
                    if text
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "#/._:=@+-".contains(c))
                    {
                        text.to_string()
                    } else {
                        format!("'{}'", text.replace('\'', "'\\''"))
                    }
                ),
            }
        })
        .collect()
}

fn all_of(c: &Corpus) -> Vec<Mention> {
    all(c, &c.parse()).0
}

// ---- T017: the scanner -------------------------------------------------------------------

const BASIC: Config<'static> = Config {
    addresses: Some("see-also"),
    terms: Some("uses-term"),
    placeholder: "",
};

/// contracts/syntax.md "What a mention is" on `tests/fixtures/mentions-basic` (README there):
/// every occurrence in `procedures/one.md`, none anywhere else.
#[test]
fn scanner_on_mentions_basic() {
    let s = "proc-one#step-1";
    let want = expect(
        "procedures/one.md",
        &BASIC,
        &[
            // Line 8, before any section: the file is the mentioning item.
            (8, 17, "proc-one", "rule-alpha", A, "rule-alpha", Unlinked),
            (
                8,
                32,
                "proc-one",
                "rule-alpha#scope",
                A,
                "rule-alpha#scope",
                Unlinked,
            ),
            // A heading's text names a section.
            (
                10,
                11,
                s,
                "rule-alpha#limits",
                A,
                "rule-alpha#limits",
                Unlinked,
            ),
            // `#nope` is no section: the ID alone. `rule-alpha-v2`, `rule-alpha_x` and
            // `x-rule-alpha` are longer tokens; a full stop is a boundary.
            (13, 19, s, "rule-alpha", A, "rule-alpha", Unlinked),
            (14, 28, s, "rule-alpha", A, "rule-alpha", Unlinked),
            // Line 16: self mentions (own file and section). Line 18: `rule-dup` is an
            // ambiguous ID (never matched); `#twice` an ambiguous anchor, so the ID alone.
            (18, 25, s, "rule-gamma", A, "rule-gamma", Unlinked),
            // Line 20: code span, HTML comment and the raw HTML tags are not scanned; the
            // text between the tags is (lead decision).
            (20, 72, s, "rule-beta", A, "rule-beta", Unlinked),
            // Lines 22–26: fenced and indented code. Line 28: link text yes; the link
            // destination, the autolink and the image no.
            (28, 2, s, "rule-beta", A, "rule-beta", Unlinked),
            // A list item.
            (
                30,
                8,
                s,
                "rule-alpha#scope",
                A,
                "rule-alpha#scope",
                Unlinked,
            ),
            // A table row: the cells are never joined, so `#scope` in the next cell is not
            // part of the address.
            (34, 3, s, "rule-alpha", A, "rule-alpha", Unlinked),
            // Emphasis inside a token is joined; columns count Unicode scalar values (`Ü`).
            (36, 9, s, "rule-alpha", A, "rule-alpha", Unlinked),
            (36, 28, s, "rule-beta", A, "rule-beta", Unlinked),
            // Overlap: `rule-beta` is an ID and `rule-gamma`'s code (address wins);
            // `late fee` is `rule-beta`'s code and a term of `def-late-fee` (name wins);
            // `Late fee` only the term (names are case-sensitive); `late fee schedule` the
            // longer term wins over the name `late fee`.
            (38, 10, s, "rule-beta", A, "rule-beta", Unlinked),
            (38, 21, s, "rule-beta", N, "late fee", Unlinked),
            (38, 31, s, "def-late-fee", T, "Late fee", Unlinked),
            (38, 41, s, "def-schedule", T, "late fee schedule", Unlinked),
        ],
    );
    assert_eq!(all_of(&load_fixture("mentions-basic")), want);
}

/// The JSON of one mention (contracts/output-json.md field order).
#[test]
fn mention_json_shape() {
    let m = &all_of(&load_fixture("mentions-basic"))[0];
    assert_eq!(
        serde_json::to_string(m).unwrap(),
        r#"{"path":"procedures/one.md","line":8,"column":17,"source":"proc-one","target":"rule-alpha","kind":"address","text":"rule-alpha","status":"unlinked","ref_type":"see-also","link_command":"plumb link proc-one see-also rule-alpha","marker":"<!-- plumb:mention rule-alpha -->","notlink_command":"plumb notlink proc-one rule-alpha --text rule-alpha --reason '<why it is not a link>'"}"#
    );
}

// ---- T018: names -------------------------------------------------------------------------

#[test]
fn names_on_mentions_names() {
    let cfg = Config {
        addresses: None,
        terms: None,
        placeholder: "<requires|see-also>",
    };
    let f = "note-text";
    let want = expect(
        "notes/text.md",
        &cfg,
        &[
            // `WK-68`; `WK-68(3)` is the longer name of `ctl-wk-68-3`; `WK-689` (longer token)
            // and `wk-68` (case) are no mention.
            (8, 1, f, "ctl-wk-68", N, "WK-68", Unlinked),
            (8, 11, f, "ctl-wk-68-3", N, "WK-68(3)", Unlinked),
            // The items of a list field and the code each name `ctl-qx-1`.
            (10, 10, f, "ctl-qx-1", N, "Q one", Unlinked),
            (10, 17, f, "ctl-qx-1", N, "QX-ONE", Unlinked),
            (10, 28, f, "ctl-qx-1", N, "QX-1", Unlinked),
            // Line 12: `DUP-1` is ambiguous; `Account Management` is a title (not listed).
            // Line 14 (lead decision): `§ 4` and `(A)` start with a non-token character,
            // which is its own boundary (also after `x`); `§ 4` ends with a token character,
            // so `§ 45` is a longer token.
            (14, 5, f, "ctl-sec", N, "§ 4", Unlinked),
            (14, 26, f, "ctl-sec", N, "§ 4", Unlinked),
            (14, 37, f, "ctl-paren", N, "(A)", Unlinked),
        ],
    );
    let c = load_fixture("mentions-names");
    // `controls/wk-68.md` names its own code: not a mention (only `notes/text.md` has any).
    assert_eq!(all_of(&c), want);
    assert_eq!(
        ambiguous_names(&c, &c.parse()),
        [AmbiguousName {
            name: "DUP-1".into(),
            field: "code".into(),
            documents: vec![
                Address::parse("ctl-dup-a").unwrap(),
                Address::parse("ctl-dup-b").unwrap()
            ],
            // 008: only the heading source's entries carry sections.
            sections: vec![],
            others: vec![],
            other_sources: 0,
        }]
    );
}

/// `title` counts only when listed in `[mentions] names`.
#[test]
fn title_only_when_listed() {
    let mut files = layered_files("mentions-names", None);
    let toml = files["plumb.toml"].replace(
        "names = [\"code\", \"aliases\"]",
        "names = [\"code\", \"aliases\", \"title\"]",
    );
    files.insert("plumb.toml".into(), toml);
    let got = all_of(&corpus_from_files(&files));
    let titles: Vec<(u32, u32, String, String)> = got
        .iter()
        .filter(|m| m.path.as_str() == "notes/text.md" && m.line == 12)
        .map(|m| (m.line, m.column, m.target.to_string(), m.text.clone()))
        .collect();
    // "DUP-1 is ambiguous. Account Management is a title." — the title of `ctl-wk-68`.
    assert_eq!(
        titles,
        [(12, 21, "ctl-wk-68".into(), "Account Management".into())]
    );
}

// ---- T019: terms -------------------------------------------------------------------------

#[test]
fn terms_with_mentions_terms() {
    let cfg = Config {
        addresses: None,
        terms: Some("uses-term"),
        placeholder: "",
    };
    let c = corpus_from_files(&layered_files("terms/clean", Some("terms/mentions")));
    let mut want = expect(
        "rules/prose.md",
        &cfg,
        &[
            (
                8,
                16,
                "rule-prose",
                "def-payment-term",
                T,
                "payment term",
                Unlinked,
            ),
            (
                8,
                34,
                "rule-prose",
                "def-payment-term",
                T,
                "Payment Term",
                Unlinked,
            ),
        ],
    );
    // `ΝΌΜΟΣ.Α`: the word `ΝΌΜΟΣ` lowercases to `νόμος` (its sigma is final within the
    // word), so it is the term, although the line lowercased as a whole reads `νόμοσ.α`.
    want.extend(expect(
        "rules/sigma-dot.md",
        &cfg,
        &[(
            8,
            5,
            "rule-sigma-dot",
            "def-late-fee-waiver",
            T,
            "ΝΌΜΟΣ",
            Unlinked,
        )],
    ));
    let t = "rule-terms-text";
    want.extend(expect(
        "rules/terms-text.md",
        &cfg,
        &[
            // Case and whitespace runs (001 normalization); across a line break.
            (8, 5, t, "def-payment-term", T, "payment term", Unlinked),
            (8, 23, t, "def-payment-term", T, "PAYMENT TERM", Unlinked),
            (8, 46, t, "def-payment-term", T, "payment term", Unlinked),
            // Line 11: plural, `xpayment` and `payment-term` are no mention. The longer
            // term wins; a term split by emphasis is matched.
            (
                13,
                3,
                t,
                "def-late-fee-waiver",
                T,
                "late fee waiver",
                Unlinked,
            ),
            (13, 36, t, "def-late-fee", T, "late fee", Unlinked),
            (13, 50, t, "def-late-fee", T, "late fee", Unlinked),
            // `invoice` is declared twice (never matched); `credit note` once.
            (15, 32, t, "def-invoice", T, "credit note", Unlinked),
            // `ΝΌΜΟΣ` (declared by `def-late-fee-waiver`) normalizes to `νόμος` (001:
            // `str::to_lowercase`, a final sigma becomes `ς`): written as declared and in
            // lowercase, both match.
            (17, 5, t, "def-late-fee-waiver", T, "ΝΌΜΟΣ", Unlinked),
            (17, 24, t, "def-late-fee-waiver", T, "νόμος", Unlinked),
        ],
    ));
    // `def-late-fee-waiver` uses its own term: not a mention.
    assert_eq!(all_of(&c), want);
}

/// Without `[mentions] terms` no term mention is reported (the same files, `terms/clean`'s
/// schema).
#[test]
fn no_terms_without_the_config() {
    let mut files = layered_files("terms/clean", Some("terms/mentions"));
    files.insert(
        "plumb.toml".into(),
        layered_files("terms/clean", None)["plumb.toml"].clone(),
    );
    assert_eq!(all_of(&corpus_from_files(&files)), []);
}

// ---- T020: linked, marked, unused markers --------------------------------------------------

const MARKERS: Config<'static> = Config {
    addresses: None,
    terms: None,
    placeholder: "<requires|see-also|uses-term>",
};

/// contracts/syntax.md "Linked and marked" on `tests/fixtures/mentions-markers` (README there).
#[test]
fn linked_and_marked() {
    let mut want = expect(
        "rules/alpha.md",
        &MARKERS,
        &[
            // The inline marker in the same paragraph marks it.
            (9, 15, "rule-alpha", "rule-beta", A, "rule-beta", Marked),
            // `#terms` requires `rule-beta#limits`: inside `#scope` (T encloses U), equal to
            // T, and inside the file `rule-beta`: linked (their inline markers are redundant).
            (
                11,
                10,
                "rule-alpha#terms",
                "rule-beta#scope",
                A,
                "rule-beta#scope",
                Linked,
            ),
            (
                15,
                7,
                "rule-alpha#terms",
                "rule-beta#limits",
                A,
                "rule-beta#limits",
                Linked,
            ),
            (
                20,
                3,
                "rule-alpha#terms",
                "rule-beta",
                A,
                "rule-beta",
                Linked,
            ),
            // `## Background` has no anchor (the file is the mentioning item); its
            // marker-block line covers its section.
            (25, 19, "rule-alpha", "rule-beta", A, "rule-beta", Marked),
        ],
    );
    want.extend(expect(
        "rules/delta.md",
        &MARKERS,
        &[
            // `#outer` has a soft reference to `rule-beta#scope`, which encloses `#limits`.
            (
                13,
                13,
                "rule-delta#outer",
                "rule-beta#limits",
                A,
                "rule-beta#limits",
                Linked,
            ),
            // The enclosing section's reference links `#inner`'s mentions: of `#limits`
            // (inside the target) and of the file `rule-beta` (the target is inside it).
            (
                18,
                13,
                "rule-delta#inner",
                "rule-beta#limits",
                A,
                "rule-beta#limits",
                Linked,
            ),
            (
                18,
                34,
                "rule-delta#inner",
                "rule-beta",
                A,
                "rule-beta",
                Linked,
            ),
            // A reference to a sibling section does not link.
            (
                24,
                15,
                "rule-delta#sibling",
                "rule-epsilon#two",
                A,
                "rule-epsilon#two",
                Unlinked,
            ),
        ],
    ));
    want.extend(expect(
        "rules/epsilon.md",
        &MARKERS,
        &[
            // The marker-block line names `rule-alpha`, which encloses `#terms`; it covers the
            // section and its subsection.
            (
                16,
                11,
                "rule-epsilon#one",
                "rule-alpha#terms",
                A,
                "rule-alpha#terms",
                Marked,
            ),
            (
                21,
                11,
                "rule-epsilon#one-sub",
                "rule-alpha",
                A,
                "rule-alpha",
                Marked,
            ),
            // The file's `see-also: rule-gamma` links a mention of a section of it.
            (
                21,
                26,
                "rule-epsilon#one-sub",
                "rule-gamma#details",
                A,
                "rule-gamma#details",
                Linked,
            ),
            // An inline marker covers its paragraph only.
            (
                26,
                11,
                "rule-epsilon#two",
                "rule-alpha",
                A,
                "rule-alpha",
                Marked,
            ),
            (
                28,
                11,
                "rule-epsilon#two",
                "rule-alpha",
                A,
                "rule-alpha",
                Unlinked,
            ),
        ],
    ));
    let c = load_fixture("mentions-markers");
    let (got, unused) = all(&c, &c.parse());
    assert_eq!(got, want);
    let u = |path: &str, line, target: &str, reason| UnusedMarker {
        path: RelPath::new(path).unwrap(),
        line,
        target: target.into(),
        scope: MarkerScope::Block,
        reason,
        paths: Vec::new(),
    };
    assert_eq!(
        unused,
        [
            u(
                "rules/alpha.md",
                11,
                "rule-beta#scope",
                UnusedReason::Redundant
            ),
            u(
                "rules/alpha.md",
                15,
                "rule-beta#limits",
                UnusedReason::Redundant
            ),
            u("rules/alpha.md", 20, "rule-beta", UnusedReason::Redundant),
            u(
                "rules/epsilon.md",
                30,
                "rule-dup",
                UnusedReason::AmbiguousTarget
            ),
            u(
                "rules/epsilon.md",
                30,
                "rule-zeta",
                UnusedReason::UnknownTarget
            ),
            u(
                "rules/epsilon.md",
                32,
                "rule-beta",
                UnusedReason::CoversNothing
            ),
        ]
    );
}

/// `plumb mentions` narrowing and counts on the same fixture: a section target includes its
/// subsections; counts cover the scope whatever `all` says.
#[test]
fn narrowing_and_counts() {
    let c = load_fixture("mentions-markers");
    let run = |targets: &[&str], all: bool| {
        let targets: Vec<String> = targets.iter().map(|t| t.to_string()).collect();
        mentions(
            &c,
            &MentionsRequest {
                targets: &targets,
                touched: false,
                all,
            },
        )
        .result
    };
    let r = run(&[], false);
    let at: Vec<(String, u32, u32)> = r
        .entries
        .iter()
        .map(|m| (m.path.to_string(), m.line, m.column))
        .collect();
    assert_eq!(
        at,
        [
            ("rules/delta.md".to_string(), 24, 15),
            ("rules/epsilon.md".to_string(), 28, 11)
        ]
    );
    assert_eq!(
        (r.counts.unlinked, r.counts.linked, r.counts.marked),
        (2, 7, 5)
    );
    assert!(r.unused_markers.is_empty());
    // `rule-epsilon#one` and its subsection `#one-sub`, all statuses.
    let r = run(&["rule-epsilon#one"], true);
    let at: Vec<(u32, u32)> = r.entries.iter().map(|m| (m.line, m.column)).collect();
    assert_eq!(at, [(16, 11), (21, 11), (21, 26)]);
    assert_eq!(
        (r.counts.unlinked, r.counts.linked, r.counts.marked),
        (0, 1, 2)
    );
    // A path narrows to the file; unused markers only in the scope.
    let r = run(&["rules/epsilon.md"], true);
    assert_eq!(r.entries.len(), 5);
    assert_eq!(
        r.unused_markers.iter().map(|u| u.line).collect::<Vec<_>>(),
        [30, 30, 32]
    );
    // Unknown and ambiguous targets are refused.
    let r = run(&["rule-zeta"], false);
    assert_eq!(
        r.refused.as_ref().unwrap().rule.as_str(),
        "ref.unknown-target"
    );
    assert!(r.entries.is_empty());
    let r = run(&["rule-dup"], false);
    assert_eq!(
        r.refused.as_ref().unwrap().rule.as_str(),
        "ref.ambiguous-target"
    );
}

// ---- T033: the inbound scan with prefilter equals the full scan -------------------------

/// For every document of `c`: its file with all sections, and each section alone.
fn check_inbound(name: &str, c: &Corpus, every: usize) {
    let parsed = c.parse();
    let (full, _) = all(c, &parsed);
    let mut sets: Vec<BTreeSet<Address>> = Vec::new();
    for d in parsed.documents.iter().step_by(every) {
        let Some(id) = &d.id else { continue };
        let mut set: BTreeSet<Address> = BTreeSet::new();
        set.insert(Address::file(id));
        for s in &d.sections {
            let a = Address::section(id, &s.anchor);
            sets.push(BTreeSet::from([a.clone()]));
            set.insert(a);
        }
        // 006 US6: entry targets (key and `<id>@<key>` address mentions).
        for e in &d.entries {
            let a = Address::entry(id, &e.key);
            if parsed.graph.node(&a).is_some() {
                sets.push(BTreeSet::from([a.clone()]));
                set.insert(a);
            }
        }
        sets.push(set);
    }
    for targets in sets {
        let want: Vec<(RelPath, u32, u32, Address)> = full
            .iter()
            .filter(|m| targets.contains(&m.target))
            .map(|m| (m.path.clone(), m.line, m.column, m.target.clone()))
            .collect();
        assert_eq!(
            inbound_positions(c, &parsed, &targets),
            want,
            "{name}: {targets:?}"
        );
    }
}

#[test]
fn inbound_equals_full_scan_on_every_fixture() {
    let mut n = 0;
    for (name, c) in common::corpora_with_schema() {
        check_inbound(&name, &c, 1);
        n += 1;
    }
    let terms = layered_files("terms/clean", Some("terms/mentions"));
    check_inbound("terms/clean+terms/mentions", &corpus_from_files(&terms), 1);
    assert!(n > 40, "{n}");
}

/// The post-edit hook's two lists (FR-010) equal the full scan's unlinked mentions: (a) those
/// in the edited file, (b) those elsewhere whose target is one of the file's items (here every
/// item: the file and all its sections), without (a)'s. On every fixture and the `ΝΌΜΟΣ.Α`
/// case (`terms/mentions/rules/sigma-dot.md`).
#[test]
fn post_edit_lists_equal_the_full_scan() {
    let mut cases = common::corpora_with_schema();
    let terms = layered_files("terms/clean", Some("terms/mentions"));
    cases.push((
        "terms/clean+terms/mentions".into(),
        corpus_from_files(&terms),
    ));
    let (mut checked, mut sigma) = (0, false);
    for (name, c) in cases {
        let parsed = c.parse();
        let (full, _) = all(&c, &parsed);
        let unlinked: Vec<&Mention> = full.iter().filter(|m| m.status == Unlinked).collect();
        for d in &parsed.documents {
            let Some(id) = &d.id else { continue };
            let mut items = BTreeSet::from([Address::file(id)]);
            items.extend(d.sections.iter().map(|s| Address::section(id, &s.anchor)));
            let want_out: Vec<Mention> = unlinked
                .iter()
                .filter(|m| m.path == d.path)
                .map(|m| (*m).clone())
                .collect();
            let want_in: Vec<Mention> = unlinked
                .iter()
                .filter(|m| items.contains(&m.target) && !want_out.contains(m))
                .map(|m| (*m).clone())
                .collect();
            let (out, inb) = post_edit(&c, &parsed, &d.path, &items);
            assert_eq!(out, want_out, "{name}: {}", d.path.as_str());
            assert_eq!(inb, want_in, "{name}: {}", d.path.as_str());
            sigma |= inb.iter().any(|m| m.path.as_str() == "rules/sigma-dot.md");
            checked += 1;
        }
    }
    assert!(sigma, "the final-sigma case is compared");
    assert!(checked > 200, "{checked}");
}

/// The T001 corpus (seed 1, 2,000 files, `--mentions`): every 40th document, and the
/// definition documents (their terms need the lowercase prefilter).
#[test]
fn inbound_equals_full_scan_on_the_generated_corpus() {
    let g = plumb_fixtures::with_mentions(1, 2000);
    let mut c = Corpus::new(plumb_core::schema::parse_schema(&g.schema).unwrap());
    for (p, content) in &g.files {
        c.insert_file(RelPath::new(p).unwrap(), content);
    }
    check_inbound("with_mentions(1, 2000)", &c, 40);
    let parsed = c.parse();
    let (full, _) = all(&c, &parsed);
    assert!(
        full.iter().any(|m| m.kind == T),
        "the corpus has term mentions"
    );
    let mut checked = 0;
    for d in parsed.documents.iter().filter(|d| !d.terms.is_empty()) {
        let targets = BTreeSet::from([d.file_address().unwrap()]);
        let want: Vec<_> = full
            .iter()
            .filter(|m| targets.contains(&m.target))
            .map(|m| (m.path.clone(), m.line, m.column, m.target.clone()))
            .collect();
        if want.is_empty() || checked == 5 {
            continue;
        }
        checked += 1;
        assert_eq!(inbound_positions(&c, &parsed, &targets), want);
    }
    assert_eq!(checked, 5);
}

/// 006 T056/T057 (FR-036): the post-edit block's undefined citations equal the full scan's
/// open undefined citations in the edited file, on every fixture; the inbound scan covers
/// `key` mentions (checked above on every fixture, including `numbering` with scopes and case
/// `ignore`, and `onboarding`).
#[test]
fn post_edit_undefined_citations_equal_the_full_scan() {
    let mut checked = 0;
    for (name, c) in common::corpora_with_schema() {
        if c.schema.numberings.is_empty() {
            continue;
        }
        let parsed = c.parse();
        let full = mentions(
            &c,
            &MentionsRequest {
                targets: &[],
                touched: false,
                all: true,
            },
        )
        .result;
        if matches!(name.as_str(), "numbering" | "onboarding") {
            assert!(
                full.entries.iter().any(|m| m.kind == MentionKind::Key),
                "{name}: key mentions"
            );
        }
        for d in &parsed.documents {
            let want: Vec<_> = full
                .undefined
                .iter()
                .filter(|u| {
                    u.path == d.path && u.status == plumb_core::mentions::CitationStatus::Open
                })
                .cloned()
                .collect();
            let got = plumb_core::mentions::post_edit_block(&c, &parsed, &d.path, &BTreeSet::new())
                .undefined;
            assert_eq!(got, want, "{name}: {}", d.path.as_str());
            checked += usize::from(!want.is_empty());
        }
    }
    assert!(checked >= 3, "{checked}");
}
