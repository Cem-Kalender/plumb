//! `plumb.snapshot` (002 FR-014–FR-019, research R2/R13, contracts/files.md, data-model.md
//! "Snapshot"): the text of every hard-reference target as of the last lock.
//!
//! Format: the header `plumb-snapshot 1`, then per address (sorted by address, byte order) a
//! line `@ <address> <fp>` followed by the text, every line prefixed `| ` (an empty line is
//! `|`). The text of an entry is the normalized source of the section's range (heading through
//! subsections) or of the whole file, with a final `\n` added when the source does not end with
//! one (only possible at the end of a file without a final newline); [`node_text`] gives the
//! same text for the current corpus, so old and new text compare like for like.
//!
//! Readers build an [`Index`] in one pass over the lines (entry headers and line ranges only)
//! and materialize the text of an entry only when it is looked up (R13). Any structural problem
//! (bad header, a line without prefix, a duplicate address, a bad fingerprint) makes the whole
//! snapshot malformed: no text from it is ever shown (FR-018).

use std::collections::BTreeMap;
use std::ops::Range;

use crate::graph::EdgeKind;
use crate::model::Address;
use crate::schema::RefClass;
use crate::{Corpus, Parsed};

/// The snapshot file at the corpus root.
pub const SNAPSHOT_FILE: &str = "plumb.snapshot";
/// Line 1 of every snapshot.
pub const HEADER: &str = "plumb-snapshot 1";

/// data-model.md `SnapshotEntry`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotEntry {
    /// The lock's fingerprint for the address at lock time.
    pub fp: String,
    /// Normalized source text of the file or section (see the module documentation).
    pub text: String,
}

/// data-model.md `Snapshot`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub entries: BTreeMap<Address, SnapshotEntry>,
}

/// A structural problem in a snapshot file, with its 1-based line.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotError {
    pub line: u32,
    pub message: String,
}

fn is_hash(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `text` with a final `\n` when it is non-empty and lacks one.
fn terminated(text: &str) -> String {
    let mut s = text.to_string();
    if !s.is_empty() && !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Current texts of graph nodes, looked up by address (documents are sorted by ID).
pub struct Texts<'a> {
    corpus: &'a Corpus,
    parsed: &'a Parsed,
}

impl<'a> Texts<'a> {
    pub fn new(corpus: &'a Corpus, parsed: &'a Parsed) -> Texts<'a> {
        Texts { corpus, parsed }
    }

    /// The current text of `address` (see [`node_text`]).
    pub fn get(&self, address: &Address) -> Option<String> {
        node_text(self.corpus, self.parsed, address)
    }
}

/// The current text of a graph node: the normalized source of the section's range or of the
/// whole file, with a final `\n` ensured. `None` when the address is not a graph node (absent
/// or ambiguous).
pub fn node_text(corpus: &Corpus, parsed: &Parsed, address: &Address) -> Option<String> {
    parsed.graph.node(address)?;
    let docs = &parsed.documents;
    // Documents are sorted by (no ID, ID, path); a graph node's ID is unambiguous.
    let i = docs.partition_point(|d| {
        d.id.is_some() && d.id.as_ref().map(|x| x.as_str()) < Some(address.doc_id())
    });
    crate::work::lookup(docs.len());
    let doc = docs.get(i).filter(|d| {
        d.id.as_ref()
            .is_some_and(|x| x.as_str() == address.doc_id())
    })?;
    let content = corpus.files().get(&doc.path)?;
    // 006 FR-002: plumb's managed block is cut out before the final newline rule.
    let cut = |r: std::ops::Range<usize>| -> Option<String> {
        content.get(r.clone())?;
        Some(terminated(&crate::parse::text_outside(
            content,
            r,
            doc.managed.as_ref(),
        )))
    };
    if let Some(key) = address.entry_key() {
        // 006 US6 (FR-051): the entry's own range.
        let e = doc.entry(key)?;
        crate::work::step(doc.entries.len());
        return cut(e.range.clone());
    }
    match address.anchor() {
        None => cut(0..content.len()),
        Some(anchor) => {
            let s = doc.sections.iter().find(|s| s.anchor.as_str() == anchor)?;
            crate::work::step(doc.sections.len());
            cut(s.range.clone())
        }
    }
}

/// The snapshot `plumb lock` writes for the parsed corpus (FR-014): one entry per address that
/// is the target of at least one hard reference in the graph, with the node's current
/// fingerprint (the one the lock records) and its text.
pub fn build(corpus: &Corpus, parsed: &Parsed) -> Snapshot {
    let mut targets: BTreeMap<&Address, ()> = BTreeMap::new();
    for (_, to, kind) in parsed.graph.edges() {
        crate::work::step(1);
        if let EdgeKind::Ref {
            class: RefClass::Hard,
            ..
        } = kind
        {
            crate::work::lookup(targets.len());
            targets.insert(to, ());
        }
    }
    let fps = crate::stale::current_fingerprints(parsed);
    let mut entries = BTreeMap::new();
    for t in targets.into_keys() {
        crate::work::lookup(fps.len());
        if let (Some(fp), Some(text)) = (fps.get(t), node_text(corpus, parsed, t)) {
            entries.insert(
                t.clone(),
                SnapshotEntry {
                    fp: fp.to_string(),
                    text,
                },
            );
        }
    }
    Snapshot { entries }
}

/// The snapshot file text (contracts/files.md).
pub fn render(snapshot: &Snapshot) -> String {
    let mut out = String::from(HEADER);
    out.push('\n');
    for (address, e) in &snapshot.entries {
        out.push_str(&format!("@ {address} {}\n", e.fp));
        for line in crate::textdiff::lines(&e.text) {
            crate::work::step(1);
            if line.is_empty() {
                out.push_str("|\n");
            } else {
                out.push_str("| ");
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

/// The snapshot `plumb lock` writes for `corpus`, rendered.
pub fn render_corpus(corpus: &Corpus, parsed: &Parsed) -> String {
    render(&build(corpus, parsed))
}

/// A located entry of a snapshot file: its fingerprint and the byte range of its text lines.
#[derive(Clone, Debug)]
struct Located<'a> {
    fp: &'a str,
    body: Range<usize>,
}

/// A checked snapshot file whose entries are materialized on lookup (R13).
#[derive(Clone, Debug)]
pub struct Index<'a> {
    text: &'a str,
    entries: BTreeMap<&'a str, Located<'a>>,
}

impl<'a> Index<'a> {
    /// Check `text` and locate its entries in one pass over the lines. Every structural
    /// problem is reported; any problem makes the snapshot unusable.
    pub fn new(text: &'a str) -> Result<Index<'a>, Vec<SnapshotError>> {
        let mut errors = Vec::new();
        let mut entries: BTreeMap<&str, Located<'_>> = BTreeMap::new();
        let mut current: Option<&str> = None;
        let mut pos = 0;
        let mut header = false;
        for (i, line) in text.split_inclusive('\n').enumerate() {
            crate::work::step(1);
            // Text lines after a broken header line would each be reported; report the first.
            let reported = !errors.is_empty();
            pos += line.len();
            let line_no = (i + 1) as u32;
            let body = line.strip_suffix('\n').unwrap_or(line);
            let mut err = |m: String| {
                errors.push(SnapshotError {
                    line: line_no,
                    message: m,
                })
            };
            if i == 0 {
                header = body == HEADER;
                if !header {
                    err(format!("the first line must be `{HEADER}`"));
                }
                continue;
            }
            if let Some(rest) = body.strip_prefix("@ ") {
                let mut parts = rest.split(' ');
                let (addr, fp, extra) = (parts.next(), parts.next(), parts.next());
                let addr = addr.filter(|a| Address::parse(a).is_some_and(|p| p.as_str() == *a));
                match (addr, fp.filter(|f| is_hash(f)), extra) {
                    (Some(a), Some(fp), None) => {
                        crate::work::lookup(entries.len());
                        if entries.contains_key(a) {
                            err(format!("duplicate entry for `{a}`"));
                            current = None;
                        } else {
                            entries.insert(a, Located { fp, body: pos..pos });
                            current = Some(a);
                        }
                    }
                    _ => {
                        err("an entry header must be `@ <address> <32-hex fp>`".to_string());
                        current = None;
                    }
                }
            } else if body == "|" || body.starts_with("| ") {
                match current.and_then(|a| entries.get_mut(a)) {
                    Some(e) => e.body.end = pos,
                    None if !reported => {
                        err("a text line outside an entry".to_string());
                    }
                    None => {}
                }
            } else {
                err("a line must start with `@ ` or `| ` (an empty text line is `|`)".to_string());
            }
        }
        if !header && errors.is_empty() {
            errors.push(SnapshotError {
                line: 1,
                message: format!("the first line must be `{HEADER}`"),
            });
        }
        if errors.is_empty() {
            Ok(Index { text, entries })
        } else {
            errors.sort();
            Err(errors)
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The fingerprint and text of the entry for `address`, if any.
    pub fn get(&self, address: &Address) -> Option<SnapshotEntry> {
        crate::work::lookup(self.entries.len());
        let e = self.entries.get(address.as_str())?;
        let mut text = String::with_capacity(e.body.len());
        for line in self.text[e.body.clone()].split_inclusive('\n') {
            crate::work::step(1);
            let l = line.strip_suffix('\n').unwrap_or(line);
            text.push_str(l.strip_prefix("| ").unwrap_or(""));
            text.push('\n');
        }
        Some(SnapshotEntry {
            fp: e.fp.to_string(),
            text,
        })
    }

    /// Every entry, materialized.
    pub fn to_snapshot(&self) -> Snapshot {
        let entries = self
            .entries
            .keys()
            .filter_map(|a| {
                let addr = Address::parse(a)?;
                let e = self.get(&addr)?;
                Some((addr, e))
            })
            .collect();
        Snapshot { entries }
    }
}

/// Read a whole snapshot file.
pub fn read(text: &str) -> Result<Snapshot, Vec<SnapshotError>> {
    Index::new(text).map(|i| i.to_snapshot())
}

/// `rename-id` (FR-055): the entries of `text` re-keyed with `map`, keeping fingerprint and
/// text; a renamed entry replaces one already at the new address. `None` when the snapshot is
/// malformed (it is then left as it is: nothing in it can be shown anyway, and `plumb lock`
/// rewrites it).
pub fn rename_in_snapshot(
    text: &str,
    map: &dyn Fn(&Address) -> Option<Address>,
) -> Option<Snapshot> {
    let snapshot = read(text).ok()?;
    let mut out = BTreeMap::new();
    let mut mapped = BTreeMap::new();
    for (a, e) in snapshot.entries {
        match map(&a) {
            Some(b) => {
                mapped.insert(b, e);
            }
            None => {
                out.insert(a, e);
            }
        }
    }
    out.extend(mapped);
    Some(Snapshot { entries: out })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RelPath;
    use crate::schema::parse_schema;

    /// `n` rules, each requiring the previous one's section.
    fn chain(n: usize) -> Corpus {
        let mut c =
            Corpus::new(parse_schema(include_str!("../../../examples/schema/plumb.toml")).unwrap());
        for i in 0..n {
            let refs = if i == 0 {
                String::new()
            } else {
                format!("<!-- plumb:requires rule-c{:06}#s -->\n", i - 1)
            };
            c.insert_file(
                RelPath::new(&format!("rules/c{i:06}.md")).unwrap(),
                &format!("---\nid: rule-c{i:06}\ntype: rule\ntitle: C\n---\n# C\n\n## S\n<!-- plumb:anchor s -->\n{refs}\nText {i}.\n"),
            );
        }
        c
    }

    /// Building, rendering, indexing and looking up every entry are linear: 4× the corpus
    /// costs at most 6× the items counted.
    #[test]
    fn snapshot_work_is_linear() {
        let measure = |n: usize| {
            let c = chain(n);
            let parsed = c.parse();
            crate::work::take();
            let text = render_corpus(&c, &parsed);
            let index = Index::new(&text).unwrap();
            assert_eq!(index.len(), n - 1);
            for i in 0..n - 1 {
                let a = Address::parse(&format!("rule-c{i:06}#s")).unwrap();
                assert!(index.get(&a).unwrap().text.contains(&format!("Text {i}.")));
            }
            crate::work::take()
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0 && large <= small * 6, "{small} → {large}");
    }

    /// The counter sees the work: a corpus with no hard references costs (almost) nothing.
    #[test]
    fn work_count_can_fail() {
        let c = chain(1);
        let parsed = c.parse();
        crate::work::take();
        let _ = render_corpus(&c, &parsed);
        let none = crate::work::take();
        let c = chain(200);
        let parsed = c.parse();
        crate::work::take();
        let _ = render_corpus(&c, &parsed);
        let some = crate::work::take();
        assert!(some > none * 50, "{none} vs {some}");
    }
}
