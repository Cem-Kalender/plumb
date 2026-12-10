//! 012 T037 (US5; spec FR-040–FR-046, rows G1–G13, G15, G17, G18; data-model.md "US5";
//! contracts/json.md, contracts/cli.md "Refusal `generated.file`"): one test per row of the
//! spec's US5 table, named after the row, on in-memory copies of `tests/fixtures/ab012-generated`
//! and `tests/fixtures/ab012-generated-errors/*`, loaded as discovery loads them (their
//! `[corpus]` patterns: `README.md` excluded). The variants are built here as the fixture's
//! `README.md` lists them. Every expectation is written by hand from the spec table and the
//! fixture's positions.
//!
//! Rows G14 (post-edit hook), G16 (`plumb plugin`), G19 (`sections`/`related`) and G20
//! (`guide --out`, `view --out`) are in `crates/plumb/tests/cli_generated.rs` (G19 also in
//! `crates/plumb-related/tests/related_012.rs`).
//!
//! Every result is read as JSON (`serde_json::Value`), so the file compiles against the 0.1.9
//! API and the rows that change fail on their assertions.

mod common;

use std::collections::BTreeMap;

use common::{corpus_from_files, fixture_dir, layered_files};
use plumb_core::Corpus;
use plumb_core::edit::adopt::adopt;
use plumb_core::edit::anchor::{AnchorRequest, anchor};
use plumb_core::edit::{EditPlan, link, new_doc, rename_id};
use plumb_core::graph::EdgeKind;
use plumb_core::guide::{CorpusRoot, generate};
use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::notlinks::{NotlinkRequest, notlink};
use plumb_core::review::{apply, review};
use plumb_core::schema::parse_schema;
use plumb_core::validate::validate;
use serde_json::{Value, json};

const FIXTURE: &str = "ab012-generated";
const ORDERS: &str = "api/orders.md";
const FERRY: &str = "notes/ferry.md";

/// The fixture's files (corpus-relative path → text), `plumb.toml` included.
struct Fx(BTreeMap<String, String>);

impl Fx {
    fn base() -> Fx {
        Fx(layered_files(FIXTURE, None))
    }

    fn errors(case: &str) -> Fx {
        Fx(layered_files(
            &format!("ab012-generated-errors/{case}"),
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

    /// A new file `path` with `text`.
    fn add(mut self, path: &str, text: &str) -> Fx {
        assert!(
            self.0.insert(path.to_string(), text.to_string()).is_none(),
            "{path}"
        );
        self
    }

    fn corpus(&self) -> Corpus {
        corpus_from_files(&self.0)
    }
}

fn to_json<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap()
}

/// Nothing written: no file, lock, acks or record file in the plan.
fn nothing_written(plan: &EditPlan) {
    assert!(plan.is_empty(), "{:?}", plan.entries());
}

/// The refusal every writer gives for a generated file (contracts/cli.md "Refusal
/// `generated.file`"): rule, the file as `path` and `value`, a message saying it is generated.
fn assert_generated_refusal(r: &Value, path: &str) {
    assert_eq!(r["rule"], "generated.file", "{r}");
    assert_eq!(r["path"], path, "{r}");
    assert_eq!(r["value"], path, "{r}");
    let m = r["message"].as_str().unwrap();
    assert!(
        m.contains(&format!("{path} is a generated file ([corpus] generated)")),
        "{m}"
    );
}

/// `plumb mentions` (`--all` when `all`) as JSON.
fn run_mentions(c: &Corpus, all: bool) -> Value {
    let r = mentions(
        c,
        &MentionsRequest {
            targets: &[],
            touched: false,
            all,
        },
    );
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    to_json(&r.result)
}

/// The entry of `entries` at `path:line:column` (there must be exactly one).
fn entry(r: &Value, path: &str, line: u64, column: u64) -> Value {
    let found: Vec<&Value> = r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["path"] == path && e["line"] == line && e["column"] == column)
        .collect();
    assert_eq!(found.len(), 1, "{path}:{line}:{column} in {}", r["entries"]);
    found[0].clone()
}

/// The findings of `validate` as JSON.
fn findings(c: &Corpus) -> Vec<Value> {
    let v = validate(c);
    assert!(v.errors.is_empty(), "{:?}", v.errors);
    v.result.findings.iter().map(to_json).collect()
}

/// (rule, path, line, value) of every finding of a `generated.*` rule.
fn generated_findings(c: &Corpus) -> Vec<(String, String, u64, String)> {
    findings(c)
        .into_iter()
        .filter(|f| f["rule"].as_str().unwrap().starts_with("generated."))
        .map(|f| {
            (
                f["rule"].as_str().unwrap().to_string(),
                f["path"].as_str().unwrap().to_string(),
                f["line"].as_u64().unwrap(),
                f["value"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// The base validates with exit 0: no finding at all.
#[test]
fn base_has_no_findings() {
    let c = Fx::base().corpus();
    let files: Vec<&str> = c.files().keys().map(|p| p.as_str()).collect();
    assert_eq!(files, [ORDERS, FERRY]);
    assert_eq!(findings(&c), Vec::<Value>::new());
}

/// G1: `link` writing into a generated source is refused, nothing written.
#[test]
fn g01_link_from_generated_source_refuses() {
    let e = link(&Fx::base().corpus(), "api-orders", "see-also", "note-ferry");
    assert!(e.errors.is_empty(), "{:?}", e.errors);
    let out = to_json(&e.output());
    assert_generated_refusal(&out["refused"], ORDERS);
    assert_eq!(out["edits"], json!([]));
    nothing_written(&e.plan);
}

/// G2: a generated target is fine: the reference is written into `notes/ferry.md`.
#[test]
fn g02_link_to_generated_target_is_written() {
    let e = link(&Fx::base().corpus(), "note-ferry", "see-also", "api-orders");
    let out = to_json(&e.output());
    assert_eq!(out["refused"], Value::Null, "{out}");
    assert_eq!(out["edits"], json!([{ "path": FERRY, "kind": "modify" }]));
}

/// G3: `anchor` refuses every heading of a generated file, with and without `--dry-run`.
#[test]
fn g03_anchor_in_generated_file_refuses() {
    let c = Fx::base().corpus();
    for dry_run in [false, true] {
        let run = anchor(
            &c,
            &AnchorRequest {
                scope: "api-orders",
                heading: "Fields",
                line: None,
                anchor: None,
                dry_run,
            },
        );
        assert!(run.errors.is_empty(), "{:?}", run.errors);
        let r = to_json(&run.result);
        assert_eq!(r["refused"]["rule"], "generated.file", "{r}");
        assert_eq!(r["refused"]["path"], ORDERS, "{r}");
        assert_eq!(r["refused"]["value"], ORDERS, "{r}");
        assert_eq!(r["created"], false, "{r}");
        nothing_written(&run.plan);
    }
}

/// G4: an accepted review line whose source is in a generated file is refused as
/// `review.link-refused` with rule `generated.file`; nothing written.
#[test]
fn g04_apply_into_generated_source_refuses() {
    let c = Fx::base().corpus();
    let lines = to_json(&review(&c, &[], false).result)["lines"].clone();
    assert!(
        lines
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["from"] == "api-orders"
                && l["to"] == "note-ferry"
                && l["text"] == "note-ferry"),
        "{lines}"
    );
    let file = "{\"plumb_review\":1}\n{\"from\":\"api-orders\",\"to\":\"note-ferry\",\"text\":\"note-ferry\",\"decision\":\"accept\",\"type\":\"see-also\"}\n";
    let run = apply(&c, file);
    assert!(run.errors.is_empty(), "{:?}", run.errors);
    let r = to_json(&run.result);
    let refused = r["refused"]["lines"].as_array().unwrap();
    assert_eq!(refused.len(), 1, "{r}");
    assert_eq!(refused[0]["line"], 2);
    assert_eq!(refused[0]["code"], "review.link-refused");
    assert_eq!(refused[0]["rule"], "generated.file");
    assert_eq!(refused[0]["path"], ORDERS);
    assert_eq!(r["edits"], json!([]));
    nothing_written(&run.plan);
}

/// G5: `rename-id` whose plan rewrites a reference inside a generated file is refused, listing
/// that file; nothing written (also not `notes/ferry.md`).
#[test]
fn g05_rename_touching_generated_refuses() {
    let c = Fx::base()
        .edit(
            ORDERS,
            "defines: [order line]\n",
            "defines: [order line]\nrefs:\n  see-also:\n    - note-ferry\n",
        )
        .corpus();
    let e = rename_id(&c, "note-ferry", "note-boat");
    assert!(e.errors.is_empty(), "{:?}", e.errors);
    let out = to_json(&e.output());
    assert_generated_refusal(&out["refused"], ORDERS);
    let related: Vec<&str> = out["refused"]["related"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["path"].as_str().unwrap())
        .collect();
    assert_eq!(related, [ORDERS], "{out}");
    nothing_written(&e.plan);
}

/// G6: renaming the generated document's own ID is refused.
#[test]
fn g06_rename_generated_document_refuses() {
    let e = rename_id(&Fx::base().corpus(), "api-orders", "api-items");
    let out = to_json(&e.output());
    assert_generated_refusal(&out["refused"], ORDERS);
    nothing_written(&e.plan);
}

/// G7: `new` whose file would be generated is refused; no file created.
#[test]
fn g07_new_in_generated_path_refuses() {
    let e = new_doc(&Fx::base().corpus(), "api", "Shipments", None);
    let out = to_json(&e.output());
    assert_generated_refusal(&out["refused"], "api/shipments.md");
    nothing_written(&e.plan);
}

/// G8: `adopt` skips a matched generated file with reason `generated` (checked before the
/// other reasons: `api/orders.md` has an ID, yet its reason is `generated`).
#[test]
fn g08_adopt_skips_generated() {
    let c = Fx::base()
        .add("api/new.md", "# New endpoints\n\nNothing yet.\n")
        .corpus();
    let run = adopt(&c, "api", &["api/**".to_string()]);
    let r = to_json(&run.result);
    assert_eq!(r["adopted"], json!([]), "{r}");
    assert_eq!(
        r["skipped"],
        json!([
            { "path": "api/new.md", "reason": "generated", "id": null },
            { "path": ORDERS, "reason": "generated", "id": null },
        ])
    );
    nothing_written(&run.plan);
}

/// G9: a reference marker in a generated file is `generated.marker` at its line; the reference
/// still counts (a graph edge).
#[test]
fn g09_reference_marker_in_generated_is_a_finding() {
    let c = Fx::errors("markers").corpus();
    let got = generated_findings(&c);
    assert!(
        got.contains(&(
            "generated.marker".into(),
            ORDERS.into(),
            13,
            "<!-- plumb:see-also note-ferry -->".into()
        )),
        "{got:?}"
    );
    let parsed = c.parse();
    let edge = parsed.graph.edges().into_iter().any(|(from, to, kind)| {
        matches!(kind, EdgeKind::Ref { ref_type, .. } if ref_type == "see-also")
            && from.as_str() == "api-orders#fields"
            && to.as_str() == "note-ferry"
    });
    assert!(edge);
    // Every finding is an error: `validate` exits 1.
    assert!(!validate(&c).result.findings.is_empty());
}

/// G10: an anchor marker in a generated file is `generated.marker` too: exactly the two
/// markers of `markers/`.
#[test]
fn g10_anchor_marker_in_generated_is_a_finding() {
    assert_eq!(
        generated_findings(&Fx::errors("markers").corpus()),
        [
            (
                "generated.marker".to_string(),
                ORDERS.to_string(),
                12,
                "<!-- plumb:anchor fields -->".to_string()
            ),
            (
                "generated.marker".to_string(),
                ORDERS.to_string(),
                13,
                "<!-- plumb:see-also note-ferry -->".to_string()
            ),
        ]
    );
}

/// G11: a glob matching no corpus file is `generated.unknown` at the `generated` line.
#[test]
fn g11_unknown_glob_is_a_finding() {
    assert_eq!(
        generated_findings(&Fx::errors("unknown-glob").corpus()),
        [(
            "generated.unknown".to_string(),
            "plumb.toml".to_string(),
            11,
            "apix/**".to_string()
        )]
    );
}

/// G12: the schema errors of each broken `generated` equal the hand-written
/// `expected/errors.json` (key, code, message).
#[test]
fn g12_malformed_generated_is_a_schema_error() {
    for (dir, code) in [
        ("not-a-list", "invalid-value"),
        ("empty-entry", "invalid-value"),
        ("bad-glob", "invalid-value"),
        ("duplicate", "duplicate-generated"),
    ] {
        let root = fixture_dir("ab012-generated-errors").join(dir);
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
        assert_eq!(got, want, "{dir}");
        assert_eq!(got[0]["code"], code, "{dir}");
    }
}

/// G13: the mention in the generated file has `generated: true` (its review line too); a
/// not-a-link record for it is written (`plumb.notlinks` is no generated file).
#[test]
fn g13_mention_in_generated_is_flagged_and_notlink_writes() {
    let c = Fx::base().corpus();
    for all in [false, true] {
        let e = entry(&run_mentions(&c, all), ORDERS, 9, 68);
        assert_eq!(e["target"], "note-ferry");
        assert_eq!(e["status"], "unlinked");
        assert_eq!(e["generated"], true, "{e}");
    }
    let lines = to_json(&review(&c, &[], false).result)["lines"].clone();
    let line: Vec<&Value> = lines
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["from"] == "api-orders" && l["to"] == "note-ferry")
        .collect();
    assert_eq!(line.len(), 1, "{lines}");
    assert_eq!(line[0]["generated"], true, "{}", line[0]);
    let run = notlink(
        &c,
        &NotlinkRequest {
            from: "api-orders",
            to: "note-ferry",
            text: "note-ferry",
            reason: "r",
        },
    );
    assert!(run.errors.is_empty(), "{:?}", run.errors);
    let plan = run.plan();
    assert_eq!(
        to_json(&plan.entries()),
        json!([{ "path": "plumb.notlinks", "kind": "modify" }])
    );
}

/// G15: a term declared in the generated document and written in `note-ferry` is a term
/// mention of `api-orders`, read as usual (no `generated` member: the mentioning item is not
/// in a generated file).
#[test]
fn g15_term_of_generated_document_is_read() {
    let e = entry(&run_mentions(&Fx::base().corpus(), false), FERRY, 8, 21);
    assert_eq!(e["kind"], "term");
    assert_eq!(e["target"], "api-orders");
    assert_eq!(e["status"], "unlinked");
    assert_eq!(e["text"], "order line");
    assert!(e.get("generated").is_none(), "{e}");
}

/// G17: `plumb init`'s `[corpus]` question names the `generated` setting; the draft writes no
/// `generated` key.
#[test]
fn g17_init_question_names_generated() {
    use plumb_core::draft::{Input, build, read_facts};
    let input = Input {
        files: vec![read_facts("notes/a.md", "# A\n\nText.\n").unwrap()],
        ignored: Vec::new(),
        skipped: Vec::new(),
        unparsed: Vec::new(),
        depth: 1,
    };
    let (text, _) = build(&input);
    let question = text
        .lines()
        .skip_while(|l| *l != "[corpus]")
        .find(|l| l.starts_with("draft = "))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(question.contains("[corpus] generated"), "{question}");
    assert!(
        !text
            .lines()
            .any(|l| l.trim_start().starts_with("generated")),
        "{text}"
    );
}

/// The guide of `schema_toml`.
fn guide_of(schema_toml: &str) -> String {
    generate(
        &parse_schema(schema_toml).unwrap(),
        &CorpusRoot::default_location(),
    )
}

/// G18: a `## Generated files` section directly after `## What plumb's results cover` lists the
/// globs and says never to edit such files; none without `generated`.
#[test]
fn g18_guide_lists_generated_globs() {
    let toml = &Fx::base().0["plumb.toml"];
    let g = guide_of(toml);
    let headings: Vec<&str> = g.lines().filter(|l| l.starts_with("## ")).collect();
    let at = headings
        .iter()
        .position(|h| *h == "## What plumb's results cover")
        .unwrap();
    assert_eq!(headings.get(at + 1), Some(&"## Generated files"), "{g}");
    let section: String = g
        .split("## Generated files\n")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap()
        .to_string();
    assert!(section.contains("`api/**`"), "{section}");
    assert!(section.contains("never edit"), "{section}");
    let plain = guide_of(&toml.replace("generated = [\"api/**\"]\n", ""));
    assert!(!plain.contains("## Generated files"), "{plain}");
    // The other sections and their order are unchanged.
    let plain_headings: Vec<&str> = plain.lines().filter(|l| l.starts_with("## ")).collect();
    let mut without = headings.clone();
    without.remove(at + 1);
    assert_eq!(plain_headings, without);
}
