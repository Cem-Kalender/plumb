//! 012 T010 (US1; spec FR-002, rows D13 and D25; later stories add H23, K18, K23 and PA22):
//! records by containment and `plumb related` on
//! `tests/fixtures/ab012-anchor` with `note-quay` sharing rare words with `## Crossing` (its
//! line 7 rewritten). Written by hand from the spec table; plumb-core cannot depend on
//! plumb-related, so the rows live here.

use std::collections::BTreeMap;
use std::path::Path;

use plumb_core::Corpus;
use plumb_core::edit::anchor::{AnchorRequest, anchor};
use plumb_core::mentions::MentionStatus;
use plumb_core::model::{Address, RelPath};
use plumb_core::schema::parse_schema;
use plumb_related::rank::Context;
use plumb_related::{RelatedResult, related};

fn fixture() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ab012-anchor")
}

/// The fixture with `note-quay` sharing the words of `## Crossing` ("Boarding", "timetable"),
/// and `notlinks` as `plumb.notlinks`.
fn kb(notlinks: &[&str]) -> Corpus {
    let root = fixture();
    let schema = parse_schema(&std::fs::read_to_string(root.join("plumb.toml")).unwrap()).unwrap();
    let mut c = Corpus::new(schema);
    let mut files: BTreeMap<&str, String> = BTreeMap::new();
    for p in [
        "notes/ferry.md",
        "notes/quay.md",
        "notes/pier.md",
        "regs/decisions.md",
    ] {
        files.insert(p, std::fs::read_to_string(root.join(p)).unwrap());
    }
    let quay = files.get_mut("notes/quay.md").unwrap();
    assert!(quay.contains("The quay opens at six.\n"));
    *quay = quay.replace(
        "The quay opens at six.\n",
        "Boarding and the old timetable wait for the harbour master.\n",
    );
    for (p, t) in files {
        c.insert_file(RelPath::new(p).unwrap(), &t);
    }
    let mut text = String::from("{\"plumb_notlinks\":1}\n");
    for l in notlinks {
        text.push_str(l);
        text.push('\n');
    }
    c.set_notlinks(&text, false);
    c
}

/// `plumb anchor note-ferry Crossing`, applied.
fn anchor_crossing(c: &Corpus) -> Corpus {
    let run = anchor(
        c,
        &AnchorRequest {
            scope: "note-ferry",
            heading: "Crossing",
            ..AnchorRequest::default()
        },
    );
    assert!(run.result.refused.is_none(), "{:?}", run.result.refused);
    run.plan.apply(c)
}

fn list(c: &Corpus, subject: &str) -> RelatedResult {
    let r = related(c, subject, Some(10_000));
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(r.result.refused.is_none(), "{:?}", r.result.refused);
    r.result
}

fn quay_entries(r: &RelatedResult) -> usize {
    r.entries
        .iter()
        .filter(|e| e.candidate.path.as_str() == "notes/quay.md")
        .count()
}

/// D13: a `related` record of the documents excludes `note-quay` from the new section's
/// candidates, counted in `excluded.notlinked`, as for `note-ferry` before the anchor.
#[test]
fn d13_related_record_survives_anchor() {
    let c = kb(&[r#"{"from":"note-ferry","to":"note-quay","reason":"r","kind":"related"}"#]);
    let before = list(&c, "note-ferry");
    assert_eq!(quay_entries(&before), 0, "{:?}", before.entries);
    assert!(before.excluded.notlinked >= 1, "{:?}", before.excluded);
    let after = anchor_crossing(&c);
    let r = list(&after, "note-ferry#crossing");
    assert_eq!(quay_entries(&r), 0, "{:?}", r.entries);
    assert_eq!(
        r.excluded.notlinked, before.excluded.notlinked,
        "{:?}",
        r.excluded
    );
}

/// D25: D1's record (`note-ferry`, `note-quay`, `note-quay`) dismisses the occurrence under the
/// new section, so it is no evidence (011 FR-002): no mention pair, and `note-quay` is listed.
#[test]
fn d25_dismissed_by_containment_excludes_nothing() {
    let c = kb(&[r#"{"from":"note-ferry","to":"note-quay","text":"note-quay","reason":"r"}"#]);
    let after = anchor_crossing(&c);
    let parsed = after.parse();
    let statuses: Vec<MentionStatus> = plumb_core::mentions::all(&after, &parsed)
        .0
        .into_iter()
        .filter(|m| m.source.as_str() == "note-ferry#crossing" && m.target.as_str() == "note-quay")
        .map(|m| m.status)
        .collect();
    assert_eq!(statuses, [MentionStatus::Dismissed]);
    let ctx = Context::build(&after, &parsed);
    let crossing = Address::parse("note-ferry#crossing").unwrap();
    let quay = Address::parse("note-quay").unwrap();
    let pairs = ctx.signals.mentioned.get(&crossing);
    assert!(
        pairs.is_none_or(|p| !p.contains(&quay)),
        "{:?}",
        ctx.signals.mentioned
    );
    let r = list(&after, "note-ferry#crossing");
    assert!(quay_entries(&r) >= 1, "{:?} {:?}", r.entries, r.excluded);
}

/// The `ab012-titles` fixture (012 US2), with `tail` appended to its plumb.toml (`[mentions]` is
/// its last table).
fn titles(tail: &str) -> Corpus {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ab012-titles");
    let mut toml = std::fs::read_to_string(root.join("plumb.toml")).unwrap();
    toml.push_str(tail);
    let mut c = Corpus::new(parse_schema(&toml).unwrap());
    for dir in ["notes", "regs"] {
        let mut names: Vec<_> = std::fs::read_dir(root.join(dir))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        for n in names {
            let text = std::fs::read_to_string(root.join(dir).join(&n)).unwrap();
            c.insert_file(RelPath::new(&format!("{dir}/{n}")).unwrap(), &text);
        }
    }
    c
}

/// The documents `item` is paired with in `Signals.mentioned` (either direction).
fn mentioned_with(c: &Corpus, item: &str) -> Vec<String> {
    let parsed = c.parse();
    let ctx = Context::build(c, &parsed);
    let a = Address::parse(item).unwrap();
    let mut out: Vec<String> = ctx
        .signals
        .mentioned
        .get(&a)
        .into_iter()
        .flatten()
        .map(|b| b.as_str().to_string())
        .collect();
    for (b, set) in &ctx.signals.mentioned {
        if set.contains(&a) {
            out.push(b.as_str().to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// H23 (spec FR-010, FR-012 with 011 FR-002): a title two headings have, once anchored, and a
/// quiet name make no name mentions, so they exclude no document from `plumb related` (0.1.9: the
/// name mentions of `Requirements` paired `note-a#requirements` with its 5 notes).
#[test]
fn h23_shared_title_and_quiet_name_exclude_nothing() {
    let c = titles("");
    let run = anchor(
        &c,
        &AnchorRequest {
            scope: "note-a",
            heading: "Requirements",
            ..AnchorRequest::default()
        },
    );
    assert!(run.result.refused.is_none(), "{:?}", run.result.refused);
    let after = run.plan.apply(&c);
    let notes = ["note-c", "note-d", "note-e", "note-f", "note-g"];
    let paired = mentioned_with(&after, "note-a#requirements");
    assert!(
        notes.iter().all(|n| !paired.iter().any(|p| p == n)),
        "{paired:?}"
    );
    // H13's setting: `Layout` is quiet, so `note-a#layout` is paired with none of H10's 4.
    let layout_docs = ["note-d", "note-e", "note-g", "note-h"];
    let loud = mentioned_with(&titles(""), "note-a#layout");
    assert!(
        layout_docs.iter().all(|n| loud.iter().any(|p| p == n)),
        "{loud:?}"
    );
    let quiet = mentioned_with(&titles("quiet_names = [\"Layout\"]\n"), "note-a#layout");
    assert!(
        layout_docs.iter().all(|n| !quiet.iter().any(|p| p == n)),
        "{quiet:?}"
    );
    let r = list(&titles("quiet_names = [\"Layout\"]\n"), "note-a#layout");
    assert_eq!(r.excluded.mentioned, 0, "{:?}", r.excluded);
}

/// The `ab012-keys` fixture (012 US3), with `edits` applied as (path, from, to), each `from`
/// occurring exactly once.
fn keys(edits: &[(&str, &str, &str)]) -> Corpus {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ab012-keys");
    let toml = std::fs::read_to_string(root.join("plumb.toml")).unwrap();
    let mut c = Corpus::new(parse_schema(&toml).unwrap());
    for dir in ["notes", "regs"] {
        let mut names: Vec<_> = std::fs::read_dir(root.join(dir))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        for n in names {
            let path = format!("{dir}/{n}");
            let mut text = std::fs::read_to_string(root.join(dir).join(&n)).unwrap();
            for (p, from, to) in edits {
                if *p == path {
                    assert_eq!(text.matches(from).count(), 1, "{p}: {from:?}");
                    text = text.replacen(from, to, 1);
                }
            }
            c.insert_file(RelPath::new(&path).unwrap(), &text);
        }
    }
    c
}

/// The segments citing or defining the vocabulary key `key`, as the paths of their documents.
fn key_citers(c: &Corpus, key: &str) -> Vec<String> {
    let parsed = c.parse();
    let ctx = Context::build(c, &parsed);
    let s = &ctx.signals;
    let Some(i) = (0..s.item_names.len()).find(|&i| s.item_is_key[i] && s.item_names[i] == key)
    else {
        return Vec::new();
    };
    let mut out: Vec<String> = s.item_segs[i]
        .iter()
        .map(|&seg| ctx.segs[seg as usize].path.as_str().to_string())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// K18 (spec FR-024): `note-plan`'s local label `B1` is no vocabulary citation of `B1`;
/// `note-other`'s citation and `reg-dec`'s definition still are.
#[test]
fn k18_local_label_is_no_vocabulary_citation() {
    let c = keys(&[]);
    let citers = key_citers(&c, "B1");
    assert!(!citers.iter().any(|p| p == "notes/plan.md"), "{citers:?}");
    assert!(citers.iter().any(|p| p == "notes/other.md"), "{citers:?}");
    assert!(
        citers.iter().any(|p| p == "regs/decisions.md"),
        "{citers:?}"
    );
    let parsed = c.parse();
    let ctx = Context::build(&c, &parsed);
    let plan_b1 = ctx
        .signals
        .occurrences
        .iter()
        .any(|o| ctx.segs[o.seg as usize].path.as_str() == "notes/plan.md" && o.text == "B1");
    assert!(!plan_b1);
}

/// K23 (spec FR-061): without "see B2", `note-plan` holds no mention of `reg-dec`, so
/// `Signals.mentioned` pairs them no more (0.1.9: the `B1` key mentions did); K18's rule holds.
#[test]
fn k23_local_label_excludes_no_pair() {
    let c = keys(&[("notes/plan.md", "When in doubt, see B2.\n", "")]);
    let paired = mentioned_with(&c, "note-plan");
    assert!(!paired.iter().any(|p| p == "reg-dec"), "{paired:?}");
    let r = list(&c, "note-plan");
    assert_eq!(r.excluded.mentioned, 0, "{:?}", r.excluded);
    assert!(!key_citers(&c, "B1").iter().any(|p| p == "notes/plan.md"));
    // The witness: `note-other`'s `B1` still pairs it with `reg-dec`.
    assert!(
        mentioned_with(&c, "note-other")
            .iter()
            .any(|p| p == "reg-dec")
    );
}

/// The `ab012-paths` fixture (012 US4), loaded as discovery loads it (its `[corpus]` patterns:
/// `ROWS.md` excluded, `README.md` in the corpus), with `edits` applied as (path, from, to), each
/// `from` occurring exactly once.
fn paths(edits: &[(&str, &str, &str)]) -> Corpus {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            let name = e.file_name().into_string().unwrap();
            let r = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if e.path().is_dir() {
                walk(&e.path(), &r, out);
            } else {
                out.push(r);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ab012-paths");
    let schema = parse_schema(&std::fs::read_to_string(root.join("plumb.toml")).unwrap()).unwrap();
    let patterns = plumb_core::scope::CorpusPatterns::compile(&schema.corpus).unwrap();
    let mut c = Corpus::new(schema);
    let mut files = Vec::new();
    walk(&root, "", &mut files);
    files.sort();
    for path in files {
        if !path.ends_with(".md") || !patterns.contains(&path) {
            continue;
        }
        let mut text = std::fs::read_to_string(root.join(&path)).unwrap();
        for (p, from, to) in edits {
            if *p == path {
                assert_eq!(text.matches(from).count(), 1, "{p}: {from:?}");
                text = text.replacen(from, to, 1);
            }
        }
        c.insert_file(RelPath::new(&path).unwrap(), &text);
    }
    c
}

/// PA22 (spec FR-031, FR-061 with 011 FR-001): with PA10's row as the only path of `doc-ops`,
/// the marked mention of the selected suffix match pairs `doc-ops` with `dep-readme`, not with
/// `doc-root` (0.1.9: the unlinked mention of `doc-root`); `other_candidates` adds no pair
/// (`svc-guide`'s `CLAUDE.md` lists `agent-root`, which only its `/CLAUDE.md` mention pairs).
#[test]
fn pa22_selected_suffix_match_moves_the_pair() {
    let c = paths(&[(
        "docs/ops.md",
        "When a release fails, open `runbook.md`. <!-- plumb:mention dep-runbook -->\n\n",
        "",
    )]);
    assert_eq!(mentioned_with(&c, "doc-ops"), ["dep-readme"]);
    let without_root = paths(&[(
        "svc/guide.md",
        "The repository rules are in `/CLAUDE.md`.\n\n",
        "",
    )]);
    assert_eq!(mentioned_with(&without_root, "svc-guide"), ["agent-svc"]);
}

/// `tests/fixtures/ab012-generated` as discovery loads it, with `adds` as (path, text).
fn generated_kb(adds: &[(&str, &str)]) -> Corpus {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ab012-generated");
    let schema = parse_schema(&std::fs::read_to_string(root.join("plumb.toml")).unwrap()).unwrap();
    let patterns = plumb_core::scope::CorpusPatterns::compile(&schema.corpus).unwrap();
    let mut c = Corpus::new(schema);
    for path in ["README.md", "api/orders.md", "notes/ferry.md"] {
        if patterns.contains(path) {
            let text = std::fs::read_to_string(root.join(path)).unwrap();
            c.insert_file(RelPath::new(path).unwrap(), &text);
        }
    }
    for (path, text) in adds {
        c.insert_file(RelPath::new(path).unwrap(), text);
    }
    c
}

/// G19 (spec FR-045; data-model.md "Flags"): in the G19 variant (`notes/quay.md` sharing the
/// rare words of `api-orders`' `## Fields`, no mention to or from `api-orders`), `related
/// note-quay` lists the `## Fields` segment of the generated file with `generated: true`, no
/// `anchor_command` member (`None`; 0.1.9 gives one, the title is ASCII), no
/// `anchor_name_required` member (false) and no `anchor_hint`.
#[test]
fn g19_generated_segment_has_no_anchor_command() {
    let c = generated_kb(&[(
        "notes/quay.md",
        "---\nid: note-quay\ntype: note\ntitle: Quay checks\n---\n# Quay checks\n\nAt the quay each crate is checked: its quantity, its unit price and its berth code.\n",
    )]);
    let r = list(&c, "note-quay");
    let fields: Vec<_> = r
        .entries
        .iter()
        .filter(|e| e.candidate.heading.as_deref() == Some("Fields"))
        .collect();
    assert_eq!(fields.len(), 1, "{:?}", r.entries);
    let f = &fields[0].candidate;
    assert_eq!(f.path.as_str(), "api/orders.md");
    assert_eq!(f.anchor_command, None);
    assert!(!f.anchor_name_required);
    assert_eq!(f.anchor_hint, None);
    let j = serde_json::to_value(f).unwrap();
    let o = j.as_object().unwrap();
    assert_eq!(o.get("generated"), Some(&serde_json::json!(true)), "{j}");
    assert!(!o.contains_key("anchor_command"), "{j}");
    assert!(!o.contains_key("anchor_name_required"), "{j}");
}
