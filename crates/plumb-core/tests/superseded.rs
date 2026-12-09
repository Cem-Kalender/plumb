//! 012 T043 (US6; spec FR-050–FR-054, rows S1–S16, S18–S22; data-model.md "US6";
//! contracts/json.md `impact`, `requirements`, `graph`): one test per row of the spec's US6
//! table, named after the row, on in-memory copies of `tests/fixtures/ab012-superseded` and
//! `tests/fixtures/ab012-superseded-errors/*`, loaded as discovery loads them (their `[corpus]`
//! patterns: `README.md` excluded). The variants are built here as the fixture's `README.md`
//! lists them. Every expectation is written by hand from the spec table and the fixture's
//! positions; `expected/*.json` are hand-written results.
//!
//! Row S17 (post-edit hook) is in `crates/plumb/tests/cli_superseded.rs`.
//!
//! Every result is read as JSON (`serde_json::Value`), so the file compiles against the 0.1.9
//! API and the rows that change fail on their assertions.

mod common;

use std::collections::BTreeMap;

use common::{corpus_from_files, fixture_dir, layered_files};
use plumb_core::Corpus;
use plumb_core::export::export;
use plumb_core::impact::{ImpactRequest, impact};
use plumb_core::lockfile::render;
use plumb_core::requirements::{RequirementsRequest, requirements};
use plumb_core::schema::parse_schema;
use plumb_core::validate::validate;
use serde_json::{Value, json};

const FIXTURE: &str = "ab012-superseded";
const FERRY: &str = "notes/ferry.md";
const REG: &str = "regs/decisions.md";
/// The message and fix of `ref.superseded` (FR-052) for a target superseded by `by`.
fn message(target: &str, by: &[&str]) -> String {
    let named: Vec<String> = by.iter().map(|a| format!("`{a}`")).collect();
    format!(
        "`{target}` is superseded by {}; a hard reference to it depends on what is no longer in force",
        named.join(", ")
    )
}
const FIX: &str = "point the reference to a replacement and remove this one, or remove it";

/// The fixture's files (corpus-relative path → text), `plumb.toml` included.
struct Fx(BTreeMap<String, String>);

impl Fx {
    fn base() -> Fx {
        Fx(layered_files(FIXTURE, None))
    }

    fn errors(case: &str) -> Fx {
        Fx(layered_files(
            &format!("ab012-superseded-errors/{case}"),
            None,
        ))
    }

    /// `from` replaced by `to` in `path`, where `from` occurs exactly once.
    fn edit(mut self, path: &str, from: &str, to: &str) -> Fx {
        let text = self.0.get_mut(path).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{path}: {from:?}");
        *text = text.replacen(from, to, 1);
        self
    }

    /// The S5 variant: `note-new` declares `supersedes` `note-old`.
    fn s5() -> Fx {
        Fx::base().edit(
            "notes/new.md",
            "title: New harbour plan\n---",
            "title: New harbour plan\nrefs:\n  supersedes:\n    - note-old\n---",
        )
    }

    /// A reference marker appended to the key cell of the row of `key` in the register.
    fn row_marker(self, key: &str, marker: &str) -> Fx {
        let from = format!("| {key} |");
        self.edit(REG, &from, &format!("| {key} {marker} |"))
    }

    fn corpus(&self) -> Corpus {
        corpus_from_files(&self.0)
    }
}

fn to_json<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap()
}

fn expected(name: &str) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(fixture_dir(FIXTURE).join(format!("expected/{name}.json")))
            .unwrap(),
    )
    .unwrap()
}

fn run_validate(c: &Corpus) -> Value {
    let v = validate(c);
    assert!(v.errors.is_empty(), "{:?}", v.errors);
    to_json(&v.result)
}

fn run_impact(c: &Corpus, target: &str, soft: bool) -> Value {
    let r = impact(c, &ImpactRequest { target, soft });
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    to_json(&r.result)
}

fn run_requirements(c: &Corpus, target: &str, soft: bool) -> Value {
    let r = requirements(c, &RequirementsRequest { target, soft });
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    to_json(&r.result)
}

fn run_graph(c: &Corpus) -> Value {
    let e = export(c);
    assert!(e.errors.is_empty(), "{:?}", e.errors);
    to_json(&e.result)
}

/// The findings of `rule`.
fn findings(v: &Value, rule: &str) -> Vec<Value> {
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == rule)
        .cloned()
        .collect()
}

fn superseded(v: &Value) -> Vec<Value> {
    findings(v, "ref.superseded")
}

/// The graph node at `address`.
fn node(g: &Value, address: &str) -> Value {
    let found: Vec<&Value> = g["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["address"] == address)
        .collect();
    assert_eq!(found.len(), 1, "{address}");
    found[0].clone()
}

/// The `superseded_by` of every graph node that has one, by address.
fn superseded_nodes(g: &Value) -> BTreeMap<String, Value> {
    g["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| {
            n.get("superseded_by")
                .map(|s| (n["address"].as_str().unwrap().to_string(), s.clone()))
        })
        .collect()
}

/// The entry of `list` at `address` (there must be exactly one).
fn entry(r: &Value, list: &str, address: &str) -> Value {
    let found: Vec<&Value> = r[list]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["address"] == address)
        .collect();
    assert_eq!(found.len(), 1, "{address} in {}", r[list]);
    found[0].clone()
}

/// Whether `superseded_by` occurs anywhere in `v`.
fn has_superseded_by(v: &Value) -> bool {
    match v {
        Value::Object(m) => m.contains_key("superseded_by") || m.values().any(has_superseded_by),
        Value::Array(a) => a.iter().any(has_superseded_by),
        _ => false,
    }
}

/// S1: the hard reference `note-ferry requires reg-dec@B1` is `ref.superseded` at its line,
/// value the target, message naming `reg-dec@B3`, suggestion `reg-dec@B3`; the whole result
/// equals the hand-written `expected/validate.json` (exit 1: one error finding).
#[test]
fn s01_hard_reference_to_superseded_entry_is_a_finding() {
    let v = run_validate(&Fx::base().corpus());
    let s = superseded(&v);
    assert_eq!(s.len(), 1, "{v}");
    assert_eq!(s[0]["path"], FERRY);
    assert_eq!(s[0]["line"], 7);
    assert_eq!(s[0]["value"], "reg-dec@B1");
    assert_eq!(s[0]["message"], message("reg-dec@B1", &["reg-dec@B3"]));
    assert_eq!(s[0]["fix"], FIX);
    assert_eq!(s[0]["suggestion"], "reg-dec@B3");
    assert_eq!(v, expected("validate"));
}

/// S2: the soft reference `note-quay see-also reg-dec@B1` is no finding; `requirements
/// note-quay --soft` lists `reg-dec@B1` with `superseded_by` [`reg-dec@B3`].
#[test]
fn s02_soft_reference_shows_status_without_finding() {
    let c = Fx::base().corpus();
    let v = run_validate(&c);
    assert!(
        superseded(&v).iter().all(|f| f["path"] != "notes/quay.md"),
        "{v}"
    );
    let r = run_requirements(&c, "note-quay", true);
    let e = entry(&r, "soft", "reg-dec@B1");
    assert_eq!(e["superseded_by"], json!(["reg-dec@B3"]), "{r}");
}

/// S3: `impact reg-dec@B1` has `superseded_by` [`reg-dec@B3`] on the result; its dependents are
/// listed as before (`expected/impact.json`).
#[test]
fn s03_impact_of_superseded_target() {
    let r = run_impact(&Fx::base().corpus(), "reg-dec@B1", false);
    assert_eq!(r["superseded_by"], json!(["reg-dec@B3"]), "{r}");
    let d = entry(&r, "direct", "note-ferry");
    assert!(d.get("superseded_by").is_none(), "{d}");
    assert_eq!(r, expected("impact"));
}

/// S4: `requirements note-ferry`: the direct entry `reg-dec@B1` has `superseded_by`
/// [`reg-dec@B3`] (`expected/requirements.json`); the result itself (note-ferry, not superseded)
/// has none.
#[test]
fn s04_requirements_entry_superseded_by() {
    let r = run_requirements(&Fx::base().corpus(), "note-ferry", false);
    let e = entry(&r, "direct", "reg-dec@B1");
    assert_eq!(e["superseded_by"], json!(["reg-dec@B3"]), "{r}");
    assert!(r.get("superseded_by").is_none(), "{r}");
    assert_eq!(r, expected("requirements"));
}

/// S5: in the S5 variant (`note-new supersedes note-old`), `note-ferry requires note-old#scope`
/// is `ref.superseded`: the document contains the section.
#[test]
fn s05_section_of_superseded_document_is_superseded() {
    let c = Fx::s5()
        .edit(
            FERRY,
            "    - reg-dec@B1\n",
            "    - reg-dec@B1\n    - note-old#scope\n",
        )
        .corpus();
    let v = run_validate(&c);
    let s: Vec<Value> = superseded(&v)
        .into_iter()
        .filter(|f| f["value"] == "note-old#scope")
        .collect();
    assert_eq!(s.len(), 1, "{v}");
    assert_eq!(s[0]["path"], FERRY);
    assert_eq!(s[0]["line"], 8);
    assert_eq!(s[0]["message"], message("note-old#scope", &["note-new"]));
    assert_eq!(s[0]["suggestion"], "note-new");
    let g = run_graph(&c);
    assert_eq!(node(&g, "note-old")["superseded_by"], json!(["note-new"]));
    assert_eq!(
        node(&g, "note-old#scope")["superseded_by"],
        json!(["note-new"])
    );
    let r = run_requirements(&c, "note-ferry", false);
    assert_eq!(
        entry(&r, "direct", "note-old#scope")["superseded_by"],
        json!(["note-new"])
    );
}

/// S6: `note-ferry requires reg-dec` (the register containing B1): no finding; containment
/// passes the status down, never up.
#[test]
fn s06_reference_to_container_of_superseded_is_no_finding() {
    let c = Fx::base()
        .edit(FERRY, "    - reg-dec@B1\n", "    - reg-dec\n")
        .corpus();
    let v = run_validate(&c);
    assert!(superseded(&v).is_empty(), "{v}");
    assert!(
        node(&run_graph(&c), "reg-dec")
            .get("superseded_by")
            .is_none()
    );
}

/// S7: the `supersedes` reference itself is no finding, also when its type is hard.
#[test]
fn s07_replacing_reference_is_no_finding() {
    let base = run_validate(&Fx::base().corpus());
    assert!(superseded(&base).iter().all(|f| f["path"] != REG), "{base}");
    let hard = Fx::base()
        .edit(
            "plumb.toml",
            "class = \"soft\"\nreplaces = true",
            "class = \"hard\"\nreplaces = true",
        )
        .corpus();
    let v = run_validate(&hard);
    assert!(superseded(&v).iter().all(|f| f["path"] != REG), "{v}");
    // The replacing edge is now hard; B1 is still superseded by B3.
    assert_eq!(
        node(&run_graph(&hard), "reg-dec@B1")["superseded_by"],
        json!(["reg-dec@B3"])
    );
    assert_eq!(superseded(&v).len(), 1, "{v}");
}

/// S8: S5 variant; `note-old requires reg-dec@B1`: both ends superseded: no finding (the
/// source is superseded).
#[test]
fn s08_superseded_source_is_exempt() {
    let c = Fx::s5()
        .edit(
            "notes/old.md",
            "title: Old harbour plan\n---",
            "title: Old harbour plan\nrefs:\n  requires:\n    - reg-dec@B1\n---",
        )
        .corpus();
    let v = run_validate(&c);
    assert!(
        superseded(&v).iter().all(|f| f["path"] != "notes/old.md"),
        "{v}"
    );
    // S1's finding stays.
    assert_eq!(superseded(&v).len(), 1, "{v}");
}

/// S9: `reg-dec@B3 requires reg-dec@B1`: no finding (the source is a replacement).
#[test]
fn s09_replacement_source_is_exempt() {
    let c = Fx::base()
        .edit(
            REG,
            "<!-- plumb:supersedes reg-dec@B1 -->",
            "<!-- plumb:supersedes reg-dec@B1 --> <!-- plumb:requires reg-dec@B1 -->",
        )
        .corpus();
    let v = run_validate(&c);
    assert!(superseded(&v).iter().all(|f| f["path"] != REG), "{v}");
    // The edge exists: B3 is a hard dependent of B1.
    let r = run_impact(&c, "reg-dec@B1", false);
    entry(&r, "direct", "reg-dec@B3");
}

/// S10: also `reg-dec@B4 supersedes reg-dec@B3`: S1's finding names `reg-dec@B3` only (direct
/// replacements); B3 is itself superseded by B4, so there is no suggestion (applying it would be
/// a new `ref.superseded` at the same reference; review 012-us6-1).
#[test]
fn s10_chain_names_direct_replacements_only() {
    let c = Fx::base()
        .row_marker("B4", "<!-- plumb:supersedes reg-dec@B3 -->")
        .corpus();
    let v = run_validate(&c);
    let s = superseded(&v);
    assert_eq!(s.len(), 1, "{v}");
    assert_eq!(s[0]["value"], "reg-dec@B1");
    assert_eq!(s[0]["message"], message("reg-dec@B1", &["reg-dec@B3"]));
    assert!(s[0].get("suggestion").is_none(), "{}", s[0]);
    let g = run_graph(&c);
    assert_eq!(
        superseded_nodes(&g),
        BTreeMap::from([
            ("reg-dec@B1".to_string(), json!(["reg-dec@B3"])),
            ("reg-dec@B3".to_string(), json!(["reg-dec@B4"])),
        ])
    );
}

/// S11: B4 and B5 both supersede B2; `note-ferry requires reg-dec@B2`: `superseded_by`
/// [`reg-dec@B4`, `reg-dec@B5`]; the message names both; suggestion `reg-dec@B4`.
#[test]
fn s11_several_replacements_sorted() {
    // B5 first in the text, so the order cannot come from the file.
    let c = Fx::base()
        .row_marker("B5", "<!-- plumb:supersedes reg-dec@B2 -->")
        .row_marker("B4", "<!-- plumb:supersedes reg-dec@B2 -->")
        .edit(
            FERRY,
            "    - reg-dec@B1\n",
            "    - reg-dec@B1\n    - reg-dec@B2\n",
        )
        .corpus();
    let v = run_validate(&c);
    let s: Vec<Value> = superseded(&v)
        .into_iter()
        .filter(|f| f["value"] == "reg-dec@B2")
        .collect();
    assert_eq!(s.len(), 1, "{v}");
    assert_eq!(s[0]["line"], 8);
    assert_eq!(
        s[0]["message"],
        message("reg-dec@B2", &["reg-dec@B4", "reg-dec@B5"])
    );
    assert_eq!(s[0]["suggestion"], "reg-dec@B4");
    assert_eq!(
        node(&run_graph(&c), "reg-dec@B2")["superseded_by"],
        json!(["reg-dec@B4", "reg-dec@B5"])
    );
    let r = run_requirements(&c, "note-ferry", false);
    assert_eq!(
        entry(&r, "direct", "reg-dec@B2")["superseded_by"],
        json!(["reg-dec@B4", "reg-dec@B5"])
    );
}

/// S12: `replaces = "yes"` is the schema error `invalid-value` (exit 3 in the CLI), equal to the
/// hand-written `expected/errors.json` (key, code, message).
#[test]
fn s12_replaces_not_a_bool_is_a_schema_error() {
    let root = fixture_dir("ab012-superseded-errors").join("not-a-bool");
    let errors = parse_schema(&std::fs::read_to_string(root.join("plumb.toml")).unwrap())
        .expect_err("a schema error");
    let got: Vec<Value> = errors
        .iter()
        .map(|e| json!({"key": e.key, "code": e.code, "message": e.message}))
        .collect();
    let want: Vec<Value> = serde_json::from_str::<Vec<Value>>(
        &std::fs::read_to_string(root.join("expected/errors.json")).unwrap(),
    )
    .unwrap()
    .into_iter()
    .map(|e| json!({"key": e["key"], "code": e["code"], "message": e["message"]}))
    .collect();
    assert_eq!(got, want);
    assert_eq!(got[0]["code"], "invalid-value");
}

/// S13: a schema without `replaces`: no `superseded_by` member anywhere and no
/// `ref.superseded` (the outputs are those of 0.1.9).
#[test]
fn s13_without_replaces_nothing_changes() {
    let c = Fx::base()
        .edit("plumb.toml", "replaces = true\n", "")
        .corpus();
    let v = run_validate(&c);
    assert!(superseded(&v).is_empty(), "{v}");
    assert!(v["findings"].as_array().unwrap().is_empty(), "{v}");
    for out in [
        run_impact(&c, "reg-dec@B1", true),
        run_impact(&c, "note-ferry", true),
        run_requirements(&c, "note-ferry", true),
        run_requirements(&c, "note-quay", true),
        run_requirements(&c, "reg-dec@B3", true),
        run_graph(&c),
    ] {
        assert!(!has_superseded_by(&out), "{out}");
    }
}

/// S14: `graph`: node `reg-dec@B1` has `superseded_by` [`reg-dec@B3`]; no other node has the
/// member (`expected/graph.json`).
#[test]
fn s14_graph_nodes_superseded_by() {
    let g = run_graph(&Fx::base().corpus());
    assert_eq!(
        superseded_nodes(&g),
        BTreeMap::from([("reg-dec@B1".to_string(), json!(["reg-dec@B3"]))])
    );
    assert_eq!(g, expected("graph"));
}

/// S15: `reg-dec@B3 supersedes reg-dec@B9` is `ref.unknown-target`, no edge: nothing is
/// superseded, so `note-ferry requires reg-dec@B1` is no finding.
#[test]
fn s15_unresolved_replacing_reference_supersedes_nothing() {
    let c = Fx::errors("unknown-target").corpus();
    let v = run_validate(&c);
    let u = findings(&v, "ref.unknown-target");
    assert_eq!(u.len(), 1, "{v}");
    assert_eq!(u[0]["path"], REG);
    assert_eq!(u[0]["line"], 12);
    assert_eq!(u[0]["value"], "reg-dec@B9");
    assert!(superseded(&v).is_empty(), "{v}");
    let g = run_graph(&c);
    assert!(superseded_nodes(&g).is_empty(), "{g}");
    assert!(!has_superseded_by(&run_requirements(
        &c,
        "note-ferry",
        true
    )));
}

/// S16: `reg-dec@B1 supersedes reg-dec@B3` too (`supersedes` is soft): no `cycle` finding; both
/// superseded, each by the other; no `ref.superseded` for the two `supersedes` references;
/// S1's finding names `reg-dec@B3`, itself superseded, so it has no suggestion (the suggestion
/// would flip between the two forever; review 012-us6-1).
#[test]
fn s16_mutual_replacement_no_cycle() {
    let c = Fx::base()
        .row_marker("B1", "<!-- plumb:supersedes reg-dec@B3 -->")
        .corpus();
    let v = run_validate(&c);
    assert!(findings(&v, "cycle").is_empty(), "{v}");
    assert!(v["cycles"].as_array().unwrap().is_empty(), "{v}");
    let s = superseded(&v);
    assert_eq!(s.len(), 1, "{v}");
    assert_eq!(s[0]["path"], FERRY);
    assert_eq!(s[0]["message"], message("reg-dec@B1", &["reg-dec@B3"]));
    assert!(s[0].get("suggestion").is_none(), "{}", s[0]);
    let g = run_graph(&c);
    assert_eq!(
        superseded_nodes(&g),
        BTreeMap::from([
            ("reg-dec@B1".to_string(), json!(["reg-dec@B3"])),
            ("reg-dec@B3".to_string(), json!(["reg-dec@B1"])),
        ])
    );
}

/// S18: S5 variant; `note-new#plan` (a section of the replacing document) requires `note-old`:
/// no finding, the source is inside the replacement `note-new` (FR-052 exempts by containment;
/// review 012-us6-1).
#[test]
fn s18_source_inside_replacement_is_exempt() {
    let c = Fx::s5()
        .edit(
            "notes/new.md",
            "<!-- plumb:anchor plan -->\n",
            "<!-- plumb:anchor plan -->\n<!-- plumb:requires note-old -->\n",
        )
        .corpus();
    let v = run_validate(&c);
    assert!(
        superseded(&v).iter().all(|f| f["path"] != "notes/new.md"),
        "{v}"
    );
    // The edge exists: note-new#plan is a hard dependent of note-old.
    let r = run_impact(&c, "note-old", false);
    entry(&r, "direct", "note-new#plan");
    // S1's finding stays.
    assert_eq!(superseded(&v).len(), 1, "{v}");
}

/// S20: S5 variant; `note-ferry requires note-olx` (`ab012-superseded-errors/hints/`):
/// `ref.unknown-target` with no suggestion: the closest ID `note-old` would be `ref.superseded`.
#[test]
fn s20_unknown_target_hint_never_names_superseded() {
    let v = run_validate(&Fx::errors("hints").corpus());
    let u = findings(&v, "ref.unknown-target");
    assert_eq!(u.len(), 1, "{v}");
    assert_eq!(u[0]["path"], FERRY);
    assert_eq!(u[0]["line"], 8);
    assert_eq!(u[0]["value"], "note-olx");
    assert!(u[0].get("suggestion").is_none(), "{}", u[0]);
    // The same corpus with `note-old` not superseded suggests it (the hint is not lost for
    // other reasons).
    let plain = Fx::errors("hints")
        .edit("notes/new.md", "refs:\n  supersedes:\n    - note-old\n", "")
        .corpus();
    let v = run_validate(&plain);
    let u = findings(&v, "ref.unknown-target");
    assert_eq!(u[0]["suggestion"], "note-old", "{v}");
}

/// S21: only `note-new#plan supersedes note-old#scope`; `note-new requires note-old#scope`:
/// `ref.superseded` naming `note-new#plan`: `note-new` contains the replacement but is not
/// inside it, so it is not exempt; no suggestion: the replacement lies in the source's own
/// document.
#[test]
fn s21_container_of_replacement_is_not_exempt() {
    let c = Fx::base()
        .edit(
            "notes/new.md",
            "<!-- plumb:anchor plan -->\n",
            "<!-- plumb:anchor plan -->\n<!-- plumb:supersedes note-old#scope -->\n",
        )
        .edit(
            "notes/new.md",
            "title: New harbour plan\n---",
            "title: New harbour plan\nrefs:\n  requires:\n    - note-old#scope\n---",
        )
        .corpus();
    let v = run_validate(&c);
    let s: Vec<Value> = superseded(&v)
        .into_iter()
        .filter(|f| f["path"] == "notes/new.md")
        .collect();
    assert_eq!(s.len(), 1, "{v}");
    assert_eq!(s[0]["line"], 7);
    assert_eq!(s[0]["value"], "note-old#scope");
    assert_eq!(
        s[0]["message"],
        message("note-old#scope", &["note-new#plan"])
    );
    // The only replacement lies inside the source's own document: pointing there adds nothing
    // a reader of `note-new` lacks, so there is no suggestion (removing the reference is the
    // fix; Polish, review 012-us6-2 N1).
    assert!(s[0].get("suggestion").is_none(), "{}", s[0]);
    // `note-old` itself is not superseded.
    assert!(
        node(&run_graph(&c), "note-old")
            .get("superseded_by")
            .is_none()
    );
}

/// S19: `reg-dec@B1 supersedes reg-dec@B1` (B3's marker removed) is `ref.self`, no edge: nothing
/// is superseded.
#[test]
fn s19_self_replacement_supersedes_nothing() {
    let c = Fx::base()
        .edit(REG, " <!-- plumb:supersedes reg-dec@B1 -->", "")
        .row_marker("B1", "<!-- plumb:supersedes reg-dec@B1 -->")
        .corpus();
    let v = run_validate(&c);
    let selfs = findings(&v, "ref.self");
    assert_eq!(selfs.len(), 1, "{v}");
    assert_eq!(selfs[0]["path"], REG);
    assert_eq!(selfs[0]["line"], 10);
    assert!(superseded(&v).is_empty(), "{v}");
    assert!(superseded_nodes(&run_graph(&c)).is_empty());
}

/// S22: S5 variant plus `note-mid` (`notes/mid.md`, anchored `## Scope`), required as
/// `note-mid#scope` by `note-ferry` and from `note-new#plan`, locked, then deleted. `#scope` is
/// now held only by `note-old`, which is superseded by `note-new`. `plumb rename-id
/// note-mid#scope note-old#scope` would rewrite both references, and `note-ferry`'s would become
/// `ref.superseded`; so neither `ref.deleted-target` suggests it, also not the one from inside the
/// replacement (rename-id rewrites every reference to the old target; review 012-us6-2 L1).
#[test]
fn s22_rename_hint_checked_for_every_rewritten_reference() {
    let build = |fx: Fx| -> Corpus {
        let fx = fx
            .edit(
                FERRY,
                "    - reg-dec@B1\n",
                "    - reg-dec@B1\n    - note-mid#scope\n",
            )
            .edit(
                "notes/new.md",
                "<!-- plumb:anchor plan -->\n",
                "<!-- plumb:anchor plan -->\n<!-- plumb:requires note-mid#scope -->\n",
            );
        let mut files = fx.0;
        files.insert(
            "notes/mid.md".to_string(),
            "---\nid: note-mid\ntype: note\ntitle: Middle harbour plan\n---\n# Middle harbour plan\n\n## Scope\n<!-- plumb:anchor scope -->\n\nThe plan covered the middle pier.\n".to_string(),
        );
        let lock = render(&corpus_from_files(&files));
        files.remove("notes/mid.md");
        files.insert("plumb.lock".to_string(), lock);
        corpus_from_files(&files)
    };
    // `new_line`: the marker's line in `notes/new.md` (the S5 variant's frontmatter adds 3).
    let deleted = |c: &Corpus, new_line: u64| -> Vec<Value> {
        let v = run_validate(c);
        let d = findings(&v, "ref.deleted-target");
        assert_eq!(d.len(), 2, "{v}");
        assert_eq!(
            d.iter()
                .map(|f| (f["path"].as_str().unwrap(), f["line"].as_u64().unwrap()))
                .collect::<Vec<_>>(),
            [(FERRY, 8), ("notes/new.md", new_line)],
            "{v}"
        );
        d
    };
    for f in deleted(&build(Fx::s5()), 13) {
        assert!(f.get("suggestion").is_none(), "{f}");
    }
    // Positive control: with `note-old` not superseded, both suggest the rename.
    for f in deleted(&build(Fx::base()), 10) {
        assert_eq!(
            f["suggestion"], "plumb rename-id note-mid#scope note-old#scope",
            "{f}"
        );
    }
}
