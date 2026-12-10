//! 010 research R2, R3 (spec Terms): segments, their prose and words.
//!
//! - **Segment**: the text from a section heading (a top-level heading of level 2–6, anchored
//!   or not) to the next such heading of any level; the text before a document's first such
//!   heading is its head segment. Every text block belongs to exactly one segment (the one its
//!   source offset falls in). Only documents with a usable ID (a graph node) have segments.
//! - **Address**: the anchored section's address for an anchored heading (an anchor declared
//!   once in the file), the document ID for the head segment; otherwise none, and the segment
//!   is located by `within` (the innermost usable anchored section containing the heading, else
//!   the document), its heading text and its line, with the `plumb anchor` command that gives
//!   it an address (`--line` when another top-level heading of level 2–6 in `within` has the
//!   same text: exactly the headings `plumb anchor` would choose between).
//! - **Prose**: the text blocks' text, every range the mention scan consumes as an address,
//!   key or path occurrence ([`plumb_core::mentions::matched_ranges`]) and every excluded inline
//!   element (`\u{0}`) replaced by one space, blocks joined by `\n`.
//! - **Word**: a maximal run of Unicode letters and digits (`char::is_alphanumeric`) in prose,
//!   each character lowercased and a final sigma read as `σ`, as the mention matcher folds
//!   names. Hyphens, underscores and every other character separate words; a run of CJK
//!   letters without spaces is one word (a documented limit: the `plumb sections` export
//!   recipe covers it).

use std::collections::BTreeMap;
use std::ops::Range;

use plumb_core::edit::anchor::{NAME_MAX, anchor_command, derived_name, headings};
use plumb_core::mentions::MatchedRange;
use plumb_core::model::{Address, RelPath};
use plumb_core::parse::Document;
use plumb_core::parse::lines::LineIndex;
use plumb_core::{Corpus, Parsed};
use rayon::prelude::*;

/// One segment (data-model.md `Segment`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    /// Index into `Parsed.documents`.
    pub doc: usize,
    pub path: RelPath,
    /// The document ID.
    pub id: String,
    /// The document's type as written (`None` when absent).
    pub doc_type: Option<String>,
    /// 0 for the head segment, else the heading level 2–6.
    pub level: u8,
    /// The heading text (008/FR-030's rendered, collapsed, trimmed text, as `plumb anchor`
    /// matches it); `None` for the head segment.
    pub heading: Option<String>,
    /// The heading texts from the document down to this segment's heading (empty for the
    /// head segment).
    pub heading_path: Vec<String>,
    /// First and last line.
    pub lines: (u32, u32),
    /// Source byte range.
    pub range: Range<usize>,
    /// The anchored section's or the document's address; `None` for an unanchored heading.
    pub address: Option<Address>,
    /// For an unanchored heading: the innermost usable anchored section containing it, else
    /// the document.
    pub within: Option<Address>,
    /// For an unanchored heading with a derived name: the `plumb anchor` command that gives it
    /// an address (FR-035: never a command `plumb anchor` refuses).
    pub anchor_command: Option<String>,
    /// For an unanchored heading without a derived name (D1: a non-ASCII letter or digit, or
    /// an empty name; `plumb anchor`'s own [`derived_name`]): `true`, and `anchor_command` is
    /// `None`.
    pub anchor_name_required: bool,
    /// With `anchor_name_required`: the command with `--anchor <name>` to fill in (text output
    /// only).
    pub anchor_hint: Option<String>,
    /// 012 FR-045: the segment is in a generated file (`[corpus] generated`): then no
    /// `anchor_command`, `anchor_name_required` false and no `anchor_hint` (`plumb anchor`
    /// refuses every heading there).
    pub generated: bool,
    /// The prose (spec Terms).
    pub prose: String,
    /// The words of the prose, in order.
    pub words: Vec<String>,
}

impl Segment {
    /// The segment's node (spec FR-031): its address, else its `within`.
    pub fn node(&self) -> &Address {
        self.address
            .as_ref()
            .or(self.within.as_ref())
            .expect("a segment has an address or a within")
    }
}

/// Every segment of every document with a usable ID, sorted by (path, line). Documents are
/// segmented in parallel and collected in path order.
pub fn segments(corpus: &Corpus, parsed: &Parsed) -> Vec<Segment> {
    let ranges = plumb_core::mentions::matched_ranges(corpus, parsed);
    let mut by_path: BTreeMap<&RelPath, Vec<&MatchedRange>> = BTreeMap::new();
    for r in &ranges {
        by_path.entry(&r.path).or_default().push(r);
    }
    let mut order: Vec<usize> = (0..parsed.documents.len())
        .filter(|&di| usable(parsed, &parsed.documents[di]))
        .collect();
    order.sort_by(|a, b| parsed.documents[*a].path.cmp(&parsed.documents[*b].path));
    let per_doc: Vec<Vec<Segment>> = order
        .par_iter()
        .map(|&di| {
            let doc = &parsed.documents[di];
            let matched = by_path.get(&doc.path).map_or(&[][..], Vec::as_slice);
            document_segments(corpus, parsed, di, matched)
        })
        .collect();
    per_doc.into_iter().flatten().collect()
}

/// A document with a usable ID: its file address is a graph node (declared once).
pub fn usable(parsed: &Parsed, doc: &Document) -> bool {
    doc.file_address()
        .is_some_and(|a| parsed.graph.node(&a).is_some())
}

/// The segments of the usable document `di`, in line order.
fn document_segments(
    corpus: &Corpus,
    parsed: &Parsed,
    di: usize,
    matched: &[&MatchedRange],
) -> Vec<Segment> {
    let doc = &parsed.documents[di];
    let text = corpus.files()[&doc.path].as_str();
    let lines = LineIndex::new(text);
    let id = doc.id.as_ref().expect("usable").clone();
    let file = Address::file(&id);
    let last_line = lines.line(text.len().saturating_sub(1));
    let heads: Vec<_> = headings(text, doc.managed.as_ref())
        .into_iter()
        .filter(|h| !h.nested && (2..=6).contains(&h.level))
        .collect();
    // The usable anchored sections (an anchor declared once), by heading line.
    let anchored: BTreeMap<u32, usize> = doc
        .sections
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            parsed
                .graph
                .node(&Address::section(&id, &s.anchor))
                .is_some()
        })
        .map(|(i, s)| (s.heading_line, i))
        .collect();
    let generated = corpus.is_generated(&doc.path);
    let mut out = Vec::with_capacity(heads.len() + 1);
    out.push(Segment {
        doc: di,
        path: doc.path.clone(),
        id: id.to_string(),
        doc_type: doc.doc_type.clone(),
        level: 0,
        heading: None,
        heading_path: Vec::new(),
        lines: (
            1,
            heads
                .first()
                .map_or(last_line, |h| h.line.saturating_sub(1).max(1)),
        ),
        range: 0..heads.first().map_or(text.len(), |h| h.start),
        address: Some(file.clone()),
        within: None,
        anchor_command: None,
        anchor_name_required: false,
        anchor_hint: None,
        generated,
        prose: String::new(),
        words: Vec::new(),
    });
    let mut stack: Vec<(u8, String)> = Vec::new();
    for (k, h) in heads.iter().enumerate() {
        let heading = h.text.clone().unwrap_or_default();
        while stack.last().is_some_and(|(l, _)| *l >= h.level) {
            stack.pop();
        }
        stack.push((h.level, heading.clone()));
        let next = heads.get(k + 1);
        let (address, within, command, hint) = match anchored.get(&h.line) {
            Some(&si) => (
                Some(Address::section(&id, &doc.sections[si].anchor)),
                None,
                None,
                None,
            ),
            // 012 FR-045: no command `plumb anchor` refuses, whatever the derived name.
            None if generated => {
                let (within, _) = within_of(parsed, doc, &file, h.start, text.len());
                (None, Some(within), None, None)
            }
            None => {
                let (within, scope) = within_of(parsed, doc, &file, h.start, text.len());
                let twice = heads
                    .iter()
                    .filter(|o| scope.contains(&o.start) && o.text == h.text)
                    .count()
                    > 1;
                let command =
                    anchor_command(within.as_str(), &heading, twice.then_some(h.line), None);
                if derived_name(&heading, NAME_MAX.min(corpus.schema.anchor.max_len)).is_some() {
                    (None, Some(within), Some(command), None)
                } else {
                    // The same command with the name to choose, before the `--`.
                    let hint = command.replacen(" -- ", " --anchor <name> -- ", 1);
                    (None, Some(within), None, Some(hint))
                }
            }
        };
        out.push(Segment {
            doc: di,
            path: doc.path.clone(),
            id: id.to_string(),
            doc_type: doc.doc_type.clone(),
            level: h.level,
            heading: Some(heading),
            heading_path: stack.iter().map(|(_, t)| t.clone()).collect(),
            lines: (
                h.line,
                next.map_or(last_line, |n| n.line.saturating_sub(1).max(h.line)),
            ),
            range: h.start..next.map_or(text.len(), |n| n.start),
            address,
            within,
            anchor_name_required: hint.is_some(),
            anchor_hint: hint,
            anchor_command: command,
            generated,
            prose: String::new(),
            words: Vec::new(),
        });
    }
    // Prose: each text block joins the segment its source offset falls in, in source order.
    let mut parts: Vec<Vec<String>> = vec![Vec::new(); out.len()];
    let mut next = 0;
    for (bi, block) in doc.text_blocks.iter().enumerate() {
        let at = block.range.start;
        let si = out.partition_point(|s| s.range.start <= at).max(1) - 1;
        while next < matched.len() && matched[next].block < bi {
            next += 1;
        }
        let own: Vec<Range<u32>> = matched[next..]
            .iter()
            .take_while(|m| m.block == bi)
            .map(|m| m.range.clone())
            .collect();
        parts[si].push(block_prose(&block.text, &own));
    }
    for (s, p) in out.iter_mut().zip(parts) {
        s.prose = p.join("\n");
        s.words = words(&s.prose);
    }
    out
}

/// The innermost usable anchored section of `doc` whose range contains `at` past its own
/// heading (its address and range), else the document (`file`, the whole text).
fn within_of(
    parsed: &Parsed,
    doc: &Document,
    file: &Address,
    at: usize,
    len: usize,
) -> (Address, Range<usize>) {
    let id = doc.id.as_ref().expect("usable");
    doc.sections
        .iter()
        .filter(|s| s.range.start < at && at < s.range.end)
        .map(|s| (Address::section(id, &s.anchor), s.range.clone()))
        .filter(|(a, _)| parsed.graph.node(a).is_some())
        .max_by_key(|(_, r)| (r.start, std::cmp::Reverse(r.end)))
        .unwrap_or_else(|| (file.clone(), 0..len))
}

/// A block's prose: `text` with each range of `matched` (sorted, non-overlapping) and each
/// `\u{0}` boundary as one space.
pub fn block_prose(text: &str, matched: &[Range<u32>]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    for r in matched {
        let (start, end) = (r.start as usize, r.end as usize);
        if start < i || end > text.len() {
            continue;
        }
        push_text(&mut out, &text[i..start]);
        out.push(' ');
        i = end;
    }
    push_text(&mut out, &text[i..]);
    out
}

fn push_text(out: &mut String, s: &str) {
    out.extend(s.chars().map(|c| if c == '\u{0}' { ' ' } else { c }));
}

/// The words of `prose` (spec Terms), in order.
pub fn words(prose: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in prose.chars() {
        if c.is_alphanumeric() {
            cur.extend(c.to_lowercase().map(final_sigma));
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `ς` read as `σ`, as the mention matcher folds names.
fn final_sigma(c: char) -> char {
    if c == 'ς' { 'σ' } else { c }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_fold_and_split() {
        assert_eq!(
            words("Late-fee, late_fee: PRÜFUNG prüfung ΟΔΟΣ οδος 数据保留政策 E4"),
            [
                "late",
                "fee",
                "late",
                "fee",
                "prüfung",
                "prüfung",
                "οδοσ",
                "οδοσ",
                "数据保留政策",
                "e4"
            ]
        );
        assert!(words(" - _ ").is_empty());
    }

    #[test]
    fn block_prose_replaces_ranges_and_boundaries() {
        assert_eq!(
            block_prose("a rule-x b\u{0}c", std::slice::from_ref(&(2..8))),
            "a   b c"
        );
        assert_eq!(block_prose("\u{0}", std::slice::from_ref(&(0..1))), " ");
        assert_eq!(block_prose("abc", &[]), "abc");
    }
}
