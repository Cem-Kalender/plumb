//! `plumb.lock` (contracts/lock-format.md, data-model.md "Lock"): reading, writing, the lock
//! operation with its refusal rule (FR-024) and the check mode (FR-025b).
//!
//! Readers accept entries in any order and exact duplicates (e.g. after a union merge);
//! malformed lines and conflicting duplicates are input errors (exit 5).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::graph::EdgeKind;
use crate::model::{Address, RelPath};
use crate::stale::{StaleEntry, StaleStatus, stale_against};
use crate::validate::finding::Finding;
use crate::{Corpus, InputError, InputErrorKind, Parsed};

/// A node entry: one per file and anchored section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockNode {
    pub path: RelPath,
    /// Fingerprint (32 lowercase hex chars).
    pub fp: String,
    /// Source hash, file nodes only (FR-024).
    pub src: Option<String>,
}

/// An edge entry: one per declared reference.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockEdge {
    pub from: Address,
    pub ref_type: String,
    pub to: Address,
}

/// A parsed lock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lock {
    pub nodes: BTreeMap<Address, LockNode>,
    pub edges: BTreeSet<LockEdge>,
}

/// A problem in the lock file, with its 1-based line.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockError {
    pub line: u32,
    pub message: String,
}

fn is_hash(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn keys_are(obj: &Map<String, Value>, allowed: &[&str]) -> bool {
    obj.keys().all(|k| allowed.contains(&k.as_str()))
}

fn str_field<'a>(obj: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(Value::as_str)
}

/// Read `plumb.lock`. Always returns the entries that could be read plus every error.
pub fn read_lock(text: &str) -> (Lock, Vec<LockError>) {
    let mut lock = Lock::default();
    let mut errors = Vec::new();
    let mut header_seen = false;
    for (i, raw) in text.lines().enumerate() {
        let line = (i + 1) as u32;
        if raw.trim().is_empty() {
            continue;
        }
        let mut err = |message: String| errors.push(LockError { line, message });
        let obj = match serde_json::from_str::<Value>(raw) {
            Ok(Value::Object(o)) => o,
            _ => {
                err("not a JSON object".to_string());
                continue;
            }
        };
        if obj.contains_key("plumb_lock") {
            if header_seen {
                // A duplicate header (e.g. after a union merge) is tolerated if identical.
                if obj.get("plumb_lock") != Some(&Value::from(1)) || obj.len() != 1 {
                    err("conflicting header".to_string());
                }
                continue;
            }
            if obj.get("plumb_lock") != Some(&Value::from(1)) || obj.len() != 1 {
                err("unsupported lock header; expected {\"plumb_lock\":1}".to_string());
            }
            if !lock.nodes.is_empty() || !lock.edges.is_empty() {
                err("the header must be the first entry".to_string());
            }
            header_seen = true;
        } else if obj.contains_key("node") {
            let addr = str_field(&obj, "node").and_then(Address::parse);
            let path = str_field(&obj, "path").and_then(|p| RelPath::new(p).ok());
            let fp = str_field(&obj, "fp").filter(|f| is_hash(f));
            let src = obj.get("src").map(|v| v.as_str().filter(|s| is_hash(s)));
            let (Some(addr), Some(path), Some(fp)) = (addr, path, fp) else {
                err("node entry needs a valid `node` address, `path` and 32-hex `fp`".to_string());
                continue;
            };
            if !keys_are(&obj, &["node", "path", "fp", "src"]) {
                err("node entry has unknown keys".to_string());
                continue;
            }
            let src = match (addr.is_file(), src) {
                (true, Some(Some(s))) => Some(s.to_string()),
                (true, _) => {
                    err(format!("file node `{addr}` needs a 32-hex `src`"));
                    continue;
                }
                (false, None) => None,
                (false, Some(_)) => {
                    err(format!("section node `{addr}` must not have `src`"));
                    continue;
                }
            };
            let node = LockNode {
                path,
                fp: fp.to_string(),
                src,
            };
            match lock.nodes.get(&addr) {
                Some(existing) if *existing != node => {
                    err(format!("conflicting entries for node `{addr}`"));
                }
                Some(_) => {}
                None => {
                    lock.nodes.insert(addr, node);
                }
            }
        } else if obj.contains_key("edge") {
            let from = str_field(&obj, "edge").and_then(Address::parse);
            let to = str_field(&obj, "to").and_then(Address::parse);
            let ref_type = str_field(&obj, "type").filter(|t| crate::model::is_slug(t));
            match (from, ref_type, to) {
                (Some(from), Some(t), Some(to)) if keys_are(&obj, &["edge", "type", "to"]) => {
                    lock.edges.insert(LockEdge {
                        from,
                        ref_type: t.to_string(),
                        to,
                    });
                }
                _ => err("edge entry needs valid `edge`, `type` and `to`".to_string()),
            }
        } else {
            err("unknown entry kind".to_string());
        }
    }
    // An empty or whitespace-only lock is malformed, not an empty lock: accepting it would let
    // staleness checks fail open.
    if !header_seen {
        errors.push(LockError {
            line: 1,
            message: "missing header {\"plumb_lock\":1}".to_string(),
        });
    }
    errors.sort();
    (lock, errors)
}

fn js(s: &str) -> String {
    serde_json::to_string(s).expect("strings serialize")
}

/// The lock of the corpus as written by `plumb lock` (contracts/lock-format.md): the header,
/// one node per file and anchored section that is a graph node (unambiguous), with `path`, `fp`
/// and, on file nodes, `src`; then one edge per declared reference that is a graph edge (hard
/// and soft), by (source, type, target). No refusal rule is applied here; see [`lock`].
pub fn render(corpus: &Corpus) -> String {
    render_parsed(&corpus.parse())
}

pub(crate) fn render_parsed(parsed: &Parsed) -> String {
    let mut nodes: BTreeMap<Address, String> = BTreeMap::new();
    for d in &parsed.documents {
        let Some(id) = &d.id else { continue };
        let file = Address::file(id);
        if parsed.graph.node(&file).is_none() {
            continue;
        }
        let path = js(d.path.as_str());
        nodes.insert(
            file.clone(),
            format!(
                "{{\"node\":{},\"path\":{path},\"fp\":\"{}\",\"src\":\"{}\"}}",
                js(file.as_str()),
                d.fingerprint,
                d.src
            ),
        );
        for s in &d.sections {
            crate::work::step(1);
            let a = Address::section(id, &s.anchor);
            if parsed.graph.node(&a).is_some() {
                nodes.insert(
                    a.clone(),
                    format!(
                        "{{\"node\":{},\"path\":{path},\"fp\":\"{}\"}}",
                        js(a.as_str()),
                        s.fingerprint
                    ),
                );
            }
        }
    }
    let mut edges: BTreeSet<(&Address, &str, &Address)> = BTreeSet::new();
    for (from, to, kind) in parsed.graph.edges() {
        if let EdgeKind::Ref { ref_type, .. } = kind {
            edges.insert((from, ref_type.as_str(), to));
        }
    }
    let mut out = String::from("{\"plumb_lock\":1}\n");
    for line in nodes.values() {
        out.push_str(line);
        out.push('\n');
    }
    for (from, t, to) in edges {
        out.push_str(&format!(
            "{{\"edge\":{},\"type\":{},\"to\":{}}}\n",
            js(from.as_str()),
            js(t),
            js(to.as_str())
        ));
    }
    out
}

/// `lock` in the canonical format (contracts/lock-format.md): the header, nodes by address,
/// then edges by (source, type, target). Used by `rename-id`, which rewrites an existing lock.
pub fn render_lock(lock: &Lock) -> String {
    let mut out = String::from("{\"plumb_lock\":1}\n");
    for (addr, n) in &lock.nodes {
        out.push_str(&format!(
            "{{\"node\":{},\"path\":{},\"fp\":\"{}\"",
            js(addr.as_str()),
            js(n.path.as_str()),
            n.fp
        ));
        if let Some(src) = &n.src {
            out.push_str(&format!(",\"src\":\"{src}\""));
        }
        out.push_str("}\n");
    }
    for e in &lock.edges {
        out.push_str(&format!(
            "{{\"edge\":{},\"type\":{},\"to\":{}}}\n",
            js(e.from.as_str()),
            js(&e.ref_type),
            js(e.to.as_str())
        ));
    }
    out
}

/// What blocks `lock` and the stop hook (FR-024, FR-032), against the committed lock.
#[derive(Clone, Debug, Default)]
pub struct Completion {
    /// Unresolved stale entries against the committed lock (none without a lock).
    pub unresolved: Vec<StaleEntry>,
    /// Findings in touched files: absent from the committed lock, or with a different `src`.
    pub touched_findings: Vec<Finding>,
    /// Findings in untouched files: listed, never blocking.
    pub untouched_findings: Vec<Finding>,
}

impl Completion {
    pub fn passes(&self) -> bool {
        self.unresolved.is_empty() && self.touched_findings.is_empty()
    }
}

/// The completion check (FR-024): unresolved stale dependents against the committed lock, and
/// validation findings split by whether their file is touched. A file with a usable ID (valid,
/// unambiguous) is matched to the lock by its ID's file node, so a moved file whose `src` is
/// unchanged is untouched; a file without a usable ID is matched by path. A finding whose path is
/// not a parsed corpus file is always touched.
pub fn completion_check(corpus: &Corpus) -> Completion {
    completion_parsed(corpus, &corpus.parse())
}

fn completion_parsed(corpus: &Corpus, parsed: &Parsed) -> Completion {
    let validation = crate::validate::validate_parsed(corpus, parsed);
    let unresolved = corpus.lock.as_ref().map_or_else(Vec::new, |l| {
        let mut unresolved: Vec<StaleEntry> = stale_against(
            parsed,
            &corpus.schema,
            l,
            &crate::acks::entries(corpus),
            &crate::escalations::entries(corpus),
        )
        .into_iter()
        .filter(|e| e.status == StaleStatus::Unresolved)
        .collect();
        // Old texts from the committed snapshot; a malformed one only makes them unavailable
        // here (`lock` rewrites it).
        let old = crate::text_change::OldTexts::new(corpus, false);
        crate::text_change::fill(&mut unresolved, corpus, parsed, l, &old);
        unresolved
    });
    // Touched files (FR-024, FR-025d). Lock entries are keyed by ID, so a file with a usable ID
    // (valid and unambiguous) is matched by its file node: moving it changes only the path and
    // does not touch it. Files without a usable ID fall back to the file node with their path.
    let lock_nodes = corpus.lock.as_ref().map(|l| &l.nodes);
    let by_path: BTreeMap<&RelPath, &str> = lock_nodes
        .into_iter()
        .flat_map(|n| n.values())
        .filter_map(|n| Some((&n.path, n.src.as_deref()?)))
        .collect();
    let untouched: BTreeMap<&RelPath, bool> = parsed
        .documents
        .iter()
        .map(|d| {
            crate::work::lookup(by_path.len());
            let file =
                d.id.as_ref()
                    .map(Address::file)
                    .filter(|a| parsed.graph.node(a).is_some());
            let locked = match file {
                Some(a) => lock_nodes
                    .and_then(|n| n.get(&a))
                    .and_then(|n| n.src.as_deref()),
                None => by_path.get(&d.path).copied(),
            };
            (&d.path, locked == Some(d.src.as_str()))
        })
        .collect();
    let mut c = Completion {
        unresolved,
        ..Completion::default()
    };
    for f in validation.result.findings {
        crate::work::lookup(untouched.len());
        if untouched.get(&f.path).copied().unwrap_or(false) {
            c.untouched_findings.push(f);
        } else {
            c.touched_findings.push(f);
        }
    }
    c
}

/// Why `lock` was refused (contracts/output-json.md).
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RefusedBy {
    /// Findings in touched files.
    pub findings: Vec<Finding>,
    pub unresolved: Vec<StaleEntry>,
}

/// The `result` object of `lock` (contracts/output-json.md). `untouched` is additive: the
/// findings in untouched files that are listed without blocking (FR-024).
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct LockResult {
    pub written: bool,
    /// `match` / `mismatch` with `--check`, otherwise `null`.
    pub check: Option<&'static str>,
    pub refused_by: RefusedBy,
    pub untouched_findings: usize,
    pub untouched: Vec<Finding>,
    /// 002 (additive): `plumb.snapshot` was written together with `plumb.lock` (FR-014).
    pub snapshot_written: bool,
    /// 002 (additive): with `--check`, `match` / `mismatch` for `plumb.snapshot` (FR-015);
    /// otherwise `null`.
    pub snapshot_check: Option<&'static str>,
}

/// A lock run: the result, the lock text to write (only when `written`), completeness and the
/// input errors.
#[derive(Clone, Debug)]
pub struct LockRun {
    pub result: LockResult,
    pub text: Option<String>,
    /// The `plumb.snapshot` text to write with the lock (only when `written`; 002 FR-014).
    pub snapshot: Option<String>,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

fn sorted_errors(corpus: &Corpus) -> Vec<InputError> {
    let mut errors = corpus.input_errors.clone();
    if errors.iter().any(|e| e.kind == InputErrorKind::Lock) {
        errors.push(InputError {
            path: "plumb.lock".into(),
            kind: InputErrorKind::Lock,
            line: None,
            message: "plumb.lock cannot be read, so it is not rewritten: after a merge conflict take either side and run plumb lock again (FR-025c); to start over, delete plumb.lock and run plumb lock (every file then counts as touched)".into(),
        });
    }
    errors.sort();
    errors
}

/// `plumb lock` (FR-024): refuse while unresolved stale dependents or findings in touched
/// files exist, listing them; otherwise return the lock text to write. Any input error (an
/// unreadable corpus file or a committed lock that cannot be read, including an empty or
/// header-less one) refuses as well: a lock written from partial input would drop entries, and
/// a partially read committed lock would hide staleness and touches (exit 5).
pub fn lock(corpus: &Corpus) -> LockRun {
    let parsed = corpus.parse();
    let complete = corpus.input_errors.is_empty() && parsed.documents.iter().all(|d| d.complete);
    let errors = sorted_errors(corpus);
    if !corpus.input_errors.is_empty() {
        return LockRun {
            result: LockResult::default(),
            text: None,
            snapshot: None,
            complete: false,
            errors,
        };
    }
    let c = completion_parsed(corpus, &parsed);
    let written = c.passes();
    let text = written.then(|| render_parsed(&parsed));
    let snapshot = written.then(|| crate::snapshot::render_corpus(corpus, &parsed));
    LockRun {
        result: LockResult {
            written,
            snapshot_written: written,
            snapshot_check: None,
            check: None,
            untouched_findings: c.untouched_findings.len(),
            untouched: c.untouched_findings,
            refused_by: RefusedBy {
                findings: c.touched_findings,
                unresolved: c.unresolved,
            },
        },
        text,
        snapshot,
        complete,
        errors,
    }
}

/// `plumb lock --check` (FR-025b, 002 FR-015): regenerate lock and snapshot in memory and
/// compare each with the committed text; `mismatch` when it differs or is absent. Never writes.
pub fn check(corpus: &Corpus) -> LockRun {
    let parsed = corpus.parse();
    let text = render_parsed(&parsed);
    let same = corpus.lock_text.as_deref() == Some(text.as_str());
    let snapshot = crate::snapshot::render_corpus(corpus, &parsed);
    let same_snapshot = corpus.snapshot.as_deref() == Some(snapshot.as_str());
    let verdict = |same: bool| if same { "match" } else { "mismatch" };
    LockRun {
        result: LockResult {
            check: Some(verdict(same)),
            snapshot_check: Some(verdict(same_snapshot)),
            ..LockResult::default()
        },
        text: None,
        snapshot: None,
        complete: corpus.input_errors.is_empty() && parsed.documents.iter().all(|d| d.complete),
        errors: sorted_errors(corpus),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `render_lock` writes exactly what `render` writes for the same corpus.
    #[test]
    fn render_lock_round_trips() {
        let schema =
            crate::schema::parse_schema(include_str!("../../../examples/schema/plumb.toml"))
                .unwrap();
        let mut c = Corpus::new(schema);
        c.insert_file(
            RelPath::new("rules/a.md").unwrap(),
            "---\nid: rule-a\ntype: rule\ntitle: A\nrefs:\n  requires:\n    - rule-b#x\n---\n# A\n",
        );
        c.insert_file(
            RelPath::new("rules/b.md").unwrap(),
            "---\nid: rule-b\ntype: rule\ntitle: B\n---\n# B\n\n## X\n<!-- plumb:anchor x -->\n",
        );
        let text = render(&c);
        let (lock, errors) = read_lock(&text);
        assert!(errors.is_empty());
        assert_eq!(render_lock(&lock), text);
    }

    const H: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn reads_valid_lock_in_any_order_with_duplicates() {
        let text = format!(
            "{{\"plumb_lock\":1}}\n{{\"edge\":\"a#s\",\"type\":\"requires\",\"to\":\"b\"}}\n{{\"node\":\"b\",\"path\":\"b.md\",\"fp\":\"{H}\",\"src\":\"{H}\"}}\n{{\"node\":\"a#s\",\"path\":\"a.md\",\"fp\":\"{H}\"}}\n{{\"node\":\"b\",\"path\":\"b.md\",\"fp\":\"{H}\",\"src\":\"{H}\"}}\n"
        );
        let (lock, errors) = read_lock(&text);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(lock.nodes.len(), 2);
        assert_eq!(
            lock.nodes[&Address::parse("b").unwrap()].src.as_deref(),
            Some(H)
        );
        assert_eq!(lock.edges.len(), 1);
    }

    #[test]
    fn reports_malformed_lines() {
        let text = format!(
            "{{\"plumb_lock\":1}}\nnot json\n{{\"node\":\"b\",\"path\":\"b.md\",\"fp\":\"xyz\",\"src\":\"{H}\"}}\n{{\"node\":\"c\",\"path\":\"c.md\",\"fp\":\"{H}\"}}\n{{\"node\":\"c#s\",\"path\":\"c.md\",\"fp\":\"{H}\",\"src\":\"{H}\"}}\n{{\"what\":1}}\n"
        );
        let (_, errors) = read_lock(&text);
        let lines: Vec<u32> = errors.iter().map(|e| e.line).collect();
        assert_eq!(lines, [2, 3, 4, 5, 6]);
    }

    #[test]
    fn conflicting_duplicates_and_missing_header() {
        let text = format!(
            "{{\"node\":\"b\",\"path\":\"b.md\",\"fp\":\"{H}\",\"src\":\"{H}\"}}\n{{\"node\":\"b\",\"path\":\"x.md\",\"fp\":\"{H}\",\"src\":\"{H}\"}}\n"
        );
        let (_, errors) = read_lock(&text);
        let msgs: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
        assert!(msgs.iter().any(|m| m.starts_with("missing header")));
        assert!(msgs.iter().any(|m| m.starts_with("conflicting entries")));
    }

    #[test]
    fn empty_or_blank_lock_is_missing_its_header() {
        for text in ["", "   \n\n\t\n"] {
            let (_, errors) = read_lock(text);
            assert_eq!(errors.len(), 1, "{text:?}");
            assert_eq!(errors[0].line, 1);
            assert!(errors[0].message.starts_with("missing header"), "{text:?}");
        }
    }
}
