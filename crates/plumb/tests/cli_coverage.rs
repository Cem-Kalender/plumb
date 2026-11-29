//! 003 US2 `plumb coverage` (T043, T044): text and JSON goldens written by hand from
//! contracts/cli.md, contracts/output-json.md and data-model.md; `--covered` with witness and
//! path; usage errors (exit 2), refusals (exit 1), the warning on a corpus with findings; the L3
//! truth set of the eval on the generated 2,000-file corpus; and determinism (shuffled listing,
//! 1 and 8 threads) through the CLI.

mod common;

use std::path::Path;

use common::{assert_deterministic, fixture_dir, generated_corpus, run_cli};
use plumb::fs::WalkdirLister;

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

const Q4_TEXT: &str = "\
Uncovered: 3 of 14 procedure sections have no upstream path over class:hard to any of 10 regulation nodes.
  proc-credit-note#step-2  procedures/credit-note.md:19
  proc-dunning#step-3  procedures/dunning.md:32
  proc-invoice-issuing#step-2  procedures/invoice-issuing.md:19
Covers declared references only; text that names an item without a reference: plumb mentions.
";

/// Spec US2 scenario 1 (invoicing Q4 shape), text.
#[test]
fn invoicing_q4_text() {
    let out = assert_deterministic(
        &[
            "coverage",
            "--from",
            "procedure",
            "--from-kind",
            "section",
            "--to",
            "regulation",
        ],
        &fixture_dir("invoicing"),
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout, Q4_TEXT);
    assert_eq!(out.stderr, "");
}

const Q4_JSON: &str = r#"{
  "plumb_format": 1,
  "command": "coverage",
  "complete": true,
  "result": {
    "request": {
      "from": {
        "doc_types": [
          "procedure"
        ],
        "kind": "section",
        "where": []
      },
      "to": {
        "doc_types": [
          "regulation"
        ],
        "kind": "any",
        "where": []
      },
      "via": [
        "class:hard"
      ],
      "via_types": [
        "requires"
      ],
      "direction": "upstream",
      "max_depth": null,
      "covered": false
    },
    "from_count": 14,
    "to_count": 10,
    "covered_count": 11,
    "uncovered_count": 3,
    "uncovered": [
      {
        "address": "proc-credit-note#step-2",
        "kind": "section",
        "doc_type": "procedure",
        "path": "procedures/credit-note.md",
        "line": 19
      },
      {
        "address": "proc-dunning#step-3",
        "kind": "section",
        "doc_type": "procedure",
        "path": "procedures/dunning.md",
        "line": 32
      },
      {
        "address": "proc-invoice-issuing#step-2",
        "kind": "section",
        "doc_type": "procedure",
        "path": "procedures/invoice-issuing.md",
        "line": 19
      }
    ],
    "covered": null,
    "graph_findings": 0,
    "covers": "declared",
    "refused": null
  },
  "errors": []
}
"#;

/// Spec US2 scenario 1, JSON (contracts/output-json.md `CoverageResult`).
#[test]
fn invoicing_q4_json() {
    let out = assert_deterministic(
        &[
            "--format",
            "json",
            "coverage",
            "--to",
            "regulation",
            "--from-kind",
            "section",
            "--from",
            "procedure",
        ],
        &fixture_dir("invoicing"),
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout, Q4_JSON);
}

const COVERED_TEXT: &str = "\
Uncovered: 3 of 6 src sections have no downstream path over class:hard, class:soft from any of 4 mid nodes.
  src-p#art-1  srcs/p.md:9
  src-p#art-2  srcs/p.md:14
  src-p#para-1  srcs/p.md:19
Covered:
  src-q#art-1  1  mid-m  via src-q contains src-q#art-1, mid-m -requires-> src-q
  src-q#art-2  1  mid-m  via src-q contains src-q#art-2, mid-m -requires-> src-q
  src-r#art-1  1  mid-n  via mid-n#y -relates-> src-r#art-1, mid-n contains mid-n#y
Covers declared references only; text that names an item without a reference: plumb mentions.
";

const COVERED_ARGS: &[&str] = &[
    "coverage",
    "--from",
    "src",
    "--from-kind",
    "section",
    "--to",
    "mid",
    "--via",
    "class:soft",
    "--via",
    "class:hard",
    "--direction",
    "downstream",
    "--covered",
];

/// FR-017 / data-model.md `CoveredEntry`: witness, distance and path (coverage-containment,
/// expected/down-sections-to-mid-both-classes.json).
#[test]
fn covered_text() {
    let out = assert_deterministic(COVERED_ARGS, &fixture_dir("coverage-containment"));
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout, COVERED_TEXT);
}

const COVERED_JSON: &str = r#"{
  "plumb_format": 1,
  "command": "coverage",
  "complete": true,
  "result": {
    "request": {
      "from": {
        "doc_types": [
          "src"
        ],
        "kind": "section",
        "where": []
      },
      "to": {
        "doc_types": [
          "mid"
        ],
        "kind": "any",
        "where": []
      },
      "via": [
        "class:hard",
        "class:soft"
      ],
      "via_types": [
        "relates",
        "requires",
        "see-also",
        "uses-term"
      ],
      "direction": "downstream",
      "max_depth": null,
      "covered": true
    },
    "from_count": 6,
    "to_count": 4,
    "covered_count": 3,
    "uncovered_count": 3,
    "uncovered": [
      {
        "address": "src-p#art-1",
        "kind": "section",
        "doc_type": "src",
        "path": "srcs/p.md",
        "line": 9
      },
      {
        "address": "src-p#art-2",
        "kind": "section",
        "doc_type": "src",
        "path": "srcs/p.md",
        "line": 14
      },
      {
        "address": "src-p#para-1",
        "kind": "section",
        "doc_type": "src",
        "path": "srcs/p.md",
        "line": 19
      }
    ],
    "covered": [
      {
        "address": "src-q#art-1",
        "kind": "section",
        "doc_type": "src",
        "path": "srcs/q.md",
        "line": 9,
        "witness": "mid-m",
        "distance": 1,
        "witness_path": [
          {
            "from": "src-q",
            "to": "src-q#art-1",
            "kind": "contains",
            "type": null,
            "path": null,
            "line": null
          },
          {
            "from": "mid-m",
            "to": "src-q",
            "kind": "ref",
            "type": "requires",
            "path": "mids/m.md",
            "line": 7
          }
        ]
      },
      {
        "address": "src-q#art-2",
        "kind": "section",
        "doc_type": "src",
        "path": "srcs/q.md",
        "line": 14,
        "witness": "mid-m",
        "distance": 1,
        "witness_path": [
          {
            "from": "src-q",
            "to": "src-q#art-2",
            "kind": "contains",
            "type": null,
            "path": null,
            "line": null
          },
          {
            "from": "mid-m",
            "to": "src-q",
            "kind": "ref",
            "type": "requires",
            "path": "mids/m.md",
            "line": 7
          }
        ]
      },
      {
        "address": "src-r#art-1",
        "kind": "section",
        "doc_type": "src",
        "path": "srcs/r.md",
        "line": 9,
        "witness": "mid-n",
        "distance": 1,
        "witness_path": [
          {
            "from": "mid-n#y",
            "to": "src-r#art-1",
            "kind": "ref",
            "type": "relates",
            "path": "mids/n.md",
            "line": 11
          },
          {
            "from": "mid-n",
            "to": "mid-n#y",
            "kind": "contains",
            "type": null,
            "path": null,
            "line": null
          }
        ]
      }
    ],
    "graph_findings": 0,
    "covers": "declared",
    "refused": null
  },
  "errors": []
}
"#;

#[test]
fn covered_json() {
    let mut args = vec!["--format", "json"];
    args.extend_from_slice(COVERED_ARGS);
    let out = assert_deterministic(&args, &fixture_dir("coverage-containment"));
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout, COVERED_JSON);
}

/// Field conditions and the depth limit in the header (NIST cov-controls-never-related call 1;
/// spec US2 scenario 3).
#[test]
fn nist_header_with_conditions_and_depth() {
    let out = assert_deterministic(
        &[
            "coverage",
            "--from",
            "control",
            "--from-kind",
            "file",
            "--from-where",
            "status=active",
            "--to",
            "control,enhancement",
            "--to-where",
            "status=active",
            "--via",
            "related",
            "--direction",
            "downstream",
            "--max-depth",
            "1",
        ],
        &fixture_dir("nist-slice"),
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout,
        "Uncovered: 2 of 7 control files with status=active have no downstream path over related within 1 reference from any of 42 control or enhancement nodes with status=active.\n  \
         ctl-wk-68  controls/wk/wk-68.md:1\n  \
         ctl-wk-70  controls/wk/wk-70.md:1\n\
         Covers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
}

/// The empty X and the empty Y set are stated (spec edge case).
#[test]
fn empty_sets_are_stated() {
    let dir = fixture_dir("coverage-containment");
    let out = plumb(
        &[
            "coverage",
            "--from",
            "need",
            "--from-where",
            "status=retired",
            "--to",
            "src",
        ],
        &dir,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout,
        "Uncovered: 0 of 0 need nodes with status=retired have no upstream path over class:hard to any of 9 src nodes.\n\
         No node matches `from`: there is nothing to cover.\n\
         Covers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
    let out = plumb(
        &[
            "coverage",
            "--from",
            "need",
            "--from-kind",
            "file",
            "--to",
            "mid",
            "--to-where",
            "title=Nope",
        ],
        &dir,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout,
        "Uncovered: 4 of 4 need files have no upstream path over class:hard to any of 0 mid nodes with title=Nope.\n  \
         need-a  needs/a.md:1\n  \
         need-b  needs/b.md:1\n  \
         need-c  needs/c.md:1\n  \
         need-d  needs/d.md:1\n\
         No node matches `to`: every selected node is uncovered.\n\
         Covers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
}

/// Usage errors (exit 2): `--max-depth 0`, a missing `--from*` or `--to*`, an unknown
/// `--direction`. Nothing on stdout.
#[test]
fn usage_errors() {
    let dir = fixture_dir("coverage-containment");
    for args in [
        &[
            "coverage",
            "--from",
            "need",
            "--to",
            "src",
            "--max-depth",
            "0",
        ][..],
        &["coverage", "--to", "src"][..],
        &["coverage", "--from", "need"][..],
        &["coverage"][..],
        &[
            "coverage",
            "--from",
            "need",
            "--to",
            "src",
            "--direction",
            "sideways",
        ][..],
        &["coverage", "--from-kind", "files", "--to", "src"][..],
    ] {
        let out = plumb(args, &dir);
        assert_eq!(out.code, 2, "{args:?}: {}", out.stdout);
        assert_eq!(out.stdout, "", "{args:?}");
        assert!(!out.stderr.is_empty(), "{args:?}");
    }
    // A kind or condition alone satisfies the requirement.
    let out = plumb(
        &["coverage", "--from-kind", "file", "--to-where", "title=A"],
        &dir,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
}

/// Refusals (exit 1) with the closest name (FR-017).
#[test]
fn refusals() {
    let dir = fixture_dir("coverage-containment");
    let out = assert_deterministic(&["coverage", "--from", "nedd", "--to", "src"], &dir);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "error: unknown-doc-type: `nedd` (in `from`) is not a document type in plumb.toml [nedd] — fix: use document types from plumb.toml: definition, instructions, mid, need, procedure, regulation, rule, src (did you mean `need`?)\n\
         plumb coverage: query refused\n"
    );
    let out = plumb(
        &[
            "coverage", "--from", "need", "--to", "src", "--via", "relate",
        ],
        &dir,
    );
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "error: ref.unknown-type: `relate` is not a reference type in plumb.toml [relate] — fix: use reference types from plumb.toml, `class:hard` or `class:soft`: relates, requires, see-also, uses-term, class:hard, class:soft (did you mean `relates`?)\n\
         plumb coverage: query refused\n"
    );
    let out = plumb(
        &[
            "coverage",
            "--from",
            "need",
            "--from-where",
            "status",
            "--to",
            "src",
        ],
        &dir,
    );
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "error: invalid-selector: `status` is not a field condition [status] — fix: write `<field>=<value>` or `<field>!=<value>`\n\
         plumb coverage: query refused\n"
    );
    let out = plumb(
        &[
            "--format",
            "json",
            "coverage",
            "--from",
            "mid",
            "--from-where",
            "stauts=active",
            "--to",
            "src",
        ],
        &dir,
    );
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        r#"{
  "plumb_format": 1,
  "command": "coverage",
  "complete": true,
  "result": {
    "request": {
      "from": {
        "doc_types": [
          "mid"
        ],
        "kind": "any",
        "where": [
          {
            "field": "stauts",
            "op": "=",
            "value": "active"
          }
        ]
      },
      "to": {
        "doc_types": [
          "src"
        ],
        "kind": "any",
        "where": []
      },
      "via": [
        "class:hard"
      ],
      "via_types": [],
      "direction": "upstream",
      "max_depth": null,
      "covered": false
    },
    "from_count": 0,
    "to_count": 0,
    "covered_count": 0,
    "uncovered_count": 0,
    "uncovered": [],
    "covered": null,
    "graph_findings": 0,
    "covers": "declared",
    "refused": {
      "rule": "unknown-field",
      "value": "stauts",
      "message": "none of mid declares the field `stauts` (in `from`)",
      "fix": "use a field declared for the selected document types: defines, title"
    }
  },
  "errors": []
}
"#
    );
}

/// Spec US2 scenario 7 / FR-019: on a corpus with findings the result is computed on the graph as
/// built and warns. impact-errors: `procedures/no-id.md` (no ID) and the two `rule-twin` files are
/// documents without a node (3), and both `twice` sections of `rules/dup.md` are sections without
/// a node (2): 5. `proc-p#step-1` requires `rule-payment-terms#limits`; the rule nodes are
/// `rule-dup`, `rule-payment-terms` and its two sections.
#[test]
fn findings_warning() {
    let out = assert_deterministic(
        &[
            "coverage",
            "--from",
            "procedure",
            "--from-kind",
            "section",
            "--to",
            "rule",
            "--covered",
        ],
        &fixture_dir("impact-errors"),
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout,
        "Uncovered: 0 of 1 procedure section have no upstream path over class:hard to any of 4 rule nodes.\n\
         Covered:\n  \
         proc-p#step-1  1  rule-payment-terms#limits  via proc-p#step-1 -requires-> rule-payment-terms#limits\n\
         Warning: 5 declared documents, sections or references are missing from the graph, so paths may be missing: run `plumb validate`.\n\
         Covers declared references only; text that names an item without a reference: plumb mentions.\n"
    );
}

/// Schema errors are exit 3 as for every command.
#[test]
fn schema_error_is_exit_3() {
    let target = fixture_dir("schema-errors/invalid-toml");
    let out = plumb(&["coverage", "--from", "", "--to", ""], &target);
    assert_eq!(out.code, 3, "{}{}", out.stdout, out.stderr);
}

/// T043 / spec US2 scenario 2: on the eval's corpus (seed 2026, 2,000 files) the regulation
/// sections that no procedure reaches downstream over hard references are exactly the eval's L3
/// truth set (42 addresses, `tests/fixtures/coverage-l3/truth.json`, copied from the eval).
#[test]
fn l3_truth_set_on_the_generated_corpus() {
    let truth: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("coverage-l3").join("truth.json")).unwrap(),
    )
    .unwrap();
    let want: Vec<&str> = truth["expected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(want.len(), 42);
    let dir = generated_corpus(2026, 2000);
    let args = [
        "--format",
        "json",
        "coverage",
        "--from",
        "regulation",
        "--from-kind",
        "section",
        "--to",
        "procedure",
        "--direction",
        "downstream",
    ];
    let out = plumb(&args, dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let got: Vec<&str> = v["result"]["uncovered"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["address"].as_str().unwrap())
        .collect();
    assert_eq!(got, want);
    assert_eq!(v["result"]["uncovered_count"], 42);
    assert_eq!(v["result"]["graph_findings"], 0);
    assert_eq!(v["complete"], true);
}

/// Lead decision (US2 review): `--*-where-eq` / `--*-where-ne` split at the first `=`, so a value
/// may contain `!=` or `=`; the human form keeps its rule (first `!=`, else first `=`).
#[test]
fn unambiguous_condition_forms() {
    let dir = fixture_dir("nist-slice");
    let where_of = |args: &[&str]| -> serde_json::Value {
        let mut full = vec!["--format", "json", "coverage", "--to", ""];
        full.extend_from_slice(args);
        let out = plumb(&full, &dir);
        assert_eq!(out.code, 0, "{args:?}: {}", out.stdout);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert!(v["result"]["refused"].is_null());
        v["result"]["request"]["from"]["where"].clone()
    };
    // The review's repro: an `=` value containing `!=`.
    assert_eq!(
        where_of(&["--from", "control", "--from-where-eq", "title=a!=b"]),
        serde_json::json!([{"field": "title", "op": "=", "value": "a!=b"}])
    );
    assert_eq!(
        where_of(&["--from", "control", "--from-where-ne", "title=x=y!=z"]),
        serde_json::json!([{"field": "title", "op": "!=", "value": "x=y!=z"}])
    );
    // Order: `--from-where`, then `-eq`, then `-ne`.
    assert_eq!(
        where_of(&[
            "--from-where-ne",
            "status=withdrawn",
            "--from-where-eq",
            "code=WK-68",
            "--from-where",
            "title!=a=b",
        ]),
        serde_json::json!([
            {"field": "title", "op": "!=", "value": "a=b"},
            {"field": "code", "op": "=", "value": "WK-68"},
            {"field": "status", "op": "!=", "value": "withdrawn"}
        ])
    );
    // Selection: exactly the control whose code is WK-68 (file and sections).
    let out = plumb(
        &[
            "--format",
            "json",
            "coverage",
            "--from",
            "control",
            "--from-kind",
            "file",
            "--from-where-eq",
            "code=WK-68",
            "--to-where-ne",
            "status=active",
        ],
        &dir,
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["from_count"], 1);
    // No `=` at all: refused as invalid-selector (exit 1), like the human form.
    let out = plumb(&["coverage", "--from-where-eq", "title", "--to", ""], &dir);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.starts_with("error: invalid-selector: `title`"),
        "{}",
        out.stdout
    );
}
