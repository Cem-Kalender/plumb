//! 003 US3 reference profile and constraint suggestions (T052, T053; FR-021–FR-023, SC-009).
//!
//! Every expectation is written by hand from the fixture files: `tests/fixtures/nist-slice/
//! expected/{profile,suggestions}.json` (see that README), the two wrong links of
//! `nist-slice-wrong-enhances` (README), and the invoicing references listed below.

mod common;

use std::collections::BTreeMap;
use std::fs;

use common::{corpora_with_schema, fixture_dir, load_fixture};
use plumb_core::Corpus;
use plumb_core::model::RelPath;
use plumb_core::profile::{ProfileRequest, ref_profile};
use plumb_core::schema::parse_schema;
use plumb_core::validate::validate;
use serde_json::{Value, json};

fn profile_json(corpus: &Corpus, ref_type: Option<&str>) -> Value {
    let p = ref_profile(corpus, &ProfileRequest { ref_type });
    serde_json::to_value(&p.result).unwrap()
}

fn read_json(rel: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(fixture_dir(rel)).unwrap()).unwrap()
}

/// Compare element by element first (readable failures), then whole.
fn assert_list(got: &Value, want: &Value, what: &str) {
    let (g, w) = (got.as_array().unwrap(), want.as_array().unwrap());
    for (i, (a, b)) in g.iter().zip(w).enumerate() {
        assert_eq!(a, b, "{what}: entry {i}");
    }
    assert_eq!(g.len(), w.len(), "{what}: length");
}

/// The `toml` block of a forbid / min / max suggestion (contracts/syntax.md).
fn suggestion(rule: &str, r: &str, from: &str, to: &str) -> Value {
    let (description, limit) = match rule {
        "forbid" => (
            format!(
                "No document of type {from} has a reference of type {r} to a document of type {to} (observed by plumb ref-profile)."
            ),
            "forbid = true",
        ),
        "min" => (
            format!(
                "Every document of type {from} has at least one reference of type {r} to a document of type {to} (observed by plumb ref-profile)."
            ),
            "min = 1",
        ),
        "max" => (
            format!(
                "No document of type {from} has more than one reference of type {r} to a document of type {to} (observed by plumb ref-profile)."
            ),
            "max = 1",
        ),
        _ => unreachable!(),
    };
    json!({
        "rule": rule,
        "ref_type": r,
        "from": from,
        "to": to,
        "description": description,
        "toml": format!(
            "[[constraints]]\ndescription = \"{description}\"\nfrom = \"{from}\"\nto = \"{to}\"\nselector = \"{r}\"\n{limit}\n"
        ),
    })
}

fn kinds(ff: u32, fs_: u32, sf: u32, ss: u32) -> Value {
    json!({"file_to_file": ff, "file_to_section": fs_, "section_to_file": sf, "section_to_section": ss})
}

fn ex(from: &str, to: &str, path: &str, line: u32) -> Value {
    json!({"from": from, "to": to, "path": path, "line": line})
}

// --- T052: nist-slice ---------------------------------------------------------------------------

#[test]
fn nist_slice_profile_and_suggestions() {
    let got = profile_json(&load_fixture("nist-slice"), None);
    let want = read_json("nist-slice/expected/profile.json");
    assert_list(&got["ref_types"], &want["ref_types"], "ref_types");
    assert_list(
        &got["suggestions"],
        &read_json("nist-slice/expected/suggestions.json"),
        "suggestions",
    );
    assert_eq!(got["graph_findings"], json!(0));
    assert_eq!(got["refused"], Value::Null);
    // Acceptance 2: the forbid control → control over enhances, as copyable TOML.
    assert_eq!(
        got["suggestions"][0],
        suggestion("forbid", "enhances", "control", "control")
    );
    // The hand-written suggestions agree with the templates of research R8.
    for s in got["suggestions"].as_array().unwrap() {
        let f = |k: &str| s[k].as_str().unwrap();
        assert_eq!(*s, suggestion(f("rule"), f("ref_type"), f("from"), f("to")));
    }
}

/// Acceptance 4: no suggestion duplicates an existing constraint (the `min`/`max` of
/// `enhances` enhancement → control and `part-of` control → family are stated in the schema).
#[test]
fn existing_constraints_suppress_suggestions() {
    let got = profile_json(&load_fixture("nist-slice"), None);
    for s in got["suggestions"].as_array().unwrap() {
        let key = (
            s["ref_type"].as_str().unwrap(),
            s["from"].as_str().unwrap(),
            s["to"].as_str().unwrap(),
        );
        assert_ne!(key, ("enhances", "enhancement", "control"));
        assert_ne!(key, ("part-of", "control", "family"));
    }
}

#[test]
fn ref_type_selects_one_type() {
    let corpus = load_fixture("nist-slice");
    let got = profile_json(&corpus, Some("part-of"));
    let want = read_json("nist-slice/expected/profile.json");
    assert_eq!(got["ref_types"], json!([want["ref_types"][2]]));
    let all = read_json("nist-slice/expected/suggestions.json");
    let part_of: Vec<Value> = all
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["ref_type"] == "part-of")
        .cloned()
        .collect();
    assert_eq!(part_of.len(), 4);
    assert_eq!(got["suggestions"], Value::Array(part_of));
}

#[test]
fn unknown_ref_type_is_refused_with_a_suggestion() {
    let got = profile_json(&load_fixture("nist-slice"), Some("enhance"));
    assert_eq!(got["ref_types"], json!([]));
    assert_eq!(got["suggestions"], json!([]));
    assert_eq!(
        got["refused"],
        json!({
            "rule": "ref.unknown-type",
            "value": "enhance",
            "message": "no reference type `enhance` in the schema",
            "fix": "pass a reference type of the schema: enhances, incorporated-into, part-of, related",
            "suggestion": "enhances"
        })
    );
}

// --- T052: nist-slice-wrong-enhances (acceptance 1) ----------------------------------------------

/// The `enhances` profile with the two wrong links `ctl-qx-17 -> ctl-qx-18` and
/// `ctl-qx-17 -> ctl-qx-19` (frontmatter lines 14 and 15 of controls/qx/qx-17.md).
fn wrong_enhances_profile() -> Value {
    let clean = read_json("nist-slice/expected/profile.json");
    json!({
        "ref_type": "enhances",
        "class": "hard",
        "total": 16,
        "pairs": [
            {
                "from_type": "control",
                "to_type": "control",
                "count": 2,
                "sources": 1,
                "per_document": {"min": 0, "max": 2},
                "by_kind": kinds(2, 0, 0, 0),
                "examples": [
                    ex("ctl-qx-17", "ctl-qx-18", "controls/qx/qx-17.md", 14),
                    ex("ctl-qx-17", "ctl-qx-19", "controls/qx/qx-17.md", 15)
                ],
                "constraints": []
            },
            clean["ref_types"][0]["pairs"][0]
        ]
    })
}

#[test]
fn wrong_enhances_shows_control_to_control() {
    let corpus = load_fixture("nist-slice-wrong-enhances");
    let got = profile_json(&corpus, Some("enhances"));
    assert_eq!(got["ref_types"], json!([wrong_enhances_profile()]));
    // control is now a source type of enhances: control → enhancement and control → family
    // become forbid suggestions; control → control occurs, so it is not one.
    assert_eq!(
        got["suggestions"],
        json!([
            suggestion("forbid", "enhances", "control", "enhancement"),
            suggestion("forbid", "enhances", "control", "family"),
            suggestion("forbid", "enhances", "enhancement", "enhancement"),
            suggestion("forbid", "enhances", "enhancement", "family"),
            suggestion("forbid", "enhances", "family", "control"),
        ])
    );
    // The other reference types are those of the clean slice.
    let all = profile_json(&corpus, None);
    let clean = read_json("nist-slice/expected/profile.json");
    let mut want = clean["ref_types"].clone();
    want[0] = wrong_enhances_profile();
    assert_list(&all["ref_types"], &want, "ref_types");
}

// --- T052: invoicing -----------------------------------------------------------------------------

/// Hand-derived from the invoicing files (every `refs` entry and reference marker):
/// requires: procedure → rule 13 (all section → section; per procedure: archiving 2,
/// credit-note 1, customer-onboarding 3, dunning 3, invoice-approval 2, invoice-issuing 2),
/// rule → regulation 7 (every rule; retention 2), rule → rule 2 (late-interest, reminders);
/// uses-term: definition → definition 4 (all but def-invoice), procedure → definition 7 (all
/// but archiving; dunning 3), rule → definition 9 (8 in frontmatter plus the section marker of
/// rule-payment-terms#grace-period; credit-notes 2, payment-terms 3, reminders 2, retention 0);
/// see-also: none.
#[test]
fn invoicing_profile() {
    let got = profile_json(&load_fixture("invoicing"), None);
    let want = json!([
        {
            "ref_type": "requires",
            "class": "hard",
            "total": 22,
            "pairs": [
                {
                    "from_type": "procedure", "to_type": "rule", "count": 13, "sources": 6,
                    "per_document": {"min": 1, "max": 3},
                    "by_kind": kinds(0, 0, 0, 13),
                    "examples": [
                        ex("proc-archiving#step-1", "rule-retention#period", "procedures/archiving.md", 11),
                        ex("proc-archiving#step-2", "rule-retention#storage", "procedures/archiving.md", 18),
                        ex("proc-credit-note#step-1", "rule-credit-notes#corrections", "procedures/credit-note.md", 14)
                    ],
                    "constraints": ["Every procedure carries out at least one rule."]
                },
                {
                    "from_type": "rule", "to_type": "regulation", "count": 7, "sources": 6,
                    "per_document": {"min": 1, "max": 2},
                    "by_kind": kinds(0, 0, 0, 7),
                    "examples": [
                        ex("rule-credit-notes#corrections", "reg-vat-invoicing#article-2", "rules/credit-notes.md", 15),
                        ex("rule-invoice-content#required-fields", "reg-vat-invoicing#article-1", "rules/invoice-content.md", 14),
                        ex("rule-late-interest#rate", "reg-late-payment-act#article-4", "rules/late-interest.md", 14)
                    ],
                    "constraints": []
                },
                {
                    "from_type": "rule", "to_type": "rule", "count": 2, "sources": 2,
                    "per_document": {"min": 0, "max": 1},
                    "by_kind": kinds(0, 0, 0, 2),
                    "examples": [
                        ex("rule-late-interest#rate", "rule-payment-terms#grace-period", "rules/late-interest.md", 15),
                        ex("rule-reminders#first-reminder", "rule-payment-terms#standard-term", "rules/reminders.md", 15)
                    ],
                    "constraints": []
                }
            ]
        },
        {"ref_type": "see-also", "class": "soft", "total": 0, "pairs": []},
        {
            "ref_type": "uses-term",
            "class": "soft",
            "total": 20,
            "pairs": [
                {
                    "from_type": "definition", "to_type": "definition", "count": 4, "sources": 4,
                    "per_document": {"min": 0, "max": 1},
                    "by_kind": kinds(4, 0, 0, 0),
                    "examples": [
                        ex("def-credit-note", "def-invoice", "definitions/credit-note.md", 9),
                        ex("def-due-date", "def-invoice", "definitions/due-date.md", 9),
                        ex("def-grace-period", "def-due-date", "definitions/grace-period.md", 9)
                    ],
                    "constraints": []
                },
                {
                    "from_type": "procedure", "to_type": "definition", "count": 7, "sources": 5,
                    "per_document": {"min": 0, "max": 3},
                    "by_kind": kinds(7, 0, 0, 0),
                    "examples": [
                        ex("proc-credit-note", "def-credit-note", "procedures/credit-note.md", 7),
                        ex("proc-customer-onboarding", "def-invoice", "procedures/customer-onboarding.md", 7),
                        ex("proc-dunning", "def-due-date", "procedures/dunning.md", 7)
                    ],
                    "constraints": []
                },
                {
                    "from_type": "rule", "to_type": "definition", "count": 9, "sources": 5,
                    "per_document": {"min": 0, "max": 3},
                    "by_kind": kinds(8, 0, 1, 0),
                    "examples": [
                        ex("rule-credit-notes", "def-credit-note", "rules/credit-notes.md", 7),
                        ex("rule-credit-notes", "def-invoice", "rules/credit-notes.md", 8),
                        ex("rule-invoice-content", "def-invoice", "rules/invoice-content.md", 7)
                    ],
                    "constraints": []
                }
            ]
        }
    ]);
    assert_list(&got["ref_types"], &want, "ref_types");
}

/// FR-023 on invoicing (declared types definition, instructions, procedure, regulation, rule;
/// 006 added `instructions` to the example schema, with no document of that type here):
/// requires has source types {procedure, rule} and target types {regulation, rule}; uses-term
/// has source types {definition, procedure, rule} and target type {definition}. The `min = 1`
/// on procedure → rule is already in the schema; regulation → procedure is neither a source nor
/// a target pair of requires (and is forbidden by `class:hard` already).
#[test]
fn invoicing_suggestions() {
    let got = profile_json(&load_fixture("invoicing"), None);
    let want = json!([
        suggestion("forbid", "requires", "definition", "regulation"),
        suggestion("forbid", "requires", "definition", "rule"),
        suggestion("forbid", "requires", "instructions", "regulation"),
        suggestion("forbid", "requires", "instructions", "rule"),
        suggestion("forbid", "requires", "procedure", "definition"),
        suggestion("forbid", "requires", "procedure", "instructions"),
        suggestion("forbid", "requires", "procedure", "procedure"),
        suggestion("forbid", "requires", "procedure", "regulation"),
        suggestion("forbid", "requires", "regulation", "regulation"),
        suggestion("forbid", "requires", "regulation", "rule"),
        suggestion("forbid", "requires", "rule", "definition"),
        suggestion("forbid", "requires", "rule", "instructions"),
        suggestion("forbid", "requires", "rule", "procedure"),
        suggestion("min", "requires", "rule", "regulation"),
        suggestion("max", "requires", "rule", "rule"),
        suggestion("max", "uses-term", "definition", "definition"),
        suggestion("forbid", "uses-term", "definition", "instructions"),
        suggestion("forbid", "uses-term", "definition", "procedure"),
        suggestion("forbid", "uses-term", "definition", "regulation"),
        suggestion("forbid", "uses-term", "definition", "rule"),
        suggestion("forbid", "uses-term", "instructions", "definition"),
        suggestion("forbid", "uses-term", "procedure", "instructions"),
        suggestion("forbid", "uses-term", "procedure", "procedure"),
        suggestion("forbid", "uses-term", "procedure", "regulation"),
        suggestion("forbid", "uses-term", "procedure", "rule"),
        suggestion("forbid", "uses-term", "regulation", "definition"),
        suggestion("forbid", "uses-term", "rule", "instructions"),
        suggestion("forbid", "uses-term", "rule", "procedure"),
        suggestion("forbid", "uses-term", "rule", "regulation"),
        suggestion("forbid", "uses-term", "rule", "rule"),
    ]);
    assert_list(&got["suggestions"], &want, "suggestions");
}

// --- T052: untyped documents ---------------------------------------------------------------------

/// The nist-slice files plus two untyped documents: `note-review` (related → ctl-qx-17) and
/// `note-index` (related → note-review).
fn with_untyped() -> Corpus {
    let mut corpus = load_fixture("nist-slice");
    corpus.insert_file(
        RelPath::new("notes/review.md").unwrap(),
        "---\nid: note-review\ntitle: Review note\nrefs:\n  related: [ctl-qx-17]\n---\n\n# Review note\n",
    );
    corpus.insert_file(
        RelPath::new("notes/index.md").unwrap(),
        "---\nid: note-index\ntitle: Index\nrefs:\n  related: [note-review]\n---\n\n# Index\n",
    );
    corpus
}

#[test]
fn untyped_documents_are_none_and_never_suggested() {
    let got = profile_json(&with_untyped(), None);
    let clean = read_json("nist-slice/expected/profile.json");
    let related = &got["ref_types"][3];
    assert_eq!(related["ref_type"], "related");
    assert_eq!(related["total"], 9);
    let pairs = related["pairs"].as_array().unwrap();
    assert_eq!(pairs.len(), 4);
    // `(none)` sorts before every type name (`(` is below the letters).
    assert_eq!(
        pairs[0],
        json!({
            "from_type": "(none)", "to_type": "(none)", "count": 1, "sources": 1,
            "per_document": {"min": 0, "max": 1},
            "by_kind": kinds(1, 0, 0, 0),
            "examples": [ex("note-index", "note-review", "notes/index.md", 5)],
            "constraints": []
        })
    );
    assert_eq!(
        pairs[1],
        json!({
            "from_type": "(none)", "to_type": "control", "count": 1, "sources": 1,
            "per_document": {"min": 0, "max": 1},
            "by_kind": kinds(1, 0, 0, 0),
            "examples": [ex("note-review", "ctl-qx-17", "notes/review.md", 5)],
            "constraints": []
        })
    );
    assert_eq!(pairs[2], clean["ref_types"][3]["pairs"][0]);
    assert_eq!(pairs[3], clean["ref_types"][3]["pairs"][1]);
    // No suggestion names `(none)`, and the suggestions are those of the clean slice.
    assert_list(
        &got["suggestions"],
        &read_json("nist-slice/expected/suggestions.json"),
        "suggestions",
    );
}

// --- T053: SC-009 --------------------------------------------------------------------------------

/// `corpus` with every suggestion of `suggestions` appended to `schema_text`.
fn with_suggestions(corpus: &Corpus, schema_text: &str, suggestions: &Value) -> Corpus {
    let mut toml = schema_text.to_string();
    for s in suggestions.as_array().unwrap() {
        toml.push('\n');
        toml.push_str(s["toml"].as_str().unwrap());
    }
    let schema = parse_schema(&toml).unwrap_or_else(|e| panic!("suggestions parse: {e:?}"));
    let mut out = Corpus::new(schema);
    for (p, t) in corpus.files() {
        out.insert_file(p.clone(), t);
    }
    out
}

/// Findings as comparable values.
fn findings(corpus: &Corpus) -> Vec<Value> {
    validate(corpus)
        .result
        .findings
        .iter()
        .map(|f| serde_json::to_value(f).unwrap())
        .collect()
}

fn assert_no_new_finding(name: &str, corpus: &Corpus, schema_text: &str) -> usize {
    let got = profile_json(corpus, None);
    let suggestions = &got["suggestions"];
    let after = with_suggestions(corpus, schema_text, suggestions);
    assert_eq!(
        findings(&after),
        findings(corpus),
        "{name}: the suggestions created a finding"
    );
    suggestions.as_array().unwrap().len()
}

#[test]
fn suggestions_add_no_finding_on_any_fixture() {
    let mut checked = BTreeMap::new();
    for (name, corpus) in corpora_with_schema() {
        let schema_text = fs::read_to_string(fixture_dir(&name).join("plumb.toml")).unwrap();
        let n = assert_no_new_finding(&name, &corpus, &schema_text);
        checked.insert(name, n);
    }
    // The clean NIST-like and invoicing fixtures are among them, with their suggestions.
    assert_eq!(checked["nist-slice"], 22);
    assert_eq!(checked["invoicing"], 30);
    assert!(
        checked.values().filter(|n| **n > 0).count() >= 5,
        "{checked:?}"
    );
}

#[test]
fn suggestions_add_no_finding_on_the_generated_corpus() {
    let g = plumb_fixtures::with_mentions(1, 300);
    let mut corpus = Corpus::new(parse_schema(&g.schema).unwrap());
    for (p, t) in &g.files {
        corpus.insert_file(RelPath::new(p).unwrap(), t);
    }
    let n = assert_no_new_finding("generated", &corpus, &g.schema);
    assert!(n > 0);
}

/// The eval's acceptance shape: the suggestions computed on the clean slice, applied to the
/// slice with the two wrong links, report exactly those links as `constraint.forbid` at the
/// references; nothing else changes.
#[test]
fn clean_suggestions_catch_the_wrong_links() {
    let clean = load_fixture("nist-slice");
    let suggestions = profile_json(&clean, None)["suggestions"].clone();
    let wrong = load_fixture("nist-slice-wrong-enhances");
    let schema_text =
        fs::read_to_string(fixture_dir("nist-slice-wrong-enhances").join("plumb.toml")).unwrap();
    assert!(findings(&wrong).is_empty());
    let after = with_suggestions(&wrong, &schema_text, &suggestions);
    let got = findings(&after);
    let desc = "No document of type control has a reference of type enhances to a document of type control (observed by plumb ref-profile).";
    let finding = |line: u32, value: &str| {
        json!({
            "path": "controls/qx/qx-17.md",
            "line": line,
            "rule": "constraint.forbid",
            "value": value,
            "message": format!("constraint \"{desc}\": a control must not have `enhances` references to a control"),
            "fix": "remove this reference, or change its type to one the constraint allows"
        })
    };
    assert_eq!(got.len(), 2, "{got:#?}");
    for (g, (line, value)) in got.iter().zip([(14, "ctl-qx-18"), (15, "ctl-qx-19")]) {
        let want = finding(line, value);
        for (k, v) in want.as_object().unwrap() {
            assert_eq!(&g[k], v, "{k}");
        }
    }
}

// --- FR-024 / determinism ------------------------------------------------------------------------

#[test]
fn profile_is_identical_for_any_insertion_order() {
    let base = load_fixture("invoicing");
    let mut files: Vec<(RelPath, String)> = base
        .files()
        .iter()
        .map(|(p, t)| (p.clone(), t.clone()))
        .collect();
    files.reverse();
    let mut c = Corpus::new(base.schema.clone());
    for (p, t) in files {
        c.insert_file(p, &t);
    }
    assert_eq!(profile_json(&c, None), profile_json(&base, None));
}

// --- Review round 1: `class:` selectors state `forbid` and `max` only --------------------------

/// Invoicing with two `class:hard` constraints added: a minimum on rule → regulation (a
/// class-level minimum does not state one for `requires`: the `min` suggestion stays) and a
/// maximum on rule → rule (it covers `requires`: the `max` suggestion goes).
#[test]
fn class_selectors_state_forbid_and_max_only() {
    let base = load_fixture("invoicing");
    let schema_text = fs::read_to_string(fixture_dir("invoicing").join("plumb.toml")).unwrap();
    let extra = "\n[[constraints]]\ndescription = \"Rules rest on regulations.\"\nfrom = \"rule\"\nto = \"regulation\"\nselector = \"class:hard\"\nmin = 1\n\n[[constraints]]\ndescription = \"At most one hard link between rules.\"\nfrom = \"rule\"\nto = \"rule\"\nselector = \"class:hard\"\nmax = 1\n";
    let mut corpus = Corpus::new(parse_schema(&format!("{schema_text}{extra}")).unwrap());
    for (p, t) in base.files() {
        corpus.insert_file(p.clone(), t);
    }
    let got = profile_json(&corpus, Some("requires"));
    let rules: Vec<(&str, &str, &str)> = got["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["rule"] != "forbid")
        .map(|s| {
            (
                s["rule"].as_str().unwrap(),
                s["from"].as_str().unwrap(),
                s["to"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(rules, [("min", "rule", "regulation")]);
    // Both apply to their pairs, by description.
    let pairs = &got["ref_types"][0]["pairs"];
    assert_eq!(
        pairs[1]["constraints"],
        json!(["Rules rest on regulations."])
    );
    assert_eq!(
        pairs[2]["constraints"],
        json!(["At most one hard link between rules."])
    );
}
