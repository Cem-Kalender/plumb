//! 012 T010 (US1; spec FR-004, SC-002; research R2 "Exactness"): the report of `plumb anchor`
//! equals the diff of the full mention state before and after the write.
//!
//! For every unanchored heading (level 2–6, outside containers) of every `ab012-*` fixture
//! present, of the `ab012-anchor` variants of the spec's fixture paragraph (with records), and of
//! `semantic-anchor`, the anchor is planned as a dry run (headings the anchor refuses are skipped)
//! and its
//! `mention_changes` is compared with a diff computed here, independently, from the public
//! `mentions::mentions` with `MentionsRequest { targets: &[], touched: false, all: true }` on the
//! corpus before and after the applied plan: every list of `plumb mentions --all` except the
//! corpus-wide aggregates `common_terms` and `common_names`; positions of the anchored file at or
//! below the marker line one line down; elements matched by list and place ((path, line, column)
//! for occurrences, (path, line, target) and their order on the line for unused markers, (path,
//! key) for local keys, the whole element otherwise); every member compared. The dry run's plan is
//! the write's (FR-005); rows D19 and D24 compare the two reports.

mod common;

use std::collections::BTreeMap;

use common::{corpus_from_files, fixture_dir, layered_files, load_fixture};
use plumb_core::Corpus;
use plumb_core::edit::anchor::{AnchorRequest, anchor, headings};
use plumb_core::mentions::{MentionsRequest, mentions};
use serde_json::{Value, json};

/// The lists of the report (spec FR-004), `local_keys` included once US3 emits it.
const LISTS: [&str; 9] = [
    "ambiguous_keys",
    "ambiguous_names",
    "ambiguous_paths",
    "entries",
    "local_keys",
    "undefined",
    "unresolved_paths",
    "unused_markers",
    "unused_notlinks",
];

fn all(c: &Corpus) -> Value {
    let run = mentions(
        c,
        &MentionsRequest {
            targets: &[],
            touched: false,
            all: true,
        },
    );
    serde_json::to_value(&run.result).unwrap()
}

/// The place of an element of `list` (without the order among equal places).
fn place(list: &str, e: &Value) -> String {
    match list {
        "entries" | "undefined" | "unresolved_paths" | "ambiguous_paths" => {
            json!([e["path"], e["line"], e["column"]]).to_string()
        }
        "unused_markers" => json!([e["path"], e["line"], e["target"]]).to_string(),
        "local_keys" => json!([e["path"], e["key"]]).to_string(),
        _ => e.to_string(),
    }
}

/// The elements of `list` keyed by (place, order among the elements with that place).
fn keyed(list: &str, elements: &[Value]) -> BTreeMap<(String, usize), Value> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for e in elements {
        let p = place(list, e);
        let n = seen.entry(p.clone()).or_default();
        out.insert((p, *n), e.clone());
        *n += 1;
    }
    out
}

/// `e` in after-write coordinates: a line of `file` at or below `marker` is one more.
fn shifted(e: &Value, file: &str, marker: u64) -> Value {
    let mut e = e.clone();
    if e["path"] == file
        && let Some(l) = e["line"].as_u64()
        && l >= marker
    {
        e["line"] = json!(l + 1);
    }
    e
}

/// The members in which two elements differ.
fn differing(a: &Value, b: &Value) -> Vec<String> {
    let (a, b) = (a.as_object().unwrap(), b.as_object().unwrap());
    let mut keys: Vec<String> = a
        .keys()
        .chain(b.keys())
        .filter(|k| a.get(*k) != b.get(*k))
        .cloned()
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

/// A move: `source` differs, and every other differing member is a command built from it.
fn is_move(a: &Value, b: &Value) -> bool {
    let d = differing(a, b);
    d.iter().any(|k| k == "source")
        && d.iter()
            .all(|k| ["source", "link_command", "notlink_command"].contains(&k.as_str()))
}

/// The diff of the two `mentions --all` results, in the report's shape, its lists sorted as
/// canonical JSON for the comparison.
fn full_diff(before: &Value, after: &Value, file: &str, marker: u64) -> Value {
    let (mut added, mut removed, mut changed) = (Vec::new(), Vec::new(), Vec::new());
    let mut by_status: BTreeMap<String, u64> = BTreeMap::new();
    let mut other = 0;
    let mut moved = 0;
    for list in LISTS {
        let of = |v: &Value| -> Vec<Value> { v[list].as_array().cloned().unwrap_or_default() };
        let b: Vec<Value> = of(before)
            .iter()
            .map(|e| shifted(e, file, marker))
            .collect();
        let b = keyed(list, &b);
        let a = keyed(list, &of(after));
        for (k, e) in &a {
            match b.get(k) {
                Some(x) if x == e => {}
                Some(x) => {
                    if is_move(x, e) {
                        moved += 1;
                    }
                    changed.push(json!({"list": list, "before": x, "after": e}));
                }
                None => {
                    if list == "entries" {
                        *by_status
                            .entry(e["status"].as_str().unwrap().to_string())
                            .or_default() += 1;
                    } else {
                        other += 1;
                    }
                    added.push(json!({"list": list, "element": e}));
                }
            }
        }
        for (k, e) in &b {
            if !a.contains_key(k) {
                removed.push(json!({"list": list, "element": e}));
            }
        }
    }
    let n = |s: &str| by_status.get(s).copied().unwrap_or(0);
    let counts = json!({
        "added": {"unlinked": n("unlinked"), "linked": n("linked"), "marked": n("marked"),
                  "dismissed": n("dismissed"), "other": other},
        "removed": removed.len(), "changed": changed.len(), "moved": moved,
    });
    json!({"added": canonical(added), "removed": canonical(removed),
           "changed": canonical(changed), "counts": counts})
}

fn canonical(mut v: Vec<Value>) -> Vec<Value> {
    v.sort_by_key(|x| x.to_string());
    v
}

/// The report with its lists in the canonical order of [`full_diff`].
fn canonical_report(r: &Value) -> Value {
    let list = |k: &str| canonical(r[k].as_array().cloned().unwrap_or_default());
    json!({"added": list("added"), "removed": list("removed"), "changed": list("changed"),
           "counts": r["counts"]})
}

/// Every unanchored heading of `c` as (path, heading text, line).
fn unanchored(c: &Corpus) -> Vec<(String, String, u32)> {
    let parsed = c.parse();
    let mut out = Vec::new();
    for d in &parsed.documents {
        let text = &c.files()[&d.path];
        for h in headings(text, d.managed.as_ref()) {
            let Some(t) = h.text.as_deref() else { continue };
            if h.nested
                || !(2..=6).contains(&h.level)
                || d.sections.iter().any(|s| s.heading_line == h.line)
            {
                continue;
            }
            out.push((d.path.to_string(), t.to_string(), h.line));
        }
    }
    out
}

/// The property on every unanchored heading of `c`; the number of headings checked.
fn check(name: &str, c: &Corpus) -> usize {
    let before = all(c);
    let mut checked = 0;
    for (path, heading, line) in unanchored(c) {
        let run = anchor(
            c,
            &AnchorRequest {
                scope: &path,
                heading: &heading,
                line: Some(line),
                dry_run: true,
                ..AnchorRequest::default()
            },
        );
        if run.result.refused.is_some() {
            continue;
        }
        let r = serde_json::to_value(&run.result).unwrap();
        let report = r
            .get("mention_changes")
            .unwrap_or_else(|| panic!("{name} {path}:{line}: no mention_changes in {r}"));
        let after = run.plan.apply(c);
        let marker = r["line"].as_u64().unwrap();
        let want = full_diff(&before, &all(&after), &path, marker);
        assert_eq!(
            canonical_report(report),
            want,
            "{name}: anchoring {path}:{line} {heading:?}"
        );
        checked += 1;
    }
    checked
}

/// `from` replaced by `to` (exactly once) in `files[path]`.
fn edit(files: &mut BTreeMap<String, String>, path: &str, from: &str, to: &str) {
    let text = files.get_mut(path).unwrap();
    assert_eq!(text.matches(from).count(), 1, "{path}: {from:?}");
    *text = text.replacen(from, to, 1);
}

/// The records of rows D1–D8 as `plumb.notlinks`.
const RECORDS: &str = concat!(
    "{\"plumb_notlinks\":1}\n",
    "{\"from\":\"note-ferry\",\"to\":\"dec:B9\",\"text\":\"B9\",\"reason\":\"r\"}\n",
    "{\"from\":\"note-ferry\",\"to\":\"note-quay\",\"text\":\"note-quay\",\"reason\":\"r\"}\n",
    "{\"from\":\"note-ferry\",\"to\":\"path:\",\"text\":\"old.md\",\"reason\":\"r\"}\n",
    "{\"from\":\"note-ferry\",\"to\":\"reg-dec\",\"text\":\"B2\",\"reason\":\"r\"}\n",
    "{\"from\":\"note-ferry#fares\",\"to\":\"note-quay\",\"text\":\"note-quay\",\"reason\":\"r\"}\n",
    "{\"from\":\"note-quay\",\"to\":\"reg-dec\",\"text\":\"B2\",\"reason\":\"r\"}\n",
    "{\"from\":\"note-pier\",\"to\":\"note-quay\",\"text\":\"note-quay\",\"reason\":\"unused\"}\n",
);

/// The `ab012-anchor` variants of the spec's fixture paragraph, each also with D1–D8's records.
fn variants() -> Vec<(String, Corpus)> {
    let base = layered_files("ab012-anchor", None);
    let names = |n: &str| {
        let mut f = base.clone();
        edit(
            &mut f,
            "plumb.toml",
            "addresses = \"see-also\"\n",
            &format!("addresses = \"see-also\"\nnames = {n}\n"),
        );
        edit(
            &mut f,
            "notes/quay.md",
            "The quay opens at six.\nBoats moor at the east wall.\n",
            "The quay's Crossing is short.\nSee Crossing for the timetable.\n",
        );
        f
    };
    let d15 = names("[{ headings = true }]");
    let mut d16 = names("[\"code\", { headings = true }]");
    edit(
        &mut d16,
        "notes/pier.md",
        "title: Pier notes\n",
        "title: Pier notes\ncode: Crossing\n",
    );
    let mut d18 = base.clone();
    edit(&mut d18, "notes/quay.md", "The quay opens at six.\n", "");
    edit(
        &mut d18,
        "notes/quay.md",
        "title: Quay notes\n",
        "title: Quay notes\nrefs: {see-also: [reg-dec#rules]}\n",
    );
    let mut d22 = base.clone();
    edit(
        &mut d22,
        "plumb.toml",
        "registers = [\"reg-dec\"]\n",
        "registers = [\"reg-dec\"]\nsections = [\"reg-dec#log\"]\n",
    );
    edit(
        &mut d22,
        "regs/decisions.md",
        "## Rules\n",
        "## Pending\n\n| Key | Decision |\n|-----|----------|\n| B3 | Night boats sail with two crew. |\n\n## Rules\n",
    );
    edit(
        &mut d22,
        "notes/ferry.md",
        "note-quay and decision B2.",
        "note-quay and the last decision.",
    );
    edit(
        &mut d22,
        "notes/ferry.md",
        "Decision B9 is still open",
        "One decision is still open",
    );
    edit(
        &mut d22,
        "notes/quay.md",
        "Quay terms B1 and B2 hold.",
        "Quay terms B1, B2 and B3 hold.",
    );
    let mut d26 = base.clone();
    edit(
        &mut d26,
        "notes/ferry.md",
        "## Crossing\n",
        "## Crossing\n<!-- plumb:see-also note-quay -->\n",
    );
    let mut out = Vec::new();
    for (name, files) in [
        ("base", base.clone()),
        ("d15", d15),
        ("d16", d16),
        ("d18", d18),
        ("d22", d22),
        ("d26", d26),
    ] {
        out.push((format!("ab012-anchor/{name}"), corpus_from_files(&files)));
        let mut c = corpus_from_files(&files);
        c.set_notlinks(RECORDS, false);
        out.push((format!("ab012-anchor/{name}+records"), c));
    }
    out
}

/// Every `ab012-*` fixture directory present (later stories add theirs), and `semantic-anchor`.
fn fixtures() -> Vec<String> {
    let root = fixture_dir("");
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_str().unwrap().to_string())
        .filter(|n| n.starts_with("ab012-") && root.join(n).join("plumb.toml").is_file())
        .collect();
    names.sort();
    names.push("semantic-anchor".to_string());
    names
}

#[test]
fn report_equals_full_diff() {
    let mut total = 0;
    for name in fixtures() {
        let mut c = load_fixture(&name);
        if let Ok(text) = std::fs::read_to_string(fixture_dir(&name).join("plumb.notlinks")) {
            c.set_notlinks(&text, false);
        }
        total += check(&name, &c);
    }
    for (name, c) in variants() {
        let n = check(&name, &c);
        assert!(n > 0, "{name}: no heading anchored");
        total += n;
    }
    assert!(total >= 30, "only {total} anchors checked");
}
