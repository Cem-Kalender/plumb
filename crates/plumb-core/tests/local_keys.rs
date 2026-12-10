//! 012 T024 (US3; spec FR-020–FR-024, rows K1–K17, K19, K20, K22, K24, K25; data-model.md
//! `LocalKey`; research R5): one test per row of the spec's US3 table, named after the row, on
//! in-memory copies of `tests/fixtures/ab012-keys` (the variants built here as its README lists
//! them; every added file is one the fixture's `[corpus]` includes). Every expectation is written
//! by hand from the spec table and the fixture's line numbers (its README).
//!
//! Rows K18 and K23 are in `crates/plumb-related/tests/related_012.rs` (plumb-core cannot depend
//! on plumb-related); K21 and the text lines in `crates/plumb/tests/cli_local_keys.rs`.
//!
//! Every result is read as JSON (`serde_json::Value`), so the file compiles against the 0.1.9
//! API and the rows that change fail on their assertions.

mod common;

use std::collections::BTreeMap;

use common::{corpus_from_files, fixture_dir, layered_files};
use plumb_core::Corpus;
use plumb_core::edit::anchor::{AnchorRequest, anchor};
use plumb_core::impact::{ImpactRequest, impact};
use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::requirements::{RequirementsRequest, requirements};
use plumb_core::validate::validate;
use serde_json::{Value, json};

const FIXTURE: &str = "ab012-keys";
/// The `registers` line of numbering `dec` (the row tests add keys after it).
const DEC: &str = "registers = [\"reg-dec\"]\n";
/// K1's item in `notes/plan.md`.
const K1_ITEM: &str = "- B1. Gather data\n";

/// The fixture's files (corpus-relative path → text), `plumb.toml` included.
struct Fx(BTreeMap<String, String>);

impl Fx {
    fn base() -> Fx {
        Fx(layered_files(FIXTURE, None))
    }

    /// `from` replaced by `to` in `path`, where `from` occurs exactly once.
    fn edit(mut self, path: &str, from: &str, to: &str) -> Fx {
        let text = self.0.get_mut(path).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{path}: {from:?}");
        *text = text.replacen(from, to, 1);
        self
    }

    /// `text` appended to `path`.
    fn append(mut self, path: &str, text: &str) -> Fx {
        self.0.get_mut(path).unwrap().push_str(text);
        self
    }

    /// A new file `path` with `text`.
    fn add(mut self, path: &str, text: &str) -> Fx {
        assert!(
            self.0.insert(path.to_string(), text.to_string()).is_none(),
            "{path}"
        );
        self
    }

    /// `lines` added to numbering `dec`, after its `registers` line.
    fn dec(self, lines: &str) -> Fx {
        self.edit("plumb.toml", DEC, &format!("{DEC}{lines}"))
    }

    /// `notes/plan.md` with K1's item replaced by `block` (rows K5, K6, K8, K14, K17).
    fn plan_block(self, block: &str) -> Fx {
        self.edit("notes/plan.md", K1_ITEM, block)
    }

    fn corpus(&self) -> Corpus {
        corpus_from_files(&self.0)
    }
}

/// `plumb mentions` over the corpus (with `all`) as JSON.
fn run_targets(c: &Corpus, targets: &[String], all: bool) -> Value {
    let r = mentions(
        c,
        &MentionsRequest {
            targets,
            touched: false,
            all,
        },
    );
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    serde_json::to_value(&r.result).unwrap()
}

fn run(c: &Corpus) -> Value {
    run_targets(c, &[], true)
}

/// The `key` entries of `path` (any status), as (line, column, text, target, status).
fn keys_in(r: &Value, path: &str) -> Vec<(u64, u64, String, String, String)> {
    r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["path"] == path && e["kind"] == "key")
        .map(|e| {
            (
                e["line"].as_u64().unwrap(),
                e["column"].as_u64().unwrap(),
                e["text"].as_str().unwrap().to_string(),
                e["target"].as_str().unwrap().to_string(),
                e["status"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn key(line: u64, column: u64, text: &str) -> (u64, u64, String, String, String) {
    (
        line,
        column,
        text.to_string(),
        "reg-dec".to_string(),
        "unlinked".to_string(),
    )
}

/// The `local_keys` elements (an absent member is an empty list).
fn local_keys(r: &Value) -> Vec<Value> {
    r.get("local_keys")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn local_keys_of(r: &Value, path: &str) -> Vec<Value> {
    local_keys(r)
        .into_iter()
        .filter(|e| e["path"] == path)
        .collect()
}

/// A `local_keys` element of numbering `dec` (data-model.md `LocalKey`).
fn local(path: &str, document: &str, key: &str, line: u64, occurrences: u64) -> Value {
    json!({
        "path": path,
        "document": document,
        "key": key,
        "line": line,
        "numberings": ["dec"],
        "occurrences": occurrences,
    })
}

/// The undefined citations of `path`.
fn undefined_in(r: &Value, path: &str) -> Vec<Value> {
    r["undefined"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|u| u["path"] == path)
        .cloned()
        .collect()
}

/// The validation findings as JSON.
fn findings(c: &Corpus) -> Vec<Value> {
    let v = validate(c);
    assert!(v.errors.is_empty(), "{:?}", v.errors);
    v.result
        .findings
        .iter()
        .map(|f| serde_json::to_value(f).unwrap())
        .collect()
}

fn findings_of(c: &Corpus, rule: &str) -> Vec<Value> {
    findings(c)
        .into_iter()
        .filter(|f| f["rule"] == rule)
        .collect()
}

/// The base: `plumb mentions` (no `--all`) equals the hand-written `expected/mentions.json`.
#[test]
fn base_matches_the_hand_written_mentions() {
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir(FIXTURE).join("expected/mentions.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(run_targets(&Fx::base().corpus(), &[], false), want);
}

/// K1: "- B1. Gather data" and "after B1 we merge" in `note-plan`: neither is a key mention;
/// `local_keys` lists the label with both occurrences.
#[test]
fn k01_list_item_label_is_local_in_the_whole_document() {
    let r = run(&Fx::base().corpus());
    let plan = keys_in(&r, "notes/plan.md");
    assert!(plan.iter().all(|k| k.2 != "B1"), "{plan:?}");
    assert_eq!(
        local_keys_of(&r, "notes/plan.md"),
        [local("notes/plan.md", "note-plan", "B1", 8, 2)]
    );
}

/// K2: a key of `note-plan` that is no local label ("see B2") is a key mention (unchanged).
#[test]
fn k02_other_key_still_cites_the_register() {
    let r = run(&Fx::base().corpus());
    assert_eq!(keys_in(&r, "notes/plan.md"), [key(13, 20, "B2")]);
}

/// K3: a heading `## B2 — Session two` makes `B2` local in `note-log`: the heading and "B2
/// closed" are no citations.
#[test]
fn k03_heading_label_is_local() {
    let r = run(&Fx::base().corpus());
    assert_eq!(keys_in(&r, "notes/log.md"), []);
    assert_eq!(
        local_keys_of(&r, "notes/log.md"),
        [local("notes/log.md", "note-log", "B2", 8, 2)]
    );
}

/// K4: a non-header table row `| B3 | option C |` makes `B3` local in `note-options`.
#[test]
fn k04_table_row_label_is_local() {
    let r = run(&Fx::base().corpus());
    let options = keys_in(&r, "notes/options.md");
    assert!(options.iter().all(|k| k.2 != "B3"), "{options:?}");
    assert!(
        local_keys_of(&r, "notes/options.md").contains(&local(
            "notes/options.md",
            "note-options",
            "B3",
            10,
            1
        )),
        "{}",
        r["local_keys"]
    );
}

/// K5: a header row `| B1 | B2 |` is no defining shape: both cite `reg-dec`.
#[test]
fn k05_header_row_is_no_defining_shape() {
    let c = Fx::base()
        .plan_block("| B1 | B2 |\n|----|----|\n\n")
        .corpus();
    let r = run(&c);
    let plan = keys_in(&r, "notes/plan.md");
    assert!(plan.contains(&key(8, 3, "B1")), "{plan:?}");
    assert!(plan.contains(&key(8, 8, "B2")), "{plan:?}");
    assert_eq!(local_keys_of(&r, "notes/plan.md"), Vec::<Value>::new());
}

/// K6: a nested list item `  - B1. sub-step` under a top-level item that does not start with
/// a key is no defining shape: `B1` cites `reg-dec`.
#[test]
fn k06_nested_list_item_is_no_defining_shape() {
    let c = Fx::base()
        .plan_block("- Steps\n  - B1. sub-step\n")
        .corpus();
    let r = run(&c);
    let plan = keys_in(&r, "notes/plan.md");
    assert!(plan.contains(&key(9, 5, "B1")), "{plan:?}");
    assert_eq!(local_keys_of(&r, "notes/plan.md"), Vec::<Value>::new());
}

/// K7: "- **B1.** Gather the options": emphasis around the key is fine, `B1` is local.
#[test]
fn k07_emphasized_key_is_local() {
    let r = run(&Fx::base().corpus());
    let options = keys_in(&r, "notes/options.md");
    assert!(options.iter().all(|k| k.2 != "B1"), "{options:?}");
    assert!(
        local_keys_of(&r, "notes/options.md").contains(&local(
            "notes/options.md",
            "note-options",
            "B1",
            12,
            1
        )),
        "{}",
        r["local_keys"]
    );
}

/// K8: a paragraph "B1 is done." is no defining shape: a citation.
#[test]
fn k08_paragraph_is_no_defining_shape() {
    let c = Fx::base().plan_block("B1 is done.\n\n").corpus();
    let r = run(&c);
    let plan = keys_in(&r, "notes/plan.md");
    assert!(plan.contains(&key(8, 1, "B1")), "{plan:?}");
    assert_eq!(local_keys_of(&r, "notes/plan.md"), Vec::<Value>::new());
}

/// K9: the register itself is unchanged: it defines `B1`–`B3` (no duplicate, no local label),
/// its own prose `B2` reports nothing, and other documents' citations resolve to it.
#[test]
fn k09_register_unchanged() {
    let c = Fx::base().corpus();
    let r = run(&c);
    assert_eq!(keys_in(&r, "regs/decisions.md"), []);
    assert_eq!(undefined_in(&r, "regs/decisions.md"), Vec::<Value>::new());
    assert_eq!(local_keys_of(&r, "regs/decisions.md"), Vec::<Value>::new());
    assert_eq!(findings_of(&c, "numbering.duplicate"), Vec::<Value>::new());
    assert_eq!(keys_in(&r, "notes/other.md"), [key(8, 10, "B1")]);
}

/// K10: `note-opts` is a register (of `opt`): its "- B1. …" item is no local label and cites
/// `reg-dec`.
#[test]
fn k10_register_of_another_numbering_has_no_local_labels() {
    let r = run(&Fx::base().corpus());
    assert_eq!(keys_in(&r, "notes/opts.md"), [key(9, 3, "B1")]);
    assert_eq!(local_keys_of(&r, "notes/opts.md"), Vec::<Value>::new());
}

/// K11: `binds = ["doc:note-plan"]` on `dec`: the binding wins, both `B1` are key mentions of
/// `reg-dec`, and `note-plan` has no `local_keys` entry.
#[test]
fn k11_binds_wins() {
    let c = Fx::base().dec("binds = [\"doc:note-plan\"]\n").corpus();
    let r = run(&c);
    assert_eq!(
        keys_in(&r, "notes/plan.md"),
        [key(8, 3, "B1"), key(11, 31, "B1"), key(13, 20, "B2")]
    );
    assert_eq!(local_keys_of(&r, "notes/plan.md"), Vec::<Value>::new());
    // The other documents keep their labels.
    assert!(!local_keys_of(&r, "notes/log.md").is_empty());
}

/// K12: "- B9. Extra" (undefined) with `undefined = "finding"`: no undefined citation, no
/// `citation.undefined` finding, validate clean (exit 0).
#[test]
fn k12_local_label_is_no_undefined_citation() {
    let c = Fx::base()
        .edit(
            "notes/plan.md",
            "- Write the import script\n",
            "- Write the import script\n- B9. Extra\n",
        )
        .dec("undefined = \"finding\"\n")
        .corpus();
    let r = run(&c);
    assert_eq!(undefined_in(&r, "notes/plan.md"), Vec::<Value>::new());
    assert_eq!(findings_of(&c, "citation.undefined"), Vec::<Value>::new());
    assert_eq!(findings(&c), Vec::<Value>::new());
    assert!(
        local_keys_of(&r, "notes/plan.md").contains(&local(
            "notes/plan.md",
            "note-plan",
            "B9",
            10,
            1
        )),
        "{}",
        r["local_keys"]
    );
}

/// The K13 variant: `B1` defined by `reg-dec` and `reg-more`, `ambiguous = "finding"`.
fn k13() -> Fx {
    Fx::base()
        .add(
            "regs/more.md",
            "---\nid: reg-more\ntype: regulation\ntitle: More decisions\n---\n# More decisions\n\n| Key | Decision |\n|-----|----------|\n| B1 | Use two databases. |\n",
        )
        .edit(
            "plumb.toml",
            DEC,
            "registers = [\"reg-dec\", \"reg-more\"]\nambiguous = \"finding\"\n",
        )
}

/// K13: `B1` ambiguous for `note-plan` (two registers), `ambiguous = "finding"`: the local
/// label makes no `citation.ambiguous` finding and no `ambiguous_keys` entry there; `note-other`'s
/// citation of `B1` stays ambiguous (the witness).
#[test]
fn k13_local_label_is_no_ambiguous_key() {
    let c = k13().corpus();
    let at: Vec<String> = findings_of(&c, "citation.ambiguous")
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect();
    assert!(at.iter().all(|p| p != "notes/plan.md"), "{at:?}");
    assert!(at.iter().any(|p| p == "notes/other.md"), "{at:?}");
    // Without the other documents' citations of `B1`, no `ambiguous_keys` entry remains.
    let c = k13()
        .edit(
            "notes/other.md",
            "Decision B1 applies",
            "Decision text applies",
        )
        .edit("notes/opts.md", "- B1. Gather", "- Gather")
        .corpus();
    let r = run(&c);
    assert_eq!(r["ambiguous_keys"], json!([]), "{}", r["ambiguous_keys"]);
    assert_eq!(findings_of(&c, "citation.ambiguous"), Vec::<Value>::new());
}

/// K14: `case = "ignore"` on `dec`, "- b1. Gather data" and "after B1": both local (folded),
/// `key` as written at the defining block.
#[test]
fn k14_case_ignore_folds_the_label() {
    let c = Fx::base()
        .plan_block("- b1. Gather data\n")
        .dec("case = \"ignore\"\n")
        .corpus();
    let r = run(&c);
    let plan = keys_in(&r, "notes/plan.md");
    assert_eq!(plan, [key(13, 20, "B2")]);
    assert_eq!(
        local_keys_of(&r, "notes/plan.md"),
        [local("notes/plan.md", "note-plan", "b1", 8, 2)]
    );
}

/// K15: the label is local to `note-plan`: `note-other`'s `B1` is a key mention of `reg-dec`.
#[test]
fn k15_label_is_local_to_its_document() {
    let r = run(&Fx::base().corpus());
    assert_eq!(keys_in(&r, "notes/other.md"), [key(8, 10, "B1")]);
    assert_eq!(local_keys_of(&r, "notes/other.md"), Vec::<Value>::new());
}

/// K16: `scope = ["regs/**"]` on `dec`: nothing is read in `note-plan`, no `local_keys`.
#[test]
fn k16_numbering_out_of_scope_reads_nothing() {
    let c = Fx::base().dec("scope = [\"regs/**\"]\n").corpus();
    let r = run(&c);
    assert_eq!(keys_in(&r, "notes/plan.md"), []);
    assert_eq!(undefined_in(&r, "notes/plan.md"), Vec::<Value>::new());
    assert_eq!(local_keys(&r), Vec::<Value>::new());
}

/// K17: "- B12. Gather data": `B12` is local, the prose `B1` cites `reg-dec` (whole tokens).
#[test]
fn k17_whole_tokens() {
    let c = Fx::base().plan_block("- B12. Gather data\n").corpus();
    let r = run(&c);
    assert_eq!(
        keys_in(&r, "notes/plan.md"),
        [key(11, 31, "B1"), key(13, 20, "B2")]
    );
    assert_eq!(undefined_in(&r, "notes/plan.md"), Vec::<Value>::new());
    assert_eq!(
        local_keys_of(&r, "notes/plan.md"),
        [local("notes/plan.md", "note-plan", "B12", 8, 1)]
    );
}

/// K19: narrowed to `notes/other.md`: no `local_keys`; narrowed to `notes/plan.md`: its label.
#[test]
fn k19_local_keys_narrowed_by_document() {
    let c = Fx::base().corpus();
    for all in [false, true] {
        let r = run_targets(&c, &["notes/other.md".to_string()], all);
        assert_eq!(local_keys(&r), Vec::<Value>::new());
        let r = run_targets(&c, &["notes/plan.md".to_string()], all);
        assert_eq!(
            local_keys(&r),
            [local("notes/plan.md", "note-plan", "B1", 8, 2)]
        );
    }
}

/// K20: `code_spans = true` and "`B1`" in `note-plan`: the code span is no citation either.
#[test]
fn k20_code_span_occurrence_is_local() {
    let c = Fx::base()
        .append("notes/plan.md", "\nAlso `B1`.\n")
        .append("plumb.toml", "code_spans = true\n")
        .corpus();
    let r = run(&c);
    assert_eq!(keys_in(&r, "notes/plan.md"), [key(13, 20, "B2")]);
    assert_eq!(
        local_keys_of(&r, "notes/plan.md"),
        [local("notes/plan.md", "note-plan", "B1", 8, 3)]
    );
}

/// K22: a trace matrix in a document that is no register: its keys are local (the trade-off),
/// listed with one occurrence each; with `binds = ["doc:note-trace"]` both are key mentions of
/// `reg-dec` and `note-trace` has no `local_keys` entry.
#[test]
fn k22_trace_matrix_is_local_until_bound() {
    let r = run(&Fx::base().corpus());
    assert_eq!(keys_in(&r, "notes/trace.md"), []);
    assert_eq!(
        local_keys_of(&r, "notes/trace.md"),
        [
            local("notes/trace.md", "note-trace", "B1", 10, 1),
            local("notes/trace.md", "note-trace", "B2", 11, 1),
        ]
    );
    let c = Fx::base().dec("binds = [\"doc:note-trace\"]\n").corpus();
    let r = run(&c);
    assert_eq!(
        keys_in(&r, "notes/trace.md"),
        [key(10, 3, "B1"), key(11, 3, "B2")]
    );
    assert_eq!(local_keys_of(&r, "notes/trace.md"), Vec::<Value>::new());
}

/// The mentions of a requirements or impact result, as (path, line, column, source, target,
/// kind, text).
fn result_mentions(v: &Value) -> Vec<(String, u64, u64, String, String, String, String)> {
    v["mentions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["path"].as_str().unwrap().to_string(),
                m["line"].as_u64().unwrap(),
                m["column"].as_u64().unwrap(),
                m["source"].as_str().unwrap().to_string(),
                m["target"].as_str().unwrap().to_string(),
                m["kind"].as_str().unwrap().to_string(),
                m["text"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// K24: `requirements note-plan`'s mentions are exactly the key mention of `B2`; `impact
/// reg-dec`'s mentions of `note-plan` are that one, other documents' unchanged.
#[test]
fn k24_impact_and_requirements_mentions() {
    let c = Fx::base().corpus();
    let b2 = (
        "notes/plan.md".to_string(),
        13,
        20,
        "note-plan".to_string(),
        "reg-dec".to_string(),
        "key".to_string(),
        "B2".to_string(),
    );
    let req = requirements(
        &c,
        &RequirementsRequest {
            target: "note-plan",
            soft: false,
        },
    );
    let req = serde_json::to_value(&req.result).unwrap();
    assert_eq!(result_mentions(&req), std::slice::from_ref(&b2));
    let imp = impact(
        &c,
        &ImpactRequest {
            target: "reg-dec",
            soft: false,
        },
    );
    let imp = serde_json::to_value(&imp.result).unwrap();
    let all = result_mentions(&imp);
    let plan: Vec<_> = all
        .iter()
        .filter(|m| m.0 == "notes/plan.md")
        .cloned()
        .collect();
    assert_eq!(plan, [b2]);
    assert!(
        all.iter()
            .any(|m| m.0 == "notes/other.md" && m.1 == 8 && m.2 == 10 && m.6 == "B1"),
        "{all:?}"
    );
}

/// K11 within a document (FR-022, FR-023): a binding of one anchored section of `note-plan`
/// makes the `B1` inside it a key mention; the label still holds elsewhere in the document, and
/// `occurrences` counts only the occurrences that are no citation.
#[test]
fn k11_binds_wins_inside_a_bound_section() {
    let c = Fx::base()
        .append(
            "notes/plan.md",
            "\n## Later\n<!-- plumb:anchor later -->\n\nB1 again.\n",
        )
        .dec("binds = [\"doc:note-plan#later\"]\n")
        .corpus();
    let r = run(&c);
    assert_eq!(
        keys_in(&r, "notes/plan.md"),
        [key(13, 20, "B2"), key(18, 1, "B1")]
    );
    assert_eq!(
        local_keys_of(&r, "notes/plan.md"),
        [local("notes/plan.md", "note-plan", "B1", 8, 2)]
    );
}

/// K25 (FR-020, FR-022; build review 012-us3-1 L1): a defining block inside a region a matching
/// numbering binds defines no local label. With `binds = ["doc:note-plan#later"]`,
/// "- B3. Bound step" inside `#later` is a key mention (the binding), and "Also B3." outside it is
/// no label occurrence: B3 is no local label of `note-plan`, so it is read as 0.1.9 reads it, a
/// key mention of `reg-dec`. `B1` (defined outside the region) stays a label.
#[test]
fn k25_defining_block_in_a_bound_region_defines_no_label() {
    let c = Fx::base()
        .append(
            "notes/plan.md",
            "\nAlso B3.\n\n## Later\n<!-- plumb:anchor later -->\n\n- B3. Bound step\n",
        )
        .dec("binds = [\"doc:note-plan#later\"]\n")
        .corpus();
    let r = run(&c);
    assert_eq!(
        keys_in(&r, "notes/plan.md"),
        [key(13, 20, "B2"), key(15, 6, "B3"), key(20, 3, "B3")]
    );
    assert_eq!(
        local_keys_of(&r, "notes/plan.md"),
        [local("notes/plan.md", "note-plan", "B1", 8, 2)]
    );
}

/// Build review 012-us3-1 N2 (FR-004, FR-023): under `case = "ignore"` a local key's place in
/// `mention_changes` is its folded key, so a label whose first defining block changes case is
/// one changed element, not removed + added. Anchoring `## Later` binds it (`binds =
/// ["doc:note-plan#later"]`, K25): its "- b1." item stops defining the label, whose first block
/// becomes "- B1. Gather data" (key `b1` → `B1`, line 10 → 15).
#[test]
fn local_key_recased_by_an_anchor_is_changed() {
    let c = Fx::base()
        .plan_block("## Later\n\n- b1. Early step\n\n## Rest\n\n- B1. Gather data\n")
        .dec("case = \"ignore\"\nbinds = [\"doc:note-plan#later\"]\n")
        .corpus();
    assert_eq!(
        local_keys_of(&run(&c), "notes/plan.md"),
        [local("notes/plan.md", "note-plan", "b1", 10, 3)]
    );
    let run = anchor(
        &c,
        &AnchorRequest {
            scope: "note-plan",
            heading: "Later",
            ..AnchorRequest::default()
        },
    );
    assert!(run.result.refused.is_none(), "{:?}", run.result.refused);
    let r = serde_json::to_value(&run.result).unwrap()["mention_changes"].clone();
    let of = |side: &str| -> Vec<Value> {
        r[side]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["list"] == "local_keys")
            .cloned()
            .collect()
    };
    assert_eq!(of("added"), Vec::<Value>::new(), "{r}");
    assert_eq!(of("removed"), Vec::<Value>::new(), "{r}");
    let changed = of("changed");
    assert_eq!(changed.len(), 1, "{r}");
    assert_eq!(
        (&changed[0]["before"]["key"], &changed[0]["after"]["key"]),
        (&json!("b1"), &json!("B1"))
    );
    assert_eq!(changed[0]["after"]["line"], json!(15));
}
