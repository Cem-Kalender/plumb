//! 012 T017 (US2; spec FR-010–FR-013, rows H1–H18, H21, H22; data-model.md "Title count",
//! `TitleName`, `CommonName`, `MentionsConfig.quiet_names`, finding `quiet-name.unknown`;
//! research R3, R4): one test per row of the spec's US2 table, named after the row, on in-memory
//! copies of `tests/fixtures/ab012-titles` (the variants built here as its README lists them) and
//! on `tests/fixtures/ab012-titles-errors/*`. Every expectation is written by hand from the spec
//! table and the fixture's line numbers (its README).
//!
//! Rows H19 and H20 (and the text lines of H10, H17 and the anchor) are in
//! `crates/plumb/tests/cli_heading_titles.rs`; H23 in `crates/plumb-related/tests/related_012.rs`
//! (plumb-core cannot depend on plumb-related).
//!
//! Every result is read as JSON (`serde_json::Value`), so the file compiles against the 0.1.9
//! API and the rows that change fail on their assertions.

mod common;

use std::collections::BTreeMap;

use common::{corpus_from_files, fixture_dir, layered_files};
use plumb_core::Corpus;
use plumb_core::edit::anchor::{AnchorRequest, anchor};
use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::schema::parse_schema;
use plumb_core::validate::validate;
use serde_json::{Value, json};

const FIXTURE: &str = "ab012-titles";
/// The base `[mentions] names` line (the last line of the fixture's plumb.toml).
const NAMES: &str = "names = [\"code\", { headings = true }]\n";
const NAMES_IGNORE: &str = "names = [\"code\", { headings = true, case = \"ignore\" }]\n";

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

    /// The heading entry with `case = "ignore"`.
    fn ignore_case(self) -> Fx {
        self.edit("plumb.toml", NAMES, NAMES_IGNORE)
    }

    /// `quiet_names = <list>` appended to `[mentions]` (the last table).
    fn quiet(self, list: &str) -> Fx {
        self.append("plumb.toml", &format!("quiet_names = {list}\n"))
    }

    /// The line of the `quiet_names` key (the file's last line).
    fn quiet_line(&self) -> u64 {
        self.0["plumb.toml"].lines().count() as u64
    }

    fn corpus(&self) -> Corpus {
        corpus_from_files(&self.0)
    }
}

/// `plumb mentions` (with `all`) as JSON.
fn run_all(c: &Corpus, all: bool) -> Value {
    let r = mentions(
        c,
        &MentionsRequest {
            targets: &[],
            touched: false,
            all,
        },
    );
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    serde_json::to_value(&r.result).unwrap()
}

fn run(c: &Corpus) -> Value {
    run_all(c, true)
}

/// The entries of a run naming `target`, as (path, line, column, kind, text, status).
fn naming(r: &Value, target: &str) -> Vec<(String, u64, u64, String, String, String)> {
    r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["target"] == target)
        .map(|e| {
            (
                e["path"].as_str().unwrap().to_string(),
                e["line"].as_u64().unwrap(),
                e["column"].as_u64().unwrap(),
                e["kind"].as_str().unwrap().to_string(),
                e["text"].as_str().unwrap().to_string(),
                e["status"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// The name mentions of a run whose text is `text`.
fn named_text(r: &Value, text: &str) -> Vec<Value> {
    r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "name" && e["text"] == text)
        .cloned()
        .collect()
}

fn unlinked(
    path: &str,
    line: u64,
    column: u64,
    text: &str,
) -> (String, u64, u64, String, String, String) {
    (
        path.to_string(),
        line,
        column,
        "name".to_string(),
        text.to_string(),
        "unlinked".to_string(),
    )
}

/// The `ambiguous_names` entries of a run named `name`.
fn ambiguous_named(r: &Value, name: &str) -> Vec<Value> {
    r["ambiguous_names"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["name"] == name)
        .cloned()
        .collect()
}

/// `common_names` of a run (`[]` when omitted).
fn common(r: &Value) -> Value {
    r.get("common_names").cloned().unwrap_or(json!([]))
}

fn cn(name: &str, field: &str, names: &str, documents: u64, scanned: u64, mentions: u64) -> Value {
    json!({"name": name, "field": field, "names": names, "documents": documents,
        "scanned": scanned, "mentions": mentions})
}

const HARBOUR: fn() -> Value = || cn("Harbour", "code", "note-f", 4, 9, 4);
const LAYOUT: fn() -> Value = || cn("Layout", "#heading", "note-a#layout", 4, 9, 5);

/// The `common_names` entry of `name`, if any.
fn common_named(r: &Value, name: &str) -> Vec<Value> {
    common(r)
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["name"] == name)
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

/// The witness of the `Scope` rows: h.md:12:5 "Scope" is an unlinked name mention of
/// `note-a#scope` (a variant's added heading text may be one too).
fn scope_is_a_name(r: &Value) -> bool {
    naming(r, "note-a#scope").contains(&unlinked("notes/h.md", 12, 5, "Scope"))
}

fn no_scope_name(r: &Value) {
    assert_eq!(naming(r, "note-a#scope"), [], "{}", r["entries"]);
    assert_eq!(naming(r, "note-b#scope"), [], "{}", r["entries"]);
    assert!(named_text(r, "Scope").is_empty(), "{}", r["entries"]);
}

#[test]
fn base_matches_the_hand_written_mentions() {
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir(FIXTURE).join("expected/mentions.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(run_all(&Fx::base().corpus(), false), want);
}

/// H1: `## Requirements` in `note-a` (anchored by the row) and `note-b` (unanchored); the title
/// two headings have is no name: no mention, no `ambiguous_names` entry; the anchor result says
/// so and adds no mention.
#[test]
fn h01_shared_title_anchored_once_is_no_name() {
    let c = Fx::base().corpus();
    let a = anchor(
        &c,
        &AnchorRequest {
            scope: "note-a",
            heading: "Requirements",
            ..AnchorRequest::default()
        },
    );
    assert!(a.result.refused.is_none(), "{:?}", a.result.refused);
    let result = serde_json::to_value(&a.result).unwrap();
    assert_eq!(
        result["title_name"],
        json!({"title": "Requirements", "carries_name": false, "headings": 2}),
        "{result}"
    );
    assert_eq!(result["mention_changes"]["added"], json!([]), "{result}");
    let after = a.plan.apply(&c);
    let r = run(&after);
    assert_eq!(naming(&r, "note-a#requirements"), [], "{}", r["entries"]);
    assert!(
        named_text(&r, "Requirements").is_empty(),
        "{}",
        r["entries"]
    );
    assert_eq!(ambiguous_named(&r, "Requirements"), Vec::<Value>::new());
}

/// H2: a title no other heading has names its section (as 0.1.9).
#[test]
fn h02_unique_title_is_a_name() {
    let r = run(&Fx::base().corpus());
    assert_eq!(
        naming(&r, "note-a#retention-periods"),
        [unlinked("notes/c.md", 8, 5, "Retention periods")]
    );
}

/// H3: `## Scope` anchored in both `note-a` and `note-b` (0.1.9: in `ambiguous_names` with both
/// sections): no name, no `#heading` entry.
#[test]
fn h03_title_anchored_twice_is_no_name_and_not_ambiguous() {
    let c = Fx::base()
        .append(
            "notes/b.md",
            "\n## Scope\n<!-- plumb:anchor scope -->\n\nBravo coverage.\n",
        )
        .corpus();
    let r = run(&c);
    no_scope_name(&r);
    assert_eq!(ambiguous_named(&r, "Scope"), Vec::<Value>::new());
}

/// H4: `reg-dec`'s `## B1: Use one database` (a `heading`-form definition: title without its
/// key) and `note-b`'s `## Use one database`, both anchored: the shared title is no name.
#[test]
fn h04_title_after_the_key_counts_as_the_same_title() {
    let r = run(&Fx::base().corpus());
    assert!(
        named_text(&r, "Use one database").is_empty(),
        "{}",
        r["entries"]
    );
    assert_eq!(naming(&r, "note-b#use-one-database"), []);
    assert_eq!(
        naming(&r, "reg-dec#b1"),
        [(
            "notes/c.md".to_string(),
            12,
            10,
            "key".to_string(),
            "B1".to_string(),
            "unlinked".to_string()
        )]
    );
    assert_eq!(ambiguous_named(&r, "Use one database"), Vec::<Value>::new());
}

/// H5: `## Scope` (anchored, `note-a`) and `## SCOPE` (`note-b`): under the heading entry's
/// `case = "ignore"` the two titles are one (no name); under `exact` they differ (`Scope` names
/// `note-a#scope`).
#[test]
fn h05_titles_compare_under_the_heading_entry_case() {
    let scope_b = |fx: Fx| fx.append("notes/b.md", "\n## SCOPE\n\nBravo coverage.\n");
    let r = run(&scope_b(Fx::base().ignore_case()).corpus());
    no_scope_name(&r);
    assert_eq!(ambiguous_named(&r, "Scope"), Vec::<Value>::new());
    let r = run(&scope_b(Fx::base()).corpus());
    assert!(scope_is_a_name(&r), "{}", r["entries"]);
}

/// H6: a heading nested in a blockquote is not counted.
#[test]
fn h06_nested_heading_is_not_counted() {
    let c = Fx::base()
        .append("notes/b.md", "\n> ## Scope\n>\n> Quoted coverage.\n")
        .corpus();
    let r = run(&c);
    assert!(scope_is_a_name(&r), "{}", r["entries"]);
}

/// H7: a level-1 heading is not counted.
#[test]
fn h07_level_one_heading_is_not_counted() {
    let c = Fx::base()
        .append("notes/b.md", "\n# Scope\n\nBravo coverage.\n")
        .corpus();
    let r = run(&c);
    assert!(scope_is_a_name(&r), "{}", r["entries"]);
}

/// H8: a unique title and a field value: 008's rule 3 unchanged (ambiguous between `note-b` and
/// `note-a#ferry`, listed as in 0.1.9).
#[test]
fn h08_title_and_field_value_stay_ambiguous() {
    let r = run(&Fx::base().corpus());
    assert_eq!(
        ambiguous_named(&r, "Ferry"),
        [
            json!({"name": "Ferry", "field": "#heading", "documents": [],
                "sections": ["note-a#ferry"]}),
            json!({"name": "Ferry", "field": "code", "documents": ["note-b"]}),
        ]
    );
    assert_eq!(naming(&r, "note-a#ferry"), []);
    assert_eq!(naming(&r, "note-b"), []);
}

/// H9: a heading in a file without a usable ID is not counted.
#[test]
fn h09_file_without_usable_id_is_not_counted() {
    // `misc/x.md` is included by `[corpus]` (the example schema excludes `drafts/**`), so plumb
    // reads it from disk too (cli_heading_titles `h09_…`).
    let c = Fx::base()
        .add("misc/x.md", "# Draft\n\n## Scope\n\nA draft.\n")
        .corpus();
    // The file is in the corpus (its missing frontmatter is a finding), with no usable ID.
    assert!(
        findings(&c).iter().any(|f| f["path"] == "misc/x.md"),
        "{:?}",
        findings(&c)
    );
    let r = run(&c);
    assert!(scope_is_a_name(&r), "{}", r["entries"]);
}

/// H10: `Layout` open in 4 of 9 documents (5 mentions): common. The base also holds H12's
/// `Harbour` (4 documents), first by name at equal D.
#[test]
fn h10_title_in_four_of_nine_documents_is_common() {
    let r = run_all(&Fx::base().corpus(), false);
    assert_eq!(common_named(&r, "Layout"), [LAYOUT()]);
    assert_eq!(common(&r), json!([HARBOUR(), LAYOUT()]));
    // Advisory: the mentions are listed as without the rule.
    assert_eq!(naming(&r, "note-a#layout").len(), 5);
    assert_eq!(r["counts"]["unlinked"], 12);
}

/// H11: in 3 documents: 9 = 9, not common.
#[test]
fn h11_three_of_nine_is_not_common() {
    let c = Fx::base()
        .edit("notes/e.md", "The Layout is fixed.", "The plan is fixed.")
        .corpus();
    let r = run_all(&c, false);
    assert_eq!(naming(&r, "note-a#layout").len(), 4);
    assert_eq!(common_named(&r, "Layout"), Vec::<Value>::new());
    assert_eq!(common(&r), json!([HARBOUR()]));
}

/// H12: a field value open in 4 documents: common, `field` the field, `names` the document.
#[test]
fn h12_field_value_is_common_too() {
    let r = run_all(&Fx::base().corpus(), false);
    assert_eq!(common_named(&r, "Harbour"), [HARBOUR()]);
    assert_eq!(naming(&r, "note-f").len(), 4);
}

/// H13: `quiet_names = ["Layout"]`: no mention of `note-a#layout` in any status, no common
/// entry for it, and a mention marker covering only those occurrences is unused.
#[test]
fn h13_quiet_name_has_no_mention_in_any_status() {
    let marked = |fx: Fx| {
        fx.edit(
            "notes/e.md",
            "The Layout is fixed.",
            "The Layout is fixed.<!-- plumb:mention note-a#layout -->",
        )
    };
    // Without the setting the marker marks its occurrence.
    let loud = run(&marked(Fx::base()).corpus());
    assert_eq!(
        naming(&loud, "note-a#layout")
            .iter()
            .filter(|m| m.5 == "marked")
            .count(),
        1
    );
    let c = marked(Fx::base().quiet("[\"Layout\"]")).corpus();
    let r = run(&c);
    assert_eq!(naming(&r, "note-a#layout"), [], "{}", r["entries"]);
    assert!(named_text(&r, "Layout").is_empty());
    assert_eq!(common_named(&r, "Layout"), Vec::<Value>::new());
    assert_eq!(common(&r), json!([HARBOUR()]));
    assert_eq!(r["config"]["quiet_names"], json!(["Layout"]));
    assert_eq!(
        r["unused_markers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|u| u["target"] == "note-a#layout")
            .map(|u| (u["path"].clone(), u["reason"].clone()))
            .collect::<Vec<_>>(),
        [(json!("notes/e.md"), json!("covers-nothing"))]
    );
    // The other mentions are unchanged.
    assert_eq!(naming(&r, "note-f").len(), 4);
    assert_eq!(findings_of(&c, "quiet-name.unknown"), Vec::<Value>::new());
}

/// H14: `quiet_names = ["layout"]`: under the heading entry's `case = "ignore"` it quiets
/// `Layout`; under `exact` no item carries it: `quiet-name.unknown`, suggestion `Layout`.
#[test]
fn h14_quiet_name_compares_under_the_source_case() {
    let c = Fx::base().ignore_case().quiet("[\"layout\"]").corpus();
    let r = run(&c);
    assert_eq!(naming(&r, "note-a#layout"), [], "{}", r["entries"]);
    assert_eq!(findings_of(&c, "quiet-name.unknown"), Vec::<Value>::new());
    let fx = Fx::base().quiet("[\"layout\"]");
    let line = fx.quiet_line();
    let c = fx.corpus();
    let r = run(&c);
    assert_eq!(naming(&r, "note-a#layout").len(), 5);
    let f = findings_of(&c, "quiet-name.unknown");
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["path"], "plumb.toml");
    assert_eq!(f[0]["line"], line);
    assert_eq!(f[0]["value"], "layout");
    assert_eq!(f[0]["suggestion"], "Layout");
    // An error finding: validate exits 1.
    assert!(!validate(&c).result.findings.is_empty());
}

/// The schema errors of `ab012-titles-errors/<dir>` equal its hand-written `expected/errors.json`
/// (key, code, message).
fn schema_case(dir: &str) {
    let root = fixture_dir("ab012-titles-errors").join(dir);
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
}

/// H15: `quiet_names` with `names = []` or no `names`.
#[test]
fn h15_quiet_names_without_names_is_a_schema_error() {
    schema_case("without-names");
    schema_case("empty-names");
}

/// H16: two byte-equal entries.
#[test]
fn h16_duplicate_quiet_name_is_a_schema_error() {
    schema_case("duplicate");
}

/// H17: two unknown entries: `Layuot` with suggestion `Layout` (distance 2, 3·2 ≤ 6), `Nope` with
/// none (`Scope` is 2 away, 3·2 > 4), both at the line of `quiet_names`.
#[test]
fn h17_unknown_entries_are_findings_with_the_closest_value() {
    let fx = Fx::base().quiet("[\"Layuot\", \"Nope\"]");
    let line = fx.quiet_line();
    let c = fx.corpus();
    let got: Vec<Value> = findings_of(&c, "quiet-name.unknown")
        .into_iter()
        .map(|f| json!([f["path"], f["line"], f["value"], f.get("suggestion")]))
        .collect();
    assert_eq!(
        got,
        [
            json!(["plumb.toml", line, "Layuot", "Layout"]),
            json!(["plumb.toml", line, "Nope", null]),
        ]
    );
    // Unknown entries quiet nothing.
    assert_eq!(naming(&run(&c), "note-a#layout").len(), 5);
}

/// H18: not a list of strings, or an entry empty after whitespace collapsing.
#[test]
fn h18_malformed_quiet_names_are_schema_errors() {
    for dir in ["not-a-list", "number-entry", "empty-entry", "blank-entry"] {
        schema_case(dir);
    }
}

/// H21 and H22: the heading entry with `case = "ignore"` (so `Fares` matches "fares"), `## Fares`
/// anchored in `note-b`, "Night fares" in `note-c`.
fn fares(fx: Fx) -> Fx {
    fx.ignore_case()
        .append(
            "notes/b.md",
            "\n## Fares\n<!-- plumb:anchor fares -->\n\nWhat a ticket costs.\n",
        )
        .append("notes/c.md", "\nThe Night fares are lower.\n")
}

/// H21: the quiet name `Night fares` (title of `note-a#night-fares`) consumes its text: no
/// mention of it nor of `note-b#fares` inside it.
#[test]
fn h21_quiet_title_consumes_its_text() {
    let night = |fx: Fx| {
        fares(fx).append(
            "notes/a.md",
            "\n## Night fares\n<!-- plumb:anchor night-fares -->\n\nAfter ten.\n",
        )
    };
    // Without the setting: a mention of `note-a#night-fares` (the longest match).
    let loud = run(&night(Fx::base()).corpus());
    assert_eq!(
        naming(&loud, "note-a#night-fares").len(),
        1,
        "{}",
        loud["entries"]
    );
    let r = run(&night(Fx::base()).quiet("[\"Night fares\"]").corpus());
    assert_eq!(naming(&r, "note-a#night-fares"), [], "{}", r["entries"]);
    assert_eq!(naming(&r, "note-b#fares"), [], "{}", r["entries"]);
}

/// H22: the quiet name `Night fares` carried by `code` of `note-d` and `note-e` (ambiguous)
/// consumes its text: no mention of `note-b#fares` inside it; `ambiguous_names` still lists it.
#[test]
fn h22_ambiguous_quiet_name_consumes_its_text() {
    let codes = |fx: Fx| {
        fares(fx)
            .edit(
                "notes/d.md",
                "title: Delta notes\n",
                "title: Delta notes\ncode: Night fares\n",
            )
            .edit(
                "notes/e.md",
                "title: Echo notes\n",
                "title: Echo notes\ncode: Night fares\n",
            )
    };
    let night = json!([{"name": "Night fares", "field": "code",
        "documents": ["note-d", "note-e"]}]);
    // Without the setting: ambiguous, so the shorter `Fares` inside it is tried (008).
    let loud = run(&codes(Fx::base()).corpus());
    assert_eq!(
        naming(&loud, "note-b#fares").len(),
        1,
        "{}",
        loud["entries"]
    );
    assert_eq!(json!(ambiguous_named(&loud, "Night fares")), night);
    let r = run(&codes(Fx::base()).quiet("[\"Night fares\"]").corpus());
    assert_eq!(naming(&r, "note-b#fares"), [], "{}", r["entries"]);
    assert_eq!(json!(ambiguous_named(&r, "Night fares")), night);
}

/// H24 (review 012-us2-1): quietness is decided per value, under its own source's case. `note-c`
/// carries `code: Layout` (exact, whole corpus); the heading entry (`case = "ignore"`) is scoped
/// to `note-a`, `note-d`, `note-e`, `note-g`, `note-h`; `notes/b.md` writes "Layout". With
/// `quiet_names = ["layout"]` only the folded title of `note-a#layout` is quiet (its carrier is
/// out of scope in `note-b`); the exact value `Layout` is not, so `note-b`'s occurrence still
/// names `note-c`.
#[test]
fn h24_quiet_value_does_not_hide_another_value_of_its_length() {
    let variant = |fx: Fx| {
        fx.edit(
            "plumb.toml",
            NAMES,
            "names = [\"code\", { headings = true, case = \"ignore\", scope = [\"notes/a.md\", \"notes/d.md\", \"notes/e.md\", \"notes/g.md\", \"notes/h.md\"] }]\n",
        )
        .edit("notes/c.md", "title: Charlie notes\n", "title: Charlie notes\ncode: Layout\n")
        .append("notes/b.md", "\nThe Layout is tall.\n")
    };
    let b_layout = |r: &Value| -> Vec<(String, u64, u64, String, String, String)> {
        naming(r, "note-c")
            .into_iter()
            .filter(|m| m.0 == "notes/b.md" && m.4 == "Layout")
            .collect()
    };
    let loud = run(&variant(Fx::base()).corpus());
    assert_eq!(b_layout(&loud).len(), 1, "{}", loud["entries"]);
    let fx = variant(Fx::base()).quiet("[\"layout\"]");
    let c = fx.corpus();
    let r = run(&c);
    assert_eq!(b_layout(&r), b_layout(&loud), "{}", r["entries"]);
    assert_eq!(findings_of(&c, "quiet-name.unknown"), Vec::<Value>::new());
}
