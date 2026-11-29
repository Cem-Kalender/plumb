//! 006 T003 performance spike (research R13), not part of plumb's interface: the prototype of
//! an in-memory bulk apply (R11), measured by `benches/wallclock.rs` (`t006`) on the generated
//! onboarding corpus, until T045 replaces it. The numbering-scan prototype was replaced by the
//! real scan (T056: `mentions` with `numbering::Matcher`); the key matching left here serves only
//! the apply prototype's suggestions. Path resolution is the real one (T029,
//! `mentions::resolve_path`).

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;

use crate::model::RelPath;
use crate::parse::Document;
use crate::{Corpus, Parsed};

/// research R5: corpus path → index into `Parsed::documents`, for documents with an ID. The
/// resolver itself is the real one (T029, [`crate::mentions::resolve_path`]).
pub fn path_index(parsed: &Parsed) -> BTreeMap<&str, usize> {
    parsed
        .documents
        .iter()
        .enumerate()
        .filter(|(_, d)| d.id.is_some())
        .map(|(i, d)| (d.path.as_str(), i))
        .collect()
}

/// Path mentions of `doc` (code spans and link destinations): (source offset, target document).
pub fn path_mentions(index: &BTreeMap<&str, usize>, doc: &Document) -> Vec<(usize, usize)> {
    let me = index.get(doc.path.as_str()).copied();
    doc.code_spans
        .iter()
        .map(|s| (s.at, s.text.as_str()))
        .chain(doc.link_dests.iter().map(|l| (l.at, l.dest.as_str())))
        .filter_map(|(at, c)| {
            crate::mentions::resolve_path(index, doc.path.as_str(), c).map(|t| (at, t))
        })
        .filter(|(_, t)| Some(*t) != me)
        .collect()
}

/// A numbering for the spike: an anchored regex, its register documents and a path prefix
/// scope (`""` = whole corpus).
pub struct Numbering {
    pub name: String,
    pub regex: Regex,
    /// The same pattern unanchored: finds the next position where a key may start (a
    /// prefilter; the anchored test decides).
    pub search: Regex,
    pub registers: BTreeSet<String>,
    pub scope: String,
}

impl Numbering {
    pub fn new(name: &str, pattern: &str, registers: &[&str], scope: &str) -> Numbering {
        Numbering {
            name: name.to_string(),
            regex: Regex::new(&format!("^(?:{pattern})$")).expect("spike pattern"),
            search: Regex::new(pattern).expect("spike pattern"),
            registers: registers.iter().map(|s| s.to_string()).collect(),
            scope: scope.to_string(),
        }
    }
}

fn token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

/// Keys in `text` (research R6): at each token start, candidate ends at token boundaries within
/// 64 bytes, longest first; the first full match is the key, scanning continues after it.
pub fn keys_in<'t>(n: &Numbering, text: &'t str) -> Vec<(usize, &'t str)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    // Only where the unanchored pattern matches can a key start.
    while let Some(m) = n.search.find_at(text, from) {
        let i = m.start();
        if i > 0 && token_char(b[i - 1]) {
            from = i + 1;
            continue;
        }
        let limit = (i + 64).min(b.len());
        let end = (i + 1..=limit)
            .rev()
            .filter(|&j| (j == b.len() || !token_char(b[j])) && text.is_char_boundary(j))
            .find(|&j| n.regex.is_match(&text[i..j]));
        match end {
            Some(j) => {
                out.push((i, &text[i..j]));
                from = j;
            }
            None => from = i + 1,
        }
        if from > b.len() {
            break;
        }
    }
    out
}

/// research R11 prototype of `mentions --apply`: one parse, the suggestions (path mentions and
/// citations, unique by mentioning section, target and text, as review keys), the first `n`
/// applied in key order as reference markers under their section's anchor line in memory (an
/// identical marker already there is left alone, as `plumb link` does), one validation of the
/// result. Returns (decisions applied, findings after).
pub fn apply(corpus: &Corpus, numberings: &[Numbering], n: usize) -> (usize, usize) {
    let parsed = corpus.parse();
    let index = path_index(&parsed);
    // (file, anchor, target id) of every suggestion from a section.
    let mut decisions: BTreeSet<(usize, String, String, String)> = BTreeSet::new();
    let section_of = |d: &Document, at: usize| -> Option<String> {
        d.sections
            .iter()
            .rev()
            .find(|s| s.range.contains(&at))
            .map(|s| s.anchor.as_str().to_string())
    };
    for (i, d) in parsed.documents.iter().enumerate() {
        for (at, t) in path_mentions(&index, d) {
            if let (Some(a), Some(id)) = (section_of(d, at), &parsed.documents[t].id) {
                decisions.insert((i, a, id.as_str().to_string(), at.to_string()));
            }
        }
        for num in numberings {
            let register =
                d.id.as_ref()
                    .is_some_and(|id| num.registers.contains(id.as_str()));
            if register || !d.path.as_str().starts_with(&num.scope) {
                continue;
            }
            for b in &d.text_blocks {
                for (pos, key) in keys_in(num, &b.text) {
                    if let (Some(a), Some(reg)) =
                        (section_of(d, b.source_offset(pos)), num.registers.first())
                    {
                        decisions.insert((i, a, reg.clone(), key.to_string()));
                    }
                }
            }
        }
    }
    let mut texts: BTreeMap<RelPath, String> = corpus.files().clone();
    let mut applied = 0;
    for (i, anchor, target, _) in decisions.into_iter().take(n) {
        let path = &parsed.documents[i].path;
        let text = texts.get_mut(path).expect("parsed file");
        let line = format!("<!-- plumb:anchor {anchor} -->\n");
        let marker = format!("<!-- plumb:see-also {target} -->\n");
        if let Some(at) = text.find(&line) {
            let after = at + line.len();
            if !text[after..].starts_with(&marker) {
                text.insert_str(after, &marker);
            }
            applied += 1;
        }
    }
    let mut after = Corpus::new(corpus.schema.clone());
    for (p, t) in &texts {
        after.insert_file(p.clone(), t);
    }
    let findings = crate::validate::validate(&after).result.findings.len();
    (applied, findings)
}
