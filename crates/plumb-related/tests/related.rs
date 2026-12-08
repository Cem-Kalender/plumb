//! 010 T015, T036 (spec US3, FR-030–FR-037, rows R1–R27): `plumb related` on
//! `tests/fixtures/semantic-related/` (README.md locates each row). One test per row, written by
//! hand from the spec table and the planted files; `expected/related.json` and
//! `expected/related-all.json` (hand-written) are checked as a whole by the last tests. Row R28
//! (`related.usage`) is a CLI matter: `crates/plumb/tests/cli_related.rs`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use plumb_core::Corpus;
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_related::rank::{Context, RelatedEntry};
use plumb_related::sections::sections;
use plumb_related::{RelatedAllResult, RelatedResult, related, related_all};
use serde_json::Value;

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

/// The fixture as an in-memory corpus (its `.md` files but README.md and `expected/`, and
/// `plumb.notlinks` read as the advisory reader does), files inserted in `order`.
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
    c.set_notlinks(
        &std::fs::read_to_string(root.join("plumb.notlinks")).unwrap(),
        false,
    );
    c
}

fn corpus() -> Corpus {
    corpus_in(|f| f.sort())
}

/// The whole list of `subject` (no cut).
fn list(c: &Corpus, subject: &str) -> RelatedResult {
    let r = related(c, subject, Some(10_000));
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(
        r.result.refused.is_none(),
        "{subject}: {:?}",
        r.result.refused
    );
    r.result
}

/// The entry of an addressed segment.
fn by_address<'r>(r: &'r RelatedResult, address: &str) -> Option<&'r RelatedEntry> {
    r.entries
        .iter()
        .find(|e| e.candidate.address.as_deref() == Some(address))
}

/// The entry of an unanchored segment.
fn unanchored<'r>(r: &'r RelatedResult, path: &str, line: u32) -> Option<&'r RelatedEntry> {
    r.entries.iter().find(|e| {
        e.candidate.address.is_none()
            && e.candidate.path.as_str() == path
            && e.candidate.lines[0] == line
    })
}

fn paths(r: &RelatedResult) -> BTreeSet<&str> {
    r.entries
        .iter()
        .map(|e| e.candidate.path.as_str())
        .collect()
}

fn reasons<'e>(e: &'e RelatedEntry, family: &str) -> Option<&'e [String]> {
    e.families
        .iter()
        .find(|(n, _)| *n == family)
        .map(|(_, f)| f.reasons.as_slice())
}

fn family_names(e: &RelatedEntry) -> Vec<&'static str> {
    e.families.iter().map(|(n, _)| n).collect()
}

#[test]
fn r01_two_shared_rare_words_listed_with_lexical_reasons() {
    let r = list(&corpus(), "proc-archive");
    let e = by_address(&r, "policy-retention#retention-periods").expect("listed");
    // By contribution: `every` (2 segments) is rarer than `storage` (6), `cold` and `tape` (7
    // each, then word order).
    assert_eq!(
        reasons(e, "lexical").unwrap(),
        ["every", "storage", "cold", "tape"]
    );
}

#[test]
fn r02_one_shared_rare_word_is_no_lexical_evidence() {
    let r = list(&corpus(), "proc-archive");
    assert!(!paths(&r).contains("notes/ledger.md"), "{:?}", paths(&r));
    let r = list(&corpus(), "note-ledger");
    assert!(r.entries.is_empty(), "{:?}", paths(&r));
}

#[test]
fn r03_links_only_file_listed_by_neighbourhood_only() {
    let r = list(&corpus(), "proc-vault");
    let e = by_address(&r, "note-links").expect("listed");
    assert_eq!(family_names(e), ["neighbourhood"]);
    assert_eq!(reasons(e, "neighbourhood").unwrap(), ["reg-vault-act"]);
}

#[test]
fn r04_shared_anchor_name_only_is_not_listed() {
    let c = corpus();
    for (s, other) in [
        ("note-alpha", "notes/beta.md"),
        ("note-beta", "notes/alpha.md"),
    ] {
        let r = list(&c, s);
        assert!(!paths(&r).contains(other), "{s}: {:?}", paths(&r));
    }
}

#[test]
fn r05_candidate_linked_from_the_subject_is_excluded() {
    let r = list(&corpus(), "proc-archive");
    assert!(!paths(&r).contains("policies/backup.md"));
    // proc-archive's excluded entries with evidence: policy-backup (it implements it; shared
    // words cold, storage, tape) and policy-disposal#shredding (R6); policy-media (R7) is
    // counted as not related.
    assert_eq!((r.excluded.linked, r.excluded.notlinked), (2, 1));
    // From the other side the pair is excluded too, counted once.
    let r = list(&corpus(), "policy-backup");
    assert!(!paths(&r).contains("procedures/archive.md"));
    assert_eq!((r.excluded.linked, r.excluded.notlinked), (1, 0));
}

#[test]
fn r06_candidate_section_linking_to_the_subject_is_excluded() {
    let r = list(&corpus(), "proc-archive");
    assert!(by_address(&r, "policy-disposal#shredding").is_none());
    // policy-backup's head segment and the shredding section: both kept out by references.
    assert_eq!(r.excluded.linked, 2);
    // Either direction: from the other side too.
    let r = list(&corpus(), "policy-disposal");
    assert!(by_address(&r, "proc-archive").is_none());
    assert_eq!(r.excluded.linked, 1);
}

#[test]
fn r07_related_record_in_reverse_order_excludes_the_pair() {
    let r = list(&corpus(), "proc-archive");
    assert!(!paths(&r).contains("policies/media.md"));
    assert_eq!(r.excluded.notlinked, 1);
    let r = list(&corpus(), "policy-media");
    assert!(!paths(&r).contains("procedures/archive.md"));
    assert_eq!(r.excluded.notlinked, 1);
}

#[test]
fn r08_boilerplate_in_most_documents_lists_nothing() {
    let c = corpus();
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    let history: Vec<usize> = (0..ctx.segs.len())
        .filter(|&i| ctx.segs[i].heading.as_deref() == Some("Document history"))
        .collect();
    assert_eq!(history.len(), 17);
    assert!(history.iter().all(|&i| ctx.index.boilerplate[i]));
    for w in [
        "reviewed", "yearly", "by", "records", "office", "document", "history",
    ] {
        assert!(!ctx.index.ids.contains_key(w), "{w} is indexed");
    }
    // No subject's list holds a history segment or names one of its words.
    for s in ctx.segs.iter().filter(|s| s.level == 0) {
        let r = list(&c, &s.id);
        for e in &r.entries {
            assert_ne!(e.candidate.heading.as_deref(), Some("Document history"));
            for w in reasons(e, "lexical").unwrap_or_default() {
                assert!(!["reviewed", "yearly", "records", "office"].contains(&w.as_str()));
            }
        }
    }
}

#[test]
fn r09_boilerplate_in_two_documents_is_no_lexical_evidence() {
    let c = corpus();
    let r = list(&c, "note-gamma");
    assert!(!paths(&r).contains("notes/delta.md"), "{:?}", paths(&r));
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    let contact: Vec<usize> = (0..ctx.segs.len())
        .filter(|&i| ctx.segs[i].heading.as_deref() == Some("Contact"))
        .collect();
    assert_eq!(contact.len(), 2);
    assert!(contact.iter().all(|&i| ctx.index.boilerplate[i]));
}

#[test]
fn r10_short_segment_with_two_shared_rare_words_is_listed() {
    let r = list(&corpus(), "proc-archive");
    let e = unanchored(&r, "notes/brief.md", 9).expect("the Pallet segment");
    assert_eq!(e.candidate.heading.as_deref(), Some("Pallet"));
    // `quarterly` (2 segments) before `barcode` (3).
    assert_eq!(reasons(e, "lexical").unwrap(), ["quarterly", "barcode"]);
}

#[test]
fn r11_non_ascii_words_fold() {
    let r = list(&corpus(), "note-pruefung");
    let e = by_address(&r, "note-revision").expect("listed");
    assert_eq!(reasons(e, "lexical").unwrap(), ["bänder", "prüfung"]);
}

#[test]
fn r12_cjk_letter_runs_are_one_word_each() {
    let c = corpus();
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    let a = ctx.segs.iter().find(|s| s.id == "note-cjk-a").unwrap();
    assert_eq!(a.words, ["数据保留政策", "适用于", "所有部门"]);
    let r = list(&c, "note-cjk-a");
    let e = by_address(&r, "note-cjk-b").expect("listed");
    let mut got = reasons(e, "lexical").unwrap().to_vec();
    got.sort();
    assert_eq!(got, ["所有部门", "数据保留政策"]);
}

#[test]
fn r13_unanchored_candidate_has_within_heading_line_and_command() {
    let r = list(&corpus(), "proc-archive");
    let e = unanchored(&r, "policies/retention.md", 14).expect("Offsite copies");
    let c = &e.candidate;
    assert_eq!(c.address, None);
    assert_eq!(c.within.as_deref(), Some("policy-retention"));
    assert_eq!(c.heading.as_deref(), Some("Offsite copies"));
    assert_eq!(c.level, 2);
    assert_eq!(c.lines, [14, 17]);
    assert_eq!(
        c.anchor_command.as_deref(),
        Some("plumb anchor -- policy-retention 'Offsite copies'")
    );
}

#[test]
fn r14_repeated_heading_text_in_within_gives_line() {
    let r = list(&corpus(), "note-hold");
    let e = unanchored(&r, "policies/retention.md", 18).expect("the first Exceptions");
    assert_eq!(
        e.candidate.anchor_command.as_deref(),
        Some("plumb anchor --line 18 -- policy-retention Exceptions")
    );
}

#[test]
fn r15_section_subject_lists_other_segments_of_its_document() {
    let r = list(&corpus(), "policy-retention#retention-periods");
    assert!(
        unanchored(&r, "policies/retention.md", 14).is_some(),
        "Offsite copies"
    );
    // Not its own segment, not the head segment that encloses it.
    assert!(by_address(&r, "policy-retention#retention-periods").is_none());
    assert!(by_address(&r, "policy-retention").is_none());
    assert_eq!(
        r.subject.as_ref().unwrap().address,
        "policy-retention#retention-periods"
    );
}

#[test]
fn r16_an_id_in_prose_is_a_mention_not_words() {
    let c = corpus();
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    let inv = ctx.segs.iter().find(|s| s.id == "note-invoices").unwrap();
    for w in ["rule", "payment", "terms", "e4"] {
        assert!(!inv.words.contains(&w.to_string()), "{w}: {:?}", inv.words);
    }
    // 011 FR-001, FR-003: the mention is a trace left to `plumb mentions`, not evidence: the
    // pair is excluded, and with no evidence left in any family it is not counted either.
    let r = list(&c, "note-invoices");
    assert!(
        by_address(&r, "rule-payment-terms").is_none(),
        "{:?}",
        paths(&r)
    );
    assert!(!paths(&r).contains("rules/payment-terms.md"));
}

#[test]
fn r17_shared_key_is_vocabulary() {
    let r = list(&corpus(), "note-invoices");
    let e = by_address(&r, "note-dunning").expect("listed");
    assert_eq!(reasons(e, "vocabulary").unwrap(), ["E4"]);
}

#[test]
fn r18_hyphen_separates_words() {
    let r = list(&corpus(), "note-invoices");
    let e = by_address(&r, "note-dunning").expect("listed");
    let got: BTreeSet<&str> = reasons(e, "lexical")
        .unwrap()
        .iter()
        .map(String::as_str)
        .collect();
    assert!(got.contains("late") && got.contains("fee"), "{got:?}");
}

#[test]
fn r19_code_frontmatter_and_markers_are_not_indexed() {
    let c = corpus();
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    let words: BTreeSet<&str> = ctx
        .segs
        .iter()
        .filter(|s| s.id == "note-code")
        .flat_map(|s| s.words.iter().map(String::as_str))
        .collect();
    assert_eq!(
        words,
        BTreeSet::from(["plain", "words", "only", "tank", "glass"])
    );
    let r = list(&c, "note-walrus");
    assert!(!paths(&r).contains("notes/code.md"));
}

#[test]
fn r20_link_text_is_words_destination_is_not() {
    let c = corpus();
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    let head = ctx
        .segs
        .iter()
        .find(|s| s.id == "policy-retention" && s.level == 0)
        .unwrap();
    assert_eq!(
        head.words,
        [
            "retention",
            "rules",
            "for",
            "tape",
            "media",
            "see",
            "cold",
            "storage",
            "guidance"
        ]
    );
}

#[test]
fn r21_unmet_min_constraint_is_schema_score_two() {
    let r = list(&corpus(), "chk-onboarding");
    let e = by_address(&r, "std-security").expect("listed");
    let (name, f) = e.families.iter().next().unwrap();
    assert_eq!(name, "schema");
    assert_eq!(f.score, "2.000000");
    assert_eq!(
        f.reasons,
        ["checklist → standard min 1 implements: chk-onboarding has 0"]
    );
}

/// R29: a met `min` constraint (chk-access implements std-crypto) gives no schema evidence,
/// in either direction; the unmet one of chk-onboarding still does, for every standard.
#[test]
fn r29_met_min_constraint_gives_no_schema_evidence() {
    let c = corpus();
    let r = list(&c, "chk-access");
    assert!(by_address(&r, "std-security").is_none(), "{:?}", paths(&r));
    assert!(r.entries.is_empty(), "{:?}", paths(&r));
    // std-crypto is linked from chk-access, but without evidence it is not counted.
    assert_eq!((r.excluded.linked, r.excluded.notlinked), (0, 0));
    let r = list(&c, "std-security");
    assert!(by_address(&r, "chk-access").is_none(), "{:?}", paths(&r));
    let r = list(&c, "chk-onboarding");
    let got: Vec<(&str, Vec<&str>)> = r
        .entries
        .iter()
        .map(|e| (e.candidate.address.as_deref().unwrap(), family_names(e)))
        .collect();
    assert_eq!(
        got,
        [
            ("std-crypto", vec!["schema"]),
            ("std-security", vec!["schema"])
        ]
    );
}

/// R30: an unanchored heading without an ASCII name: no command that `plumb anchor` would
/// refuse; `anchor_name_required` instead.
#[test]
fn r30_heading_without_ascii_name_requires_a_name() {
    let r = list(&corpus(), "note-kranich");
    let e = unanchored(&r, "notes/archiv.md", 9).expect("the Übersicht segment");
    assert_eq!(e.candidate.heading.as_deref(), Some("Übersicht"));
    assert_eq!(e.candidate.within.as_deref(), Some("note-archiv"));
    let v = serde_json::to_value(&e.candidate).unwrap();
    assert_eq!(v["anchor_command"], Value::Null);
    assert_eq!(v["anchor_name_required"], true);
    // An ASCII heading keeps its command and has no `anchor_name_required`.
    let r = list(&corpus(), "proc-archive");
    let e = unanchored(&r, "policies/retention.md", 14).expect("Offsite copies");
    let v = serde_json::to_value(&e.candidate).unwrap();
    assert!(v.get("anchor_name_required").is_none(), "{v}");
}

/// R31: a reference to an entry counts as a reference to its owning section (FR-031): the pair
/// is excluded from both sides, counted in `excluded.linked`, and absent from `--all`.
#[test]
fn r31_entry_reference_excludes_the_pair_from_both_sides() {
    let c = corpus();
    let r = list(&c, "note-sluice");
    assert!(
        by_address(&r, "note-decisions#log").is_none(),
        "{:?}",
        paths(&r)
    );
    assert!(!paths(&r).contains("notes/decisions.md"), "{:?}", paths(&r));
    // R32, the reviewer's case: sluice shares "decision register" with the decisions head,
    // which encloses the entry; the head and #log are excluded.
    assert_eq!((r.excluded.linked, r.excluded.notlinked), (2, 0));
    for subject in ["note-decisions", "note-decisions#log"] {
        let r = list(&c, subject);
        assert!(
            !paths(&r).contains("notes/sluice.md"),
            "{subject}: {:?}",
            paths(&r)
        );
        assert_eq!(
            (r.excluded.linked, r.excluded.notlinked),
            (1, 0),
            "{subject}"
        );
    }
    let all = related_all(&c, Some(1000)).result;
    assert!(!all.pairs.iter().any(|p| {
        let k = [p.subject.path.as_str(), p.candidate.path.as_str()];
        k.contains(&"notes/sluice.md") && k.contains(&"notes/decisions.md")
    }));
}

/// FR-032: the lexical family's own score is BM25 as specified (k1 = 1.2, b = 0.75, IDF
/// `ln(1 + (N − df + 0.5)/(df + 0.5))`). Values computed independently from the fixture's
/// words (N = 79 segments, avgdl = 391/79; 72 and 363/72 before 010 US4 added note-quay and
/// note-wharf) by a separate script, not by this code.
#[test]
fn lexical_scores_are_bm25_by_the_formula() {
    let c = corpus();
    let score = |subject: &str, e: Option<&RelatedEntry>| -> String {
        let e = e.unwrap_or_else(|| panic!("{subject}"));
        e.families.lexical.as_ref().unwrap().score.clone()
    };
    let hold = list(&c, "note-hold");
    assert_eq!(
        score("hold", unanchored(&hold, "policies/retention.md", 18)),
        "6.902584"
    );
    let a = list(&c, "proc-archive");
    assert_eq!(
        score("brief", unanchored(&a, "notes/brief.md", 9)),
        "7.861722"
    );
    assert_eq!(
        score(
            "periods",
            by_address(&a, "policy-retention#retention-periods")
        ),
        "7.555910"
    );
    assert_eq!(
        score("head", by_address(&a, "policy-retention")),
        "5.427360"
    );
    assert_eq!(
        score("offsite", unanchored(&a, "policies/retention.md", 14)),
        "2.991112"
    );
}

/// FR-033: a constraint gives its evidence once (2), also when both ends have the same type.
#[test]
fn same_type_constraint_counts_once() {
    let schema = plumb_core::schema::parse_schema(
        "schema_version = 1\n\n[doc_types.rule]\ndescription = \"A rule.\"\nid_prefix = \"rule\"\ndir = \"rules\"\n[doc_types.rule.fields.title]\ndescription = \"Title.\"\nrequired = true\nkind = \"string\"\n\n[ref_types.requires]\ndescription = \"Needs.\"\nclass = \"hard\"\n\n[[constraints]]\ndescription = \"Every rule requires a rule.\"\nfrom = \"rule\"\nto = \"rule\"\nselector = \"requires\"\nmin = 1\n",
    )
    .unwrap();
    let mut c = Corpus::new(schema);
    for (path, id) in [("rules/a.md", "rule-a"), ("rules/b.md", "rule-b")] {
        c.insert_file(
            RelPath::new(path).unwrap(),
            &format!("---\nid: {id}\ntype: rule\ntitle: T\n---\n\nText.\n"),
        );
    }
    let r = list(&c, "rule-a");
    let e = by_address(&r, "rule-b").expect("listed");
    let f = e.families.schema.as_ref().expect("schema evidence");
    assert_eq!(f.score, "2.000000");
    assert_eq!(f.reasons, ["rule → rule min 1 requires: rule-a has 0"]);
}

/// R32 (FR-031): a link B#x → A excludes, for subject A, B#x and B's head (B contains B#x),
/// but not B's sibling section B#y, which may need its own link; subject B excludes every
/// segment of A; subject B#y lists A.
#[test]
fn r32_section_link_excludes_by_containment_on_both_sides() {
    let c = corpus();
    let r = list(&c, "note-barge");
    assert!(
        by_address(&r, "note-canal").is_none(),
        "head: {:?}",
        paths(&r)
    );
    assert!(by_address(&r, "note-canal#locks").is_none());
    let e = by_address(&r, "note-canal#moorings").expect("the sibling is listed");
    assert_eq!(reasons(e, "lexical").map(<[String]>::len), Some(2));
    assert_eq!((r.excluded.linked, r.excluded.notlinked), (2, 0));
    let r = list(&c, "note-canal");
    assert!(!paths(&r).contains("notes/barge.md"), "{:?}", paths(&r));
    assert_eq!((r.excluded.linked, r.excluded.notlinked), (1, 0));
    let r = list(&c, "note-canal#locks");
    assert!(by_address(&r, "note-barge").is_none());
    // Barge's one segment shares "towpath" and "mooring" with Locks.
    assert_eq!((r.excluded.linked, r.excluded.notlinked), (1, 0));
    let r = list(&c, "note-canal#moorings");
    assert!(by_address(&r, "note-barge").is_some(), "{:?}", paths(&r));
    // Moorings is in no containment relation with Locks, the link's end: nothing excluded.
    assert_eq!((r.excluded.linked, r.excluded.notlinked), (0, 0));
}

/// R33 (FR-037): `--all` leaves out a document pair with any link between their nodes, even
/// when other sections of the two share words (canal#moorings and barge).
#[test]
fn r33_all_omits_a_pair_linked_at_section_level() {
    let all = related_all(&corpus(), Some(1000)).result;
    assert!(!all.pairs.iter().any(|p| {
        let k = [p.subject.path.as_str(), p.candidate.path.as_str()];
        k.contains(&"notes/barge.md") && k.contains(&"notes/canal.md")
    }));
}

/// R33 on the 006 entries fixture: `rule-logging#scope` references `register-standards#std-1`
/// and `register-decisions@ADR-3` references `rule-logging`; `--all` lists neither pair.
#[test]
fn r33_entries_fixture_all_omits_linked_pairs() {
    let root = fixture().join("../entries");
    let schema = parse_schema(&std::fs::read_to_string(root.join("plumb.toml")).unwrap()).unwrap();
    let mut c = Corpus::new(schema);
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    for rel in files {
        if rel.ends_with(".md") && rel != "README.md" && !rel.starts_with("expected/") {
            let text = std::fs::read_to_string(root.join(&rel)).unwrap();
            c.insert_file(RelPath::new(&rel).unwrap(), &text);
        }
    }
    let all = related_all(&c, Some(1000)).result;
    for (a, b) in [
        ("rules/logging.md", "docs/decisions.md"),
        ("rules/logging.md", "docs/standards.md"),
    ] {
        assert!(
            !all.pairs.iter().any(|p| {
                let k = [p.subject.path.as_str(), p.candidate.path.as_str()];
                k.contains(&a) && k.contains(&b)
            }),
            "{a} {b}"
        );
    }
}

/// FR-033: evidence lands on the smallest segment holding the node: `D3`, an entry of
/// note-decisions#log, lies in the unanchored `### Pending` (line 17), so the vocabulary
/// evidence of note-ferry's citation goes to that segment, not to the Log segment. 011 FR-001:
/// the citation is an unlinked mention of the entry, so the pair is excluded by the same node
/// rule (the entry counts as the node of the segment holding it, `note-decisions#log`) and
/// counted once, as the Pending segment with that evidence. 011 T008: a reference to the entry
/// keeps the rule under test with evidence that is no mention (below).
#[test]
fn evidence_lands_on_the_smallest_segment() {
    let r = list(&corpus(), "note-ferry");
    assert!(
        unanchored(&r, "notes/decisions.md", 17).is_none(),
        "{:?}",
        paths(&r)
    );
    assert!(!paths(&r).contains("notes/decisions.md"));
    assert_eq!(
        (
            r.excluded.linked,
            r.excluded.notlinked,
            r.excluded.mentioned
        ),
        (0, 0, 1)
    );
    // 011 T008 (research R1): the same FR-033 rule with evidence that is no mention. A
    // reference can only be declared in a heading's marker block, and an unanchored heading's
    // markers are ignored (`anchor.required`), so no declaration line lies in Pending with
    // another node; the raw end in Pending is a reference *target*: the entry `D3`. On an
    // in-memory copy, a third note, note-dredge, references note-walrus and
    // `note-decisions@D3` and names neither in its text. For subject note-walrus the
    // co-citation evidence (source `note-dredge#survey`) lands on the Pending segment (the
    // smallest segment holding the entry), whose node is `note-decisions#log`, and not on the
    // Log segment.
    let mut c = corpus();
    c.insert_file(
        RelPath::new("notes/dredge.md").unwrap(),
        "---\nid: note-dredge\ntype: note\ntitle: Dredge\n---\n\nHarbour silt survey.\n\n\
         ## Survey\n<!-- plumb:anchor survey -->\n<!-- plumb:see-also note-walrus -->\n\
         <!-- plumb:see-also note-decisions@D3 -->\n\nSilt depth readings.\n",
    );
    let r = list(&c, "note-walrus");
    let e = unanchored(&r, "notes/decisions.md", 17).unwrap_or_else(|| panic!("{:?}", paths(&r)));
    assert_eq!(e.candidate.within.as_deref(), Some("note-decisions#log"));
    assert_eq!(reasons(e, "neighbourhood").unwrap(), ["note-dredge#survey"]);
    assert!(by_address(&r, "note-decisions#log").is_none());
    // The defining side of `D3`: the key is in the Pending segment's signals, not in Log's.
    let s = sections(&corpus(), &["note-decisions"]);
    assert!(s.errors.is_empty(), "{:?}", s.errors);
    let keys = |line: u32| -> Vec<String> {
        s.result
            .segments
            .iter()
            .find(|g| g.segment.lines[0] == line)
            .unwrap_or_else(|| panic!("no segment at line {line}"))
            .signals
            .keys
            .clone()
    };
    assert_eq!(keys(17), ["D3"]);
    assert_eq!(keys(9), ["D1", "D2"]);
}

#[test]
fn r22_subject_without_prose_or_structure_has_an_empty_list() {
    let r = list(&corpus(), "note-empty");
    assert!(r.entries.is_empty());
    assert_eq!(
        (r.excluded.linked, r.excluded.notlinked, r.omitted),
        (0, 0, 0)
    );
}

#[test]
fn r23_equal_scores_order_by_path_then_line() {
    let r = list(&corpus(), "proc-vault");
    let got: Vec<(&str, &str)> = r
        .entries
        .iter()
        .map(|e| (e.candidate.path.as_str(), e.score.as_str()))
        .collect();
    // neighbourhood #1 and lexical #1: both 1/61.
    assert_eq!(
        got,
        [
            ("notes/links.md", "0.016393"),
            ("notes/vault-log.md", "0.016393")
        ]
    );
    // And everywhere: equal printed scores are in (path, line) order.
    let c = corpus();
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    for s in ctx.segs.iter().filter(|s| s.level == 0) {
        let r = list(&c, &s.id);
        for w in r.entries.windows(2) {
            if w[0].score == w[1].score {
                let k = |e: &RelatedEntry| (e.candidate.path.clone(), e.candidate.lines[0]);
                assert!(k(&w[0]) < k(&w[1]), "{}: {:?}", s.id, (k(&w[0]), k(&w[1])));
            }
        }
    }
}

#[test]
fn r24_file_without_usable_id_is_no_subject() {
    let c = corpus();
    for arg in [
        "notes/scratch.md",
        "note-nothing",
        "policy-retention#nowhere",
        "notes/missing.md",
    ] {
        let r = related(&c, arg, None);
        let x = r.result.refused.as_ref().expect(arg);
        assert_eq!(x.rule, "related.no-subject", "{arg}");
        assert_eq!(x.value, arg);
        assert!(r.result.entries.is_empty() && r.result.subject.is_none());
    }
}

/// The JSON of every subject's list and of `--all`.
fn everything(c: &Corpus) -> String {
    let parsed = c.parse();
    let ctx = Context::build(c, &parsed);
    let mut out = String::new();
    for s in ctx.segs.iter().filter(|s| s.address.is_some()) {
        let a = s.address.as_ref().unwrap().to_string();
        out.push_str(&serde_json::to_string(&related(c, &a, None).result).unwrap());
        out.push('\n');
    }
    out.push_str(&serde_json::to_string(&related_all(c, Some(1000)).result).unwrap());
    out
}

#[test]
fn r25_byte_identical_across_threads_and_file_orders() {
    let pool = |n: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap()
    };
    let base = pool(1).install(|| everything(&corpus()));
    let reversed = pool(8).install(|| {
        everything(&corpus_in(|f| {
            f.sort();
            f.reverse();
        }))
    });
    assert_eq!(base, reversed);
    let shuffled = pool(8).install(|| {
        everything(&corpus_in(|f| {
            f.sort_by_key(|p| p.bytes().rev().collect::<Vec<u8>>());
        }))
    });
    assert_eq!(base, shuffled);
    let again = pool(1).install(|| everything(&corpus()));
    assert_eq!(base, again);
}

#[test]
fn r26_all_lists_each_document_pair_once_with_the_higher_score() {
    let c = corpus();
    let all = related_all(&c, Some(1000)).result;
    let key = |p: &plumb_related::rank::RelatedPair| {
        let mut k = [p.subject.path.to_string(), p.candidate.path.to_string()];
        k.sort();
        k
    };
    let keys: Vec<[String; 2]> = all.pairs.iter().map(key).collect();
    let unique: BTreeSet<&[String; 2]> = keys.iter().collect();
    assert_eq!(unique.len(), keys.len(), "a pair is listed twice");
    // proc-archive lists policy-retention's sections, policy-retention lists proc-archive:
    // one pair, the higher of the two sides' best entries.
    let p = all
        .pairs
        .iter()
        .find(|p| key(p) == ["policies/retention.md", "procedures/archive.md"])
        .expect("the pair");
    let best_of = |subject: &str, other: &str| {
        list(&c, subject)
            .entries
            .iter()
            .filter(|e| e.candidate.path.as_str() == other)
            .map(|e| e.score.parse::<f64>().unwrap())
            .fold(0.0, f64::max)
    };
    let a = best_of("proc-archive", "policies/retention.md");
    let b = best_of("policy-retention", "procedures/archive.md");
    assert!(a > 0.0 && b > 0.0);
    assert_eq!(p.score.parse::<f64>().unwrap(), a.max(b));
    let winner = if a >= b {
        "procedures/archive.md"
    } else {
        "policies/retention.md"
    };
    assert_eq!(p.subject.path.as_str(), winner);
    // The winning entry equals that entry in the single-subject list.
    let single = list(&c, &p.subject.id);
    let e = single
        .entries
        .iter()
        .find(|e| e.candidate == p.candidate)
        .expect("the same entry");
    assert_eq!((&e.score, &e.families), (&p.score, &p.families));
    // A tie: note-dunning and note-invoices list each other equally; the subject path sorting
    // first wins.
    let p = all
        .pairs
        .iter()
        .find(|p| key(p) == ["notes/dunning.md", "notes/invoices.md"])
        .expect("the pair");
    assert_eq!(p.subject.path.as_str(), "notes/dunning.md");
    assert_eq!(p.subject.lines[0], 1);
}

#[test]
fn r27_all_omits_linked_and_rejected_pairs() {
    let all = related_all(&corpus(), Some(1000)).result;
    for (a, b) in [
        ("policies/backup.md", "procedures/archive.md"),
        ("policies/disposal.md", "procedures/archive.md"),
        ("policies/media.md", "procedures/archive.md"),
    ] {
        assert!(
            !all.pairs.iter().any(|p| {
                let k = [p.subject.path.as_str(), p.candidate.path.as_str()];
                k == [a, b] || k == [b, a]
            }),
            "{a} {b}"
        );
    }
    // R27 pairs (4 linked, 2 not related), R31 (sluice: decisions' head and #log;
    // decisions: sluice), R32 (barge: canal's head and #locks; canal: barge), and the US4 row
    // wharf: quay#sources. 011 FR-003: quay's linked candidates (wharf's head and #crane) had
    // only `mention` evidence (their linked path mentions), so they are no longer counted.
    assert_eq!((all.excluded.linked, all.excluded.notlinked), (11, 2));
}

/// The families of an entry as `expected/related.json` writes them (lexical reasons sorted).
fn families_json(e: &RelatedEntry) -> Value {
    let mut m = serde_json::Map::new();
    for (name, f) in e.families.iter() {
        let mut r = f.reasons.clone();
        if name == "lexical" {
            r.sort();
        }
        m.insert(name.to_string(), Value::from(r));
    }
    Value::Object(m)
}

#[test]
fn expected_lists_match_the_hand_written_file() {
    let c = corpus();
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture().join("expected/related.json")).unwrap(),
    )
    .unwrap();
    let subjects: Vec<&String> = want
        .as_object()
        .unwrap()
        .keys()
        .filter(|k| !k.starts_with('_'))
        .collect();
    // Every document with an ID is a subject of the file.
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    let docs: BTreeSet<&str> = ctx
        .segs
        .iter()
        .filter(|s| s.level == 0)
        .map(|s| s.id.as_str())
        .collect();
    for d in &docs {
        assert!(
            want.get(*d).is_some(),
            "{d} missing from expected/related.json"
        );
    }
    for s in subjects {
        let r = list(&c, s);
        let mut got: Vec<Value> = r
            .entries
            .iter()
            .map(|e| {
                let mut o = serde_json::Map::new();
                o.insert("path".into(), Value::from(e.candidate.path.as_str()));
                match &e.candidate.address {
                    Some(a) => {
                        o.insert("address".into(), Value::from(a.as_str()));
                    }
                    None => {
                        o.insert("within".into(), Value::from(e.candidate.within.clone()));
                        o.insert("heading".into(), Value::from(e.candidate.heading.clone()));
                        o.insert("line".into(), Value::from(e.candidate.lines[0]));
                    }
                }
                o.insert("families".into(), families_json(e));
                Value::Object(o)
            })
            .collect();
        let mut expected = want[s.as_str()]["entries"].as_array().unwrap().clone();
        let k = |v: &Value| v.to_string();
        got.sort_by_key(k);
        expected.sort_by_key(k);
        assert_eq!(got, expected, "{s}");
        assert_eq!(
            serde_json::to_value(r.excluded).unwrap(),
            want[s.as_str()]["excluded"],
            "{s}"
        );
    }
}

#[test]
fn expected_pairs_match_the_hand_written_file() {
    let all: RelatedAllResult = related_all(&corpus(), Some(1000)).result;
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture().join("expected/related-all.json")).unwrap(),
    )
    .unwrap();
    let mut got: Vec<Value> = all
        .pairs
        .iter()
        .map(|p| {
            let mut k = [p.subject.path.to_string(), p.candidate.path.to_string()];
            k.sort();
            Value::from(k.to_vec())
        })
        .collect();
    got.sort_by_key(|v| v.to_string());
    assert_eq!(Value::from(got), want["pairs"]);
    assert_eq!(
        serde_json::to_value(all.excluded).unwrap(),
        want["excluded"]
    );
    for w in want["winners"].as_array().unwrap() {
        let s = w["subject"].as_str().unwrap();
        let cand = w["candidate"].as_str().unwrap();
        assert!(
            all.pairs
                .iter()
                .any(|p| p.subject.path.as_str() == s
                    && p.candidate.address.as_deref() == Some(cand)),
            "{w}"
        );
    }
    // Sorted by score, then the lower end's (path, line), then the higher end's.
    for w in all.pairs.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let sa: f64 = a.score.parse().unwrap();
        let sb: f64 = b.score.parse().unwrap();
        assert!(sa >= sb);
        if a.score == b.score {
            let ends = |p: &plumb_related::rank::RelatedPair| {
                let s = (p.subject.path.to_string(), 1u32);
                let c = (p.candidate.path.to_string(), p.candidate.lines[0]);
                (s.clone().min(c.clone()), s.max(c))
            };
            assert!(ends(a) <= ends(b), "{:?} {:?}", ends(a), ends(b));
        }
    }
}

#[test]
fn limit_cuts_and_counts_omitted() {
    let c = corpus();
    let full = list(&c, "proc-archive");
    assert_eq!(full.entries.len(), 4);
    let r = related(&c, "proc-archive", Some(1)).result;
    assert_eq!(r.entries.len(), 1);
    assert_eq!(r.omitted, 3);
    assert_eq!(r.entries[0], full.entries[0]);
    let all = related_all(&c, Some(5)).result;
    // 18 pairs (expected/related-all.json).
    assert_eq!((all.pairs.len(), all.omitted), (5, 13));
    assert!(all.all);
}

/// R34 (FR-032, owner 2026-12-08): shared words that are not distinctive (df² > N, yet not stop
/// words) make no candidate; with one distinctive shared word more, the candidate is listed and
/// the common words add to its score. Nine one-segment notes (N = 9: distinctive means df ≤ 3,
/// stop word df ≥ 5); `ledger` and `quill` are in four (16 > 9), `marten` in two.
#[test]
fn r34_only_non_distinctive_shared_words_is_no_lexical_evidence() {
    let root = fixture();
    let schema = parse_schema(&std::fs::read_to_string(root.join("plumb.toml")).unwrap()).unwrap();
    let mut c = Corpus::new(schema);
    let notes = [
        ("subject", "Ledger quill marten."),
        ("common", "Ledger quill heron."),
        ("common2", "Quill ledger wren."),
        ("distinct", "Marten ledger quill otter."),
        ("f1", "Anvil brook."),
        ("f2", "Cobalt drum."),
        ("f3", "Ember flute."),
        ("f4", "Garnet harp."),
        ("f5", "Iris jetty."),
    ];
    for (name, prose) in notes {
        let text = format!("---\nid: note-{name}\ntype: note\ntitle: {name}\n---\n\n{prose}\n");
        c.insert_file(RelPath::new(&format!("notes/{name}.md")).unwrap(), &text);
    }
    let r = list(&c, "note-subject");
    assert_eq!(
        paths(&r),
        BTreeSet::from(["notes/distinct.md"]),
        "{:#?}",
        r.entries
    );
    let e = by_address(&r, "note-distinct").unwrap();
    assert_eq!(family_names(e), ["lexical"]);
    assert_eq!(
        reasons(e, "lexical").unwrap(),
        ["marten", "ledger", "quill"]
    );
}
