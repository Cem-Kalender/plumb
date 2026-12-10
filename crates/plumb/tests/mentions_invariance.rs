//! 003 T021 (SC-007, FR-008; plan.md Constitution Check, Principle V): mentions are advisory.
//! On every fixture corpus, four variants are run through the CLI:
//!
//! - the `[mentions]` table off (removed when the fixture has one) or on (generated: every
//!   declared field as a name field, terms enabled when the schema has `[terms]`);
//! - the mention markers as the fixture has them, or with injected markers: after every mention
//!   an inline marker naming its target (so it becomes marked), and in every section with a
//!   blank line after its marker block, a marker-block line (naming a target mentioned in the
//!   section, else an unknown address, an unused marker) in place of that blank line, so no line
//!   number moves.
//!
//! The marker variant is "re-locked" in the only sense that keeps the fixture's state: a lock
//! node's `src` and a snapshot entry's text that matched the file before the injection are
//! replaced by the injected file's (the lock as `plumb lock` would have written it had the
//! markers been there); fingerprints ignore markers and stay as committed.
//!
//! `validate`, `check`, `stale`, `lock --check`, `status`, `graph`, the stop hook, `impact` and
//! `requirements` (with and without `--soft`, for the corpus's addresses) and `impact --changed`
//! (for its files) must give the same exit codes and JSON results in all four variants, minus
//! the advisory fields (`mentions`; status's `next_step` only when one side's is
//! `link-mentions`) and the injected marker text inside
//! returned texts. The test also checks that the variants really differ in their mentions
//! (more mentions with the table, marked mentions with the markers), so it cannot pass because
//! nothing changed.
//!
//! 006 T027 (US2, FR-014): path mentions are in every variant of the fixtures that have them
//! (code spans and link destinations naming corpus files, e.g. `ordinary-links`,
//! `path-mentions`, `instruction-files`); the marker variant injects a marker after each path
//! mention's code span or inline link, so path mentions change from unlinked to marked, and the
//! test checks that this happens in several fixtures. Adding path mentions to an unchanged
//! corpus (pre-006 versus now) is covered by `guard_006`: `validate`, `graph` and `lock` stay
//! byte-identical on every pre-006 fixture while `mentions --all` gains them.
//!
//! 006 T035 (US3 scenario 8, FR-062): two more variants per fixture, both with the generated
//! table: a `plumb.notlinks` recording every unlinked mention (so they are all dismissed), and
//! the names in the table form with a `scope` and `case = "ignore"`. Neither may change a
//! result or exit code of the commands above (the advisory fields aside); the test checks that
//! records really dismiss mentions in several fixtures.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::fixture_dir;
use plumb::Env;
use plumb::fs::{WalkdirLister, load_corpus};
use plumb_core::model::Address;
use rayon::prelude::*;
use serde_json::Value;

/// Every fixture directory (at any depth) with a `plumb.toml` that parses, sorted.
fn fixtures() -> Vec<(String, PathBuf)> {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf)>) {
        if dir.join("plumb.toml").is_file()
            && let Ok(t) = std::fs::read_to_string(dir.join("plumb.toml"))
            && plumb_core::schema::parse_schema(&t).is_ok()
        {
            out.push((rel.to_string(), dir.to_path_buf()));
        }
        let mut subdirs: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_dir())
            .collect();
        subdirs.sort();
        for p in subdirs {
            let name = p.file_name().unwrap().to_str().unwrap().to_string();
            let rel = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            walk(&p, &rel, out);
        }
    }
    let mut out = Vec::new();
    walk(&fixture_dir(""), "", &mut out);
    out
}

/// Every file below `dir`, relative path → bytes.
fn read_tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut rels = Vec::new();
    fn walk(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                out.push(p.strip_prefix(root).unwrap().to_path_buf());
            }
        }
    }
    walk(dir, dir, &mut rels);
    rels.into_iter()
        .map(|r| {
            let s = r
                .components()
                .map(|c| c.as_os_str().to_str().unwrap())
                .collect::<Vec<_>>()
                .join("/");
            let bytes = std::fs::read(dir.join(&r)).unwrap();
            (s, bytes)
        })
        .collect()
}

fn write_tree(files: &BTreeMap<String, Vec<u8>>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (rel, bytes) in files {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    dir
}

/// `plumb.toml` without a `[mentions]` table.
fn without_mentions(toml: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for line in toml.split_inclusive('\n') {
        let t = line.trim();
        if t.starts_with('[') {
            skip = t == "[mentions]";
        }
        if !skip {
            out.push_str(line);
        }
    }
    out
}

/// A `[mentions]` table using every declared field (except the terms field) as a name field,
/// the first reference type for addresses and, with `[terms]`, the last one for terms.
fn with_mentions(toml: &str) -> String {
    let base = without_mentions(toml);
    let schema = plumb_core::schema::parse_schema(&base).unwrap();
    let mut names: Vec<String> = schema
        .doc_types
        .values()
        .flat_map(|d| d.fields.keys().cloned())
        .filter(|f| !schema.is_reserved_field(f))
        .collect();
    names.sort();
    names.dedup();
    let types: Vec<&String> = schema.ref_types.keys().collect();
    let mut t = String::from("\n[mentions]\n");
    if let Some(first) = types.first() {
        t.push_str(&format!("addresses = \"{first}\"\n"));
    }
    if schema.terms.is_some()
        && let Some(last) = types.last()
    {
        t.push_str(&format!("terms = \"{last}\"\n"));
    }
    let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    t.push_str(&format!("names = [{}]\n", quoted.join(", ")));
    let mut out = base;
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&t);
    out
}

/// [`with_mentions`] with every name in the 006 table form: matched in files of the first
/// document type and below `rules/`, case-insensitively.
fn with_scoped_mentions(toml: &str) -> String {
    let t = with_mentions(toml);
    let schema = plumb_core::schema::parse_schema(&without_mentions(toml)).unwrap();
    let first = schema.doc_types.keys().next().cloned().unwrap_or_default();
    t.lines()
        .map(|l| match l.strip_prefix("names = [") {
            Some(rest) => {
                let names: Vec<String> = rest
                    .trim_end_matches(']')
                    .split(", ")
                    .filter(|n| !n.is_empty())
                    .map(|n| {
                        format!(
                            "{{ field = {n}, scope = [\"type:{first}\", \"rules/**\"], case = \"ignore\" }}"
                        )
                    })
                    .collect();
                format!("names = [{}]\n", names.join(", "))
            }
            None => format!("{l}\n"),
        })
        .collect()
}

/// A `plumb.notlinks` recording every unlinked mention of the corpus in `dir`.
fn notlinks_for_all(dir: &Path) -> Option<String> {
    let (code, out) = run(dir, &["mentions"], "");
    if code != 0 {
        return None;
    }
    let v: Value = serde_json::from_str(&out).ok()?;
    let s = |m: &Value, k: &str| m[k].as_str().unwrap_or_default().to_string();
    // Sorted by key, as plumb writes the file.
    let mut keys: Vec<(String, String, String)> = v["result"]["entries"]
        .as_array()?
        .iter()
        .map(|m| (s(m, "source"), s(m, "target"), s(m, "text")))
        .collect();
    if keys.is_empty() {
        return None;
    }
    keys.sort();
    keys.dedup();
    let lines: Vec<String> = keys
        .iter()
        .map(|(f, t, x)| {
            format!(
                "{{\"from\":{},\"to\":{},\"text\":{},\"reason\":\"invariance check\"}}",
                Value::from(f.as_str()),
                Value::from(t.as_str()),
                Value::from(x.as_str())
            )
        })
        .collect();
    Some(format!("{{\"plumb_notlinks\":1}}\n{}\n", lines.join("\n")))
}

/// The byte offset of 1-based `line` and `column` (Unicode scalar values) in `text`.
fn offset(text: &str, line: u32, column: u32) -> usize {
    let start: usize = text
        .split_inclusive('\n')
        .take(line as usize - 1)
        .map(str::len)
        .sum();
    start
        + text[start..]
            .char_indices()
            .nth(column as usize - 1)
            .map_or(0, |(i, _)| i)
}

fn is_marker_line(l: &str) -> bool {
    let t = l.trim();
    t.starts_with("<!--") && t.ends_with("-->") && t[4..].trim_start().starts_with("plumb:")
}

/// The corpus files of `dir` (as the CLI loads them) that get injected mention markers, with
/// their new text, and the number of markers injected.
fn inject(dir: &Path) -> (BTreeMap<String, String>, usize) {
    let corpus = load_corpus(dir, &WalkdirLister).unwrap();
    let parsed = corpus.parse();
    let (all, _) = plumb_core::mentions::all(&corpus, &parsed);
    let snapshot = corpus
        .snapshot
        .as_deref()
        .and_then(|t| plumb_core::snapshot::read(t).ok());
    let mut out = BTreeMap::new();
    let mut injected = 0;
    for d in &parsed.documents {
        let Some(text) = corpus.files().get(&d.path) else {
            continue;
        };
        // Only files unchanged since the lock, whose snapshot texts are current: a marker added
        // to changed text would (rightly) show in its old → new diff.
        let src = plumb_core::canon::source_hash(text);
        let untouched = corpus.lock.as_ref().is_none_or(|l| {
            l.nodes
                .values()
                .any(|n| n.path == d.path && n.src.as_deref() == Some(src.as_str()))
        });
        let current = snapshot.as_ref().is_none_or(|s| {
            s.entries.iter().all(|(a, e)| {
                d.id.as_ref().is_none_or(|id| a.doc_id() != id.as_str())
                    || plumb_core::snapshot::node_text(&corpus, &parsed, a).as_deref()
                        == Some(e.text.as_str())
            })
        });
        // 012 FR-043: a marker in a generated file is the finding `generated.marker` (a
        // regeneration drops it), so generated files get none.
        if !untouched || !current || corpus.is_generated(&d.path) {
            continue;
        }
        let mut inserts: BTreeMap<usize, String> = BTreeMap::new();
        for m in all.iter().filter(|m| m.path == d.path) {
            let at = offset(text, m.line, m.column);
            let mut end = at + m.text.len();
            if text.get(at..end) != Some(m.text.as_str()) {
                continue; // e.g. a reference-style link (located at the link)
            }
            if m.kind == plumb_core::mentions::MentionKind::Path {
                // 006: after the code span's closing backticks or the inline link's `)` (a
                // marker inside the span would be code, inside the destination a new path).
                let code = text[..at].trim_end_matches(' ').ends_with('`');
                let rest = &text[end..];
                let line_end = rest.find('\n').unwrap_or(rest.len());
                let skip = if code {
                    let spaces = rest.len() - rest.trim_start_matches(' ').len();
                    let ticks = rest[spaces..].len() - rest[spaces..].trim_start_matches('`').len();
                    (ticks > 0).then_some(spaces + ticks)
                } else {
                    rest[..line_end].find(')').map(|i| i + 1)
                };
                let Some(skip) = skip else { continue };
                end += skip;
            }
            inserts
                .entry(end)
                .or_insert_with(|| format!("<!-- plumb:mention {} -->", m.target));
        }
        // Marker-block lines in place of the blank line after a section's marker block.
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        let mut replace: BTreeMap<usize, String> = BTreeMap::new();
        if let Some(id) = &d.id {
            for s in &d.sections {
                let mut i = s.heading_line as usize; // index of the line after the heading
                while i < lines.len() && is_marker_line(lines[i]) {
                    i += 1;
                }
                if i + 1 < lines.len() && lines[i].trim().is_empty() {
                    let own = Address::section(id, &s.anchor);
                    let target = all
                        .iter()
                        .find(|m| m.path == d.path && m.source == own)
                        .map_or("zz-none".to_string(), |m| m.target.to_string());
                    replace.insert(i, format!("<!-- plumb:mention {target} -->\n"));
                }
            }
        }
        if inserts.is_empty() && replace.is_empty() {
            continue;
        }
        injected += inserts.len() + replace.len();
        let mut new = String::new();
        let mut pos = 0;
        for (i, l) in lines.iter().enumerate() {
            let end = pos + l.len();
            if let Some(r) = replace.get(&i) {
                new.push_str(r);
            } else {
                let mut last = pos;
                for (at, ins) in inserts.range(pos..end) {
                    // Never at a line start: a comment there would start an HTML block.
                    if *at == pos {
                        continue;
                    }
                    new.push_str(&text[last..*at]);
                    new.push_str(ins);
                    last = *at;
                }
                new.push_str(&text[last..end]);
            }
            pos = end;
        }
        out.insert(d.path.to_string(), new);
    }
    (out, injected)
}

/// The lock and snapshot of the marker variant: `src` and snapshot texts that matched the
/// files before the injection now match the injected files.
fn relock(
    files: &mut BTreeMap<String, Vec<u8>>,
    before: &plumb_core::Corpus,
    injected: &BTreeMap<String, String>,
    dir_after: &Path,
) {
    use plumb_core::canon::source_hash;
    if let Some(lock) = files.get("plumb.lock").cloned() {
        let text = String::from_utf8(lock).unwrap();
        let mut out = String::new();
        for line in text.split_inclusive('\n') {
            let mut v: Value = match serde_json::from_str(line.trim_end()) {
                Ok(v) => v,
                Err(_) => {
                    out.push_str(line);
                    continue;
                }
            };
            if let (Some(path), Some(src)) = (v["path"].as_str(), v["src"].as_str())
                && let Some(new) = injected.get(path)
                && let Some(old) = before
                    .files()
                    .get(&plumb_core::model::RelPath::new(path).unwrap())
                && source_hash(old) == src
            {
                v["src"] = Value::String(source_hash(&plumb_core::normalize(new)));
                out.push_str(&serde_json::to_string(&v).unwrap());
                out.push('\n');
                continue;
            }
            out.push_str(line);
        }
        files.insert("plumb.lock".into(), out.into_bytes());
    }
    if let Some(snap) = files.get("plumb.snapshot").cloned() {
        let text = String::from_utf8(snap).unwrap();
        if let Ok(mut s) = plumb_core::snapshot::read(&text) {
            let after = load_corpus(dir_after, &WalkdirLister).unwrap();
            let (pb, pa) = (before.parse(), after.parse());
            for (a, e) in s.entries.iter_mut() {
                if plumb_core::snapshot::node_text(before, &pb, a).as_deref() == Some(&e.text)
                    && let Some(t) = plumb_core::snapshot::node_text(&after, &pa, a)
                {
                    e.text = t;
                }
            }
            files.insert(
                "plumb.snapshot".into(),
                plumb_core::snapshot::render(&s).into_bytes(),
            );
        }
    }
}

fn run(dir: &Path, args: &[&str], stdin: &str) -> (i32, String) {
    let env = Env {
        cwd: dir.to_path_buf(),
        lister: &WalkdirLister,
        threads: Some(1),
        claude_project_dir: Some(dir.to_path_buf()),
        home: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb", "--format", "json"];
    full.extend_from_slice(args);
    let code = plumb::run_io(full, &env, &mut stdin.as_bytes(), &mut out, &mut err);
    (code, String::from_utf8(out).unwrap())
}

/// Remove every `<!-- plumb:mention <x> -->` from `s`.
fn strip_markers(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("<!-- plumb:mention ") {
        let Some(j) = rest[i..].find(" -->") else {
            break;
        };
        out.push_str(&rest[..i]);
        rest = &rest[i + j + 4..];
    }
    out.push_str(rest);
    out
}

fn normalize(v: &mut Value) {
    match v {
        Value::String(s) => *s = strip_markers(s),
        Value::Array(a) => a.iter_mut().for_each(normalize),
        Value::Object(o) => o.values_mut().for_each(normalize),
        _ => {}
    }
}

/// The comparable form of one command's JSON output: advisory fields removed, injected marker
/// text removed from strings, the temporary directory replaced.
fn comparable(dir: &Path, out: &str) -> Value {
    let out = out.replace(dir.to_str().unwrap(), "<DIR>");
    let mut v: Value = serde_json::from_str(&out).unwrap_or(Value::String(out.clone()));
    if let Some(r) = v.get_mut("result").and_then(Value::as_object_mut) {
        r.remove("mentions");
        r.remove("covers");
        // 006 FR-025: advisory, like `mentions`.
        r.remove("notlinks_problems");
    }
    normalize(&mut v);
    v
}

/// `status`'s next step is compared too, unless one side's is `link-mentions` (the one
/// advisory step): then both sides' next steps are left out.
fn next_step_unless_link_mentions(a: &Value, b: &Value) -> (Value, Value) {
    let kind = |v: &Value| v["result"]["next_step"]["kind"].clone();
    let (mut a, mut b) = (a.clone(), b.clone());
    if kind(&a) == "link-mentions" || kind(&b) == "link-mentions" {
        for v in [&mut a, &mut b] {
            if let Some(r) = v.get_mut("result").and_then(Value::as_object_mut) {
                r.remove("next_step");
            }
        }
    }
    (a, b)
}

/// Every command's (exit code, comparable JSON), keyed by the command line.
type Outputs = BTreeMap<String, (i32, Value)>;

fn outputs(dir: &Path) -> Outputs {
    let mut out = BTreeMap::new();
    let mut put = |args: &[&str], stdin: &str| {
        let (code, text) = run(dir, args, stdin);
        out.insert(args.join(" "), (code, comparable(dir, &text)));
    };
    for c in ["validate", "check", "stale", "status", "graph"] {
        put(&[c], "");
    }
    put(&["lock", "--check"], "");
    // The addresses and files of the graph (as the variant without anything injected has
    // them; the graph is compared too).
    let (_, graph) = run(dir, &["graph"], "");
    let g: Value = serde_json::from_str(&graph).unwrap_or(Value::Null);
    let mut addrs: Vec<String> = Vec::new();
    let mut paths: Vec<String> = Vec::new();
    for n in g["result"]["nodes"].as_array().into_iter().flatten() {
        if let Some(a) = n["address"].as_str() {
            addrs.push(a.to_string());
        }
        if n["kind"] == "file"
            && let Some(p) = n["path"].as_str()
        {
            paths.push(p.to_string());
        }
    }
    for a in addrs.iter().take(40) {
        for cmd in ["impact", "requirements"] {
            put(&[cmd, "--", a], "");
            put(&[cmd, "--soft", "--", a], "");
        }
    }
    for p in paths.iter().take(15) {
        put(&["impact", "--changed", "--", p], "");
    }
    // Last: on `complete` the stop hook records the lock.
    let stop = std::fs::read_to_string(fixture_dir("hooks/stdin/stop.json"))
        .unwrap()
        .replace("{CWD}", dir.to_str().unwrap())
        .replace("{TRANSCRIPT}", "/dev/null");
    put(&["hook", "claude", "stop"], &stop);
    out
}

/// (mentions, marked, marked path mentions, dismissed) of `plumb mentions --all`.
type Counts = (u64, u64, u64, u64);

/// The [`Counts`] of `plumb mentions --all` in `dir`.
fn mention_counts(dir: &Path) -> Counts {
    let (_, out) = run(dir, &["mentions", "--all"], "");
    let v: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
    let c = &v["result"]["counts"];
    let n = |k: &str| c[k].as_u64().unwrap_or(0);
    let marked_paths = v["result"]["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["kind"] == "path" && m["status"] == "marked")
        .count() as u64;
    (
        n("unlinked") + n("linked") + n("marked"),
        n("marked"),
        marked_paths,
        n("dismissed"),
    )
}

#[test]
fn mentions_change_no_result_and_no_exit_code() {
    // 006 (T027, FR-014): fixtures whose committed text has path mentions (code spans and link
    // destinations naming corpus files) are run as they are, so their path mentions are part
    // of every variant; the marker variant also marks path mentions.
    // Besides every fixture: invoicing without its snapshot, so the lock is out of date (next
    // step `lock`) while the corpus has an unlinked mention; a leak of mentions into the
    // lock-is-current decision turns it into `none` there.
    let mut cases: Vec<(String, PathBuf, bool)> =
        fixtures().into_iter().map(|(n, r)| (n, r, false)).collect();
    cases.push((
        "invoicing (no plumb.snapshot)".into(),
        fixture_dir("invoicing"),
        true,
    ));
    // The fixtures run in parallel; each returns its counts.
    let per_case: Vec<[usize; 5]> = cases
        .par_iter()
        .map(|(name, root, drop_snapshot)| invariance(name, root, *drop_snapshot))
        .collect();
    let fixtures_run = per_case.len();
    let [
        compared,
        more_with_table,
        marked_with_markers,
        marked_paths,
        dismissed_with_records,
    ] = per_case.iter().fold([0; 5], |mut a, c| {
        a.iter_mut().zip(c).for_each(|(a, c)| *a += c);
        a
    });
    eprintln!(
        "{fixtures_run} fixtures, {compared} comparisons; more mentions with the table in {more_with_table}, marked mentions with the markers in {marked_with_markers}"
    );
    assert!(fixtures_run > 40, "{fixtures_run} fixtures");
    assert!(compared > 5_000, "{compared} comparisons");
    // The variants really differ in their mentions: the comparison is not vacuous.
    assert!(more_with_table > 10, "{more_with_table}");
    assert!(marked_with_markers > 10, "{marked_with_markers}");
    assert!(marked_paths > 3, "{marked_paths}");
    assert!(dismissed_with_records > 10, "{dismissed_with_records}");
}

/// One case of [`mentions_change_no_result_and_no_exit_code`]: its variants compared; returns
/// (comparisons, more mentions with the table, marked mentions with the markers, marked path
/// mentions with the markers, dismissed mentions with the records).
fn invariance(name: &str, root: &Path, drop_snapshot: bool) -> [usize; 5] {
    let mut compared = 0;
    let (mut more_with_table, mut marked_with_markers, mut marked_paths) = (0, 0, 0);
    let mut dismissed_with_records = 0;
    let mut original = read_tree(root);
    if drop_snapshot {
        original.remove("plumb.snapshot");
    }
    let toml = String::from_utf8(original["plumb.toml"].clone()).unwrap();
    let tomls = [without_mentions(&toml), with_mentions(&toml)];
    // Inject with the table on (most mentions); the same files for both tables.
    let mut on = original.clone();
    on.insert("plumb.toml".into(), tomls[1].clone().into_bytes());
    let probe = write_tree(&on);
    let (injected_files, injected) = inject(probe.path());
    let before = load_corpus(probe.path(), &WalkdirLister).unwrap();
    let mut variants: Vec<(String, BTreeMap<String, Vec<u8>>)> = Vec::new();
    for (ti, t) in tomls.iter().enumerate() {
        let mut files = original.clone();
        files.insert("plumb.toml".into(), t.clone().into_bytes());
        variants.push((format!("table {ti} markers 0"), files.clone()));
        if injected > 0 {
            for (p, text) in &injected_files {
                files.insert(p.clone(), text.clone().into_bytes());
            }
            let after = write_tree(&files);
            relock(&mut files, &before, &injected_files, after.path());
            variants.push((format!("table {ti} markers 1"), files));
        }
    }
    // 006 (US3 scenario 8): every unlinked mention recorded as not a link; scoped names.
    let mut files = original.clone();
    files.insert("plumb.toml".into(), tomls[1].clone().into_bytes());
    let probe = write_tree(&files);
    if let Some(text) = notlinks_for_all(probe.path()) {
        files.insert("plumb.notlinks".into(), text.into_bytes());
        variants.push(("table 1 notlinks".into(), files));
    }
    if plumb_core::schema::parse_schema(&with_scoped_mentions(&toml)).is_ok() {
        let mut files = original.clone();
        files.insert(
            "plumb.toml".into(),
            with_scoped_mentions(&toml).into_bytes(),
        );
        variants.push(("table 1 scoped".into(), files));
    }
    // The variants run in parallel too (the largest fixture would otherwise be the tail).
    let runs: Vec<(String, Outputs, Counts)> = variants
        .into_par_iter()
        .map(|(label, files)| {
            let dir = write_tree(&files);
            (label, outputs(dir.path()), mention_counts(dir.path()))
        })
        .collect();
    let mut base: Option<(String, Outputs, Counts)> = None;
    for (label, got, counts) in runs {
        match &base {
            None => base = Some((label, got, counts)),
            Some((base_label, want, base_counts)) => {
                for (cmd, (code, value)) in &got {
                    let (wcode, wvalue) = &want[cmd];
                    let (value, wvalue) = &next_step_unless_link_mentions(value, wvalue);
                    assert_eq!(
                        code, wcode,
                        "{name}: exit code of `{cmd}` differs ({label} vs {base_label})"
                    );
                    assert_eq!(
                        value, wvalue,
                        "{name}: result of `{cmd}` differs ({label} vs {base_label})"
                    );
                    compared += 1;
                }
                assert_eq!(got.len(), want.len(), "{name}");
                if label.starts_with("table 1") && counts.0 > base_counts.0 {
                    more_with_table += 1;
                }
                if label.ends_with("markers 1") && counts.1 > base_counts.1 {
                    marked_with_markers += 1;
                }
                if label.ends_with("markers 1") && counts.2 > base_counts.2 {
                    marked_paths += 1;
                }
                if label.ends_with("notlinks") && counts.3 > 0 {
                    dismissed_with_records += 1;
                }
            }
        }
    }
    [
        compared,
        more_with_table,
        marked_with_markers,
        marked_paths,
        dismissed_with_records,
    ]
}

/// The JSON entries of `v[key]` as comparable values.
fn entries(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

/// One list, three views (review follow-up to T033): on every fixture with the generated
/// `[mentions]` table, `impact <a>`'s `mentions` (the inbound scan with its prefilter) equals
/// `plumb mentions`' unlinked entries whose target is a queried item or a listed dependent, and
/// `requirements <a>`'s equals `plumb mentions <a>`' (the mentions in the item's own text), for
/// every graph address (up to 40 per fixture) and with and without `--soft`. Includes
/// `terms/mentions`, whose `rules/sigma-dot.md` names a term only as `ΝΌΜΟΣ.Α` (a final sigma
/// that lowercasing the whole text reads as `σ`).
#[test]
fn mentions_agree_with_impact_and_requirements() {
    // The fixtures run in parallel; each returns (comparisons, non-empty, final sigma seen).
    let per_fixture: Vec<(usize, usize, bool)> = fixtures()
        .par_iter()
        .map(|(name, root)| agreement(name, root))
        .collect();
    let compared: usize = per_fixture.iter().map(|f| f.0).sum();
    let nonempty: usize = per_fixture.iter().map(|f| f.1).sum();
    let sigma_seen = per_fixture.iter().any(|f| f.2);
    eprintln!("{compared} comparisons, {nonempty} with mentions");
    assert!(sigma_seen, "the final-sigma case is compared");
    assert!(compared > 1_000, "{compared}");
    assert!(nonempty > 50, "{nonempty}");
}

/// One fixture of [`mentions_agree_with_impact_and_requirements`].
fn agreement(name: &str, root: &Path) -> (usize, usize, bool) {
    let (mut compared, mut nonempty) = (0, 0);
    let mut sigma_seen = false;
    let mut files = read_tree(root);
    let toml = String::from_utf8(files["plumb.toml"].clone()).unwrap();
    files.insert("plumb.toml".into(), with_mentions(&toml).into_bytes());
    let dir = write_tree(&files);
    let dir = dir.path();
    let (code, out) = run(dir, &["mentions"], "");
    if code != 0 {
        return (0, 0, false); // input or schema errors: nothing to compare
    }
    let all: Value = serde_json::from_str(&out).unwrap();
    let all = entries(&all["result"]["entries"]);
    let (_, graph) = run(dir, &["graph"], "");
    let g: Value = serde_json::from_str(&graph).unwrap();
    let addrs: Vec<String> = g["result"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n["address"].as_str().map(str::to_string))
        .collect();
    for a in addrs.iter().take(40) {
        for soft in [false, true] {
            let mut args = vec!["impact"];
            if soft {
                args.push("--soft");
            }
            args.extend(["--", a.as_str()]);
            let (_, out) = run(dir, &args, "");
            let r: Value = serde_json::from_str(&out).unwrap();
            let r = &r["result"];
            let changed = entries(&r["changed"]);
            let deps: Vec<Value> = ["direct", "transitive", "soft"]
                .iter()
                .flat_map(|k| entries(&r[*k]))
                .collect();
            let mut targets: Vec<&str> = changed.iter().filter_map(Value::as_str).collect();
            targets.extend(deps.iter().filter_map(|e| e["address"].as_str()));
            let want: Vec<Value> = all
                .iter()
                .filter(|m| targets.contains(&m["target"].as_str().unwrap()))
                .cloned()
                .collect();
            let got = entries(&r["mentions"]);
            assert_eq!(got, want, "{name}: {}", args.join(" "));
            sigma_seen |= got.iter().any(|m| m["path"] == "rules/sigma-dot.md");
            nonempty += usize::from(!got.is_empty());
            compared += 1;
        }
        let (_, out) = run(dir, &["requirements", "--", a], "");
        let r: Value = serde_json::from_str(&out).unwrap();
        let (_, out) = run(dir, &["mentions", "--", a], "");
        let m: Value = serde_json::from_str(&out).unwrap();
        let got = entries(&r["result"]["mentions"]);
        assert_eq!(
            got,
            entries(&m["result"]["entries"]),
            "{name}: requirements {a}"
        );
        nonempty += usize::from(!got.is_empty());
        compared += 1;
    }
    (compared, nonempty, sigma_seen)
}

/// `toml` without the `path_roots` key of `[mentions]` (a single-line key or a multi-line list).
fn without_path_roots(toml: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for line in toml.split_inclusive('\n') {
        if line.trim_start().starts_with("path_roots") {
            skip = !line.trim_end().ends_with(']');
            continue;
        }
        if skip {
            skip = line.trim() != "]";
            continue;
        }
        out.push_str(line);
    }
    out
}

/// 007 T025 (US3, FR-024): path roots change which document a path mention names and nothing
/// else. The register-precision fixture with `variants/us3.toml`, with and without its
/// `path_roots` key: `lock` (exit code, result and the written lock and snapshot), then
/// `validate`, `check`, `stale`, `status`, `graph`, `lock --check`, `impact` and `requirements`
/// give the same exit codes and results apart from the advisory mention lists, while the path
/// mentions really differ. With the roots, `impact`'s inbound mentions still agree with
/// `plumb mentions` (the prefilter keyed on the file name holds under step 2).
#[test]
fn path_roots_change_only_path_mentions() {
    let mut files = read_tree(&fixture_dir("register-precision"));
    let us3 = String::from_utf8(files["variants/us3.toml"].clone()).unwrap();
    let stripped = without_path_roots(&us3);
    assert!(us3.contains("path_roots") && !stripped.contains("path_roots"));
    assert!(plumb_core::schema::parse_schema(&stripped).is_ok());
    let mut seen = Vec::new();
    for toml in [&us3, &stripped] {
        files.insert("plumb.toml".into(), toml.clone().into_bytes());
        let dir = write_tree(&files);
        let dir = dir.path();
        let (code, out) = run(dir, &["lock"], "");
        let lock = std::fs::read(dir.join("plumb.lock")).ok();
        let snapshot = std::fs::read(dir.join("plumb.snapshot")).ok();
        let (_, m) = run(dir, &["mentions", "--all"], "");
        let m: Value = serde_json::from_str(&m).unwrap();
        let paths: Vec<Value> = entries(&m["result"]["entries"])
            .into_iter()
            .filter(|e| e["kind"] == "path")
            .collect();
        seen.push((
            (code, comparable(dir, &out), lock, snapshot),
            outputs(dir),
            paths,
        ));
    }
    let (with, without) = (&seen[0], &seen[1]);
    assert_eq!(with.0.0, 0, "lock with the roots");
    assert_eq!(with.0, without.0, "lock differs");
    assert_eq!(with.1.len(), without.1.len());
    for (cmd, (code, value)) in &with.1 {
        let (wcode, wvalue) = &without.1[cmd];
        let (value, wvalue) = &next_step_unless_link_mentions(value, wvalue);
        assert_eq!(code, wcode, "exit code of `{cmd}` differs");
        assert_eq!(value, wvalue, "result of `{cmd}` differs");
    }
    assert!(with.1.len() > 40, "{}", with.1.len());
    // Not vacuous (expected/path-mentions.json): 25 path mentions with the roots, 23 without
    // (`docs/tariffs.md` resolves only with them), 11 of the common ones naming another file.
    let at = |e: &Value| (e["path"].clone(), e["line"].clone(), e["column"].clone());
    assert_eq!((with.2.len(), without.2.len()), (25, 23));
    let differ = with
        .2
        .iter()
        .filter(|a| {
            without
                .2
                .iter()
                .any(|b| at(a) == at(b) && a["target"] != b["target"])
        })
        .count();
    assert_eq!(differ, 11, "path mentions with another target");

    // Inbound agreement under the roots: `impact`'s mentions are `plumb mentions`' entries
    // naming the changed items.
    files.insert("plumb.toml".into(), us3.into_bytes());
    let dir = write_tree(&files);
    let dir = dir.path();
    let (_, out) = run(dir, &["mentions"], "");
    let all = entries(&serde_json::from_str::<Value>(&out).unwrap()["result"]["entries"]);
    let mut nonempty = 0;
    for a in [
        "billing-decisions",
        "billing-decisions#rfc-log",
        "decisions-log",
        "billing-tariffs",
        "doc-runbook",
        "billing-runbook",
        "agent-billing",
        "agent-root",
    ] {
        let (_, out) = run(dir, &["impact", "--", a], "");
        let r: Value = serde_json::from_str(&out).unwrap();
        let r = &r["result"];
        let mut targets: Vec<String> = entries(&r["changed"])
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        for k in ["direct", "transitive", "soft"] {
            targets.extend(
                entries(&r[k])
                    .iter()
                    .filter_map(|e| e["address"].as_str().map(str::to_string)),
            );
        }
        let want: Vec<Value> = all
            .iter()
            .filter(|m| targets.iter().any(|t| m["target"] == t.as_str()))
            .cloned()
            .collect();
        let got = entries(&r["mentions"]);
        assert_eq!(got, want, "impact {a}");
        nonempty += usize::from(got.iter().any(|m| m["kind"] == "path"));
    }
    assert!(nonempty >= 6, "{nonempty}");
}
