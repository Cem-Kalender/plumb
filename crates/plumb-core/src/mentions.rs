//! 003 mentions: text that names an item without a declared reference (research R2, R5).
//!
//! Advisory only (plan.md Constitution Check, Principle V): nothing in parsing, validation, the
//! graph, impact entries, staleness or completion calls this module. It runs on the parsed
//! documents after those results are final and its output goes only into separate advisory
//! fields.
//!
//! Matching (contracts/syntax.md "What a mention is"):
//! - **address**: at a token start (tokens are maximal runs of ASCII letters, digits, `-` and
//!   `_`), a token equal to an unambiguous document ID; `#` plus the following token makes it a
//!   section address when that anchor is an unambiguous section of the document (longest),
//!   otherwise the file is meant;
//! - **name**: at a token start, a value of a `[mentions].names` field carried by exactly one
//!   document, byte-exact, ending at a token boundary;
//! - **term**: at a word start (words are maximal runs of Unicode letters and digits), a term
//!   declared in exactly one file, compared under 001's normalization (lowercase, whitespace runs
//!   as one space), ending at a word boundary; only when `[mentions].terms` is set.
//!
//! Candidates at the same start are ranked by length, then address > name > term; the winner
//! consumes its range (leftmost-longest). Mentions of the mentioning document itself (its file,
//! its sections, its names and terms) are consumed but not reported.

use std::collections::{BTreeMap, BTreeSet};

use crate::Corpus;
use crate::Parsed;
use crate::model::{Address, RelPath};
use crate::parse::Document;
use crate::parse::frontmatter::YamlNode;
use crate::parse::lines::LineIndex;
use crate::parse::markdown::TextBlock;
use crate::validate::terms::normalize_term;

/// data-model.md `Mention.kind`. The order is the tie-break order at equal start and length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MentionKind {
    Address,
    Name,
    Term,
}

impl MentionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MentionKind::Address => "address",
            MentionKind::Name => "name",
            MentionKind::Term => "term",
        }
    }
}

/// One occurrence (data-model.md `Mention`; the status and the suggestions are added by the
/// linked/marked rule).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mention {
    /// `Mention.path`.
    pub path: RelPath,
    /// `Mention.line`: 1-based.
    pub line: u32,
    /// `Mention.column`: 1-based, in Unicode scalar values.
    pub column: u32,
    /// `Mention.source`: the mentioning item.
    pub source: Address,
    /// `Mention.target`: the mentioned item.
    pub target: Address,
    /// `Mention.kind`.
    pub kind: MentionKind,
    /// `Mention.text`: the matched block text.
    pub text: String,
}

impl Mention {
    fn sort_key(&self) -> (&RelPath, u32, u32, &Address) {
        (&self.path, self.line, self.column, &self.target)
    }
}

/// data-model.md `AmbiguousName`: a name value carried by more than one document.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AmbiguousName {
    pub name: String,
    pub field: String,
    /// Sorted.
    pub documents: Vec<Address>,
}

/// An unambiguous document: its index in `Parsed.documents` and its unambiguous anchors.
struct IdEntry<'a> {
    doc: usize,
    anchors: BTreeSet<&'a str>,
}

/// The per-run lookup tables (research R2): addresses, names and terms.
pub struct MentionIndex<'a> {
    parsed: &'a Parsed,
    ids: BTreeMap<&'a str, IdEntry<'a>>,
    /// First token of a name → (name, document index), longest name first.
    names: BTreeMap<&'a str, Vec<(&'a str, usize)>>,
    /// First word of a normalized term → (normalized term, document index), longest first.
    terms: BTreeMap<String, Vec<(String, usize)>>,
    /// Name values carried by more than one document, sorted (never matched).
    pub ambiguous_names: Vec<AmbiguousName>,
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// The leading token of `s` (possibly empty).
fn leading_token(s: &str) -> &str {
    let end = s.find(|c: char| !is_token_char(c)).unwrap_or(s.len());
    &s[..end]
}

/// The leading word of `s` (possibly empty).
fn leading_word(s: &str) -> &str {
    let end = s.find(|c: char| !c.is_alphanumeric()).unwrap_or(s.len());
    &s[..end]
}

/// The values of a frontmatter field as written: a scalar, or the scalar items of a list.
fn field_values<'a>(doc: &'a Document, field: &str) -> Vec<&'a str> {
    let Some(entry) = doc.frontmatter.as_ref().and_then(|r| r.get(field)) else {
        return Vec::new();
    };
    match &entry.value {
        YamlNode::Seq { items, .. } => items.iter().filter_map(YamlNode::as_str).collect(),
        other => other.as_str().into_iter().collect(),
    }
}

impl<'a> MentionIndex<'a> {
    /// Build the index for a parsed corpus under `corpus.schema`'s `[mentions]`.
    pub fn new(corpus: &'a Corpus, parsed: &'a Parsed) -> MentionIndex<'a> {
        let config = &corpus.schema.mentions;
        let mut ids: BTreeMap<&'a str, IdEntry<'a>> = BTreeMap::new();
        for (i, doc) in parsed.documents.iter().enumerate() {
            let Some(id) = &doc.id else { continue };
            let file = Address::file(id);
            if parsed.graph.node(&file).is_none() {
                continue; // ambiguous ID
            }
            let anchors = doc
                .sections
                .iter()
                .filter(|s| {
                    parsed
                        .graph
                        .node(&Address::section(id, &s.anchor))
                        .is_some()
                })
                .map(|s| s.anchor.as_str())
                .collect();
            ids.insert(id.as_str(), IdEntry { doc: i, anchors });
        }

        // Names: value → (field, document) for every unambiguous document.
        let mut carriers: BTreeMap<&'a str, BTreeSet<(&'a str, usize)>> = BTreeMap::new();
        for entry in ids.values() {
            let doc = &parsed.documents[entry.doc];
            for field in &config.names {
                for v in field_values(doc, field) {
                    if !v.is_empty() {
                        carriers
                            .entry(v)
                            .or_default()
                            .insert((field.as_str(), entry.doc));
                    }
                }
            }
        }
        let mut names: BTreeMap<&'a str, Vec<(&'a str, usize)>> = BTreeMap::new();
        let mut ambiguous_names = Vec::new();
        for (value, set) in carriers {
            let docs: BTreeSet<usize> = set.iter().map(|(_, d)| *d).collect();
            if docs.len() == 1 {
                let first = leading_token(value);
                if !first.is_empty() {
                    names
                        .entry(first)
                        .or_default()
                        .push((value, set.first().unwrap().1));
                }
            } else {
                let documents: Vec<Address> = docs
                    .iter()
                    .filter_map(|d| parsed.documents[*d].file_address())
                    .collect();
                let fields: BTreeSet<&str> = set.iter().map(|(f, _)| *f).collect();
                for field in fields {
                    ambiguous_names.push(AmbiguousName {
                        name: value.to_string(),
                        field: field.to_string(),
                        documents: documents.clone(),
                    });
                }
            }
        }
        for v in names.values_mut() {
            v.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(b.0)));
        }
        ambiguous_names.sort();

        // Terms: declared in exactly one file, by an unambiguous document.
        let mut terms: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
        if config.terms.is_some() {
            let mut declared: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
            for (i, doc) in parsed.documents.iter().enumerate() {
                for t in &doc.terms {
                    declared
                        .entry(normalize_term(&t.term))
                        .or_default()
                        .insert(i);
                }
            }
            for (term, docs) in declared {
                let [doc] = docs.into_iter().collect::<Vec<_>>()[..] else {
                    continue;
                };
                let id_known = parsed.documents[doc]
                    .id
                    .as_ref()
                    .is_some_and(|id| ids.contains_key(id.as_str()));
                let first = leading_word(&term).to_string();
                if id_known && !first.is_empty() {
                    terms.entry(first).or_default().push((term, doc));
                }
            }
            for v in terms.values_mut() {
                v.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
            }
        }
        MentionIndex {
            parsed,
            ids,
            names,
            terms,
            ambiguous_names,
        }
    }

    /// The document an address belongs to, if its ID is known.
    fn doc_of(&self, addr: &Address) -> Option<usize> {
        self.ids.get(addr.doc_id()).map(|e| e.doc)
    }

    /// The mentioning item of a block: its owner section if that is a graph node, else the
    /// nearest enclosing section that is, else the file.
    fn source(&self, doc: &Document, block: &TextBlock) -> Option<Address> {
        let id = doc.id.as_ref()?;
        if let Some(i) = block.owner {
            let s = &doc.sections[i];
            for anchor in std::iter::once(&s.anchor).chain(s.ancestors.iter()) {
                let a = Address::section(id, anchor);
                if self.parsed.graph.node(&a).is_some() {
                    return Some(a);
                }
            }
        }
        Some(Address::file(id))
    }

    /// Every mention in document `di` (with content `content`), appended to `out` unsorted.
    pub fn scan_document(&self, di: usize, content: &str, out: &mut Vec<Mention>) {
        let doc = &self.parsed.documents[di];
        if doc.id.is_none() {
            return;
        }
        let mut lines: Option<LineIndex> = None;
        let mut word = String::new();
        for block in &doc.text_blocks {
            crate::work::step(1);
            let Some(source) = self.source(doc, block) else {
                continue;
            };
            let text = block.text.as_str();
            let mut prev: Option<char> = None;
            let mut skip_to = 0;
            for (p, c) in text.char_indices() {
                let before = prev;
                prev = Some(c);
                if p < skip_to {
                    continue;
                }
                let token_start = is_token_char(c) && !before.is_some_and(is_token_char);
                let word_start = c.is_alphanumeric() && !before.is_some_and(char::is_alphanumeric);
                if !token_start && !word_start {
                    continue;
                }
                let Some((end, kind, target)) =
                    self.best_at(text, p, token_start, word_start, &mut word)
                else {
                    continue;
                };
                skip_to = end;
                if self.doc_of(&target) == Some(di) {
                    continue; // own file, sections, names or terms
                }
                let lines = lines.get_or_insert_with(|| LineIndex::new(content));
                let at = block.source_offset(p);
                let line = lines.line(at);
                let line_start = content[..at].rfind('\n').map_or(0, |i| i + 1);
                out.push(Mention {
                    path: doc.path.clone(),
                    line,
                    column: content[line_start..at].chars().count() as u32 + 1,
                    source: source.clone(),
                    target,
                    kind,
                    text: text[p..end].to_string(),
                });
            }
        }
    }

    /// The best candidate starting at `p`: (end, kind, target).
    fn best_at(
        &self,
        text: &str,
        p: usize,
        token_start: bool,
        word_start: bool,
        word: &mut String,
    ) -> Option<(usize, MentionKind, Address)> {
        let mut best: Option<(usize, MentionKind, Address)> = None;
        let mut offer = |end: usize, kind: MentionKind, target: Address| {
            if best
                .as_ref()
                .is_none_or(|(e, k, _)| end > *e || (end == *e && kind < *k))
            {
                best = Some((end, kind, target));
            }
        };
        let rest = &text[p..];
        if token_start {
            let token = leading_token(rest);
            crate::work::lookup(self.ids.len());
            if let Some((id, entry)) = self.ids.get_key_value(token) {
                let file_end = p + token.len();
                let anchor = text[file_end..]
                    .strip_prefix('#')
                    .map(leading_token)
                    .filter(|a| entry.anchors.contains(a));
                let doc = &self.parsed.documents[entry.doc];
                let file = doc
                    .file_address()
                    .unwrap_or_else(|| Address::parse(id).unwrap());
                match anchor {
                    Some(a) => offer(
                        file_end + 1 + a.len(),
                        MentionKind::Address,
                        Address::parse(&format!("{id}#{a}")).unwrap_or(file),
                    ),
                    None => offer(file_end, MentionKind::Address, file),
                }
            }
            crate::work::lookup(self.names.len());
            if let Some(cands) = self.names.get(token) {
                for (name, doc) in cands {
                    crate::work::step(1);
                    if rest.starts_with(name)
                        && !rest[name.len()..].starts_with(is_token_char)
                        && let Some(file) = self.parsed.documents[*doc].file_address()
                    {
                        offer(p + name.len(), MentionKind::Name, file);
                        break; // longest first
                    }
                }
            }
        }
        if word_start && !self.terms.is_empty() {
            word.clear();
            for c in leading_word(rest).chars() {
                word.extend(c.to_lowercase());
            }
            crate::work::lookup(self.terms.len());
            if let Some(cands) = self.terms.get(word.as_str()) {
                for (term, doc) in cands {
                    crate::work::step(1);
                    if let Some(len) = match_term(rest, term)
                        && let Some(file) = self.parsed.documents[*doc].file_address()
                    {
                        offer(p + len, MentionKind::Term, file);
                        break; // longest first
                    }
                }
            }
        }
        best
    }
}

/// The byte length of the text at the start of `text` that matches the normalized `term`
/// (lowercase per character, a whitespace run for each space), ending at a word boundary.
fn match_term(text: &str, term: &str) -> Option<usize> {
    let mut want = term.chars().peekable();
    let mut it = text.char_indices().peekable();
    let mut end = 0;
    while let Some(&tc) = want.peek() {
        if tc == ' ' {
            want.next();
            let mut any = false;
            while let Some(&(i, c)) = it.peek() {
                if !c.is_whitespace() {
                    break;
                }
                any = true;
                end = i + c.len_utf8();
                it.next();
            }
            if !any {
                return None;
            }
            continue;
        }
        let (i, c) = it.next()?;
        for lc in c.to_lowercase() {
            if want.next() != Some(lc) {
                return None;
            }
        }
        end = i + c.len_utf8();
    }
    match it.peek() {
        Some((_, c)) if c.is_alphanumeric() => None,
        _ => Some(end),
    }
}

/// Every mention in the corpus, sorted by (path, line, column, target).
pub fn scan_all(corpus: &Corpus, parsed: &Parsed, index: &MentionIndex<'_>) -> Vec<Mention> {
    let mut out = Vec::new();
    for (i, doc) in parsed.documents.iter().enumerate() {
        if let Some(content) = corpus.files().get(&doc.path) {
            index.scan_document(i, content, &mut out);
        }
    }
    sort(&mut out);
    out
}

fn sort(out: &mut [Mention]) {
    out.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
}

/// True if `m` is `t` or lies inside `t` (a section of file `t`, or a subsection of `t`).
fn within(doc: &Document, m: &Address, t: &Address) -> bool {
    if m == t {
        return true;
    }
    if m.doc_id() != t.doc_id() {
        return false;
    }
    let (Some(ma), ta) = (m.anchor(), t.anchor()) else {
        return false;
    };
    match ta {
        None => true,
        Some(ta) => doc.ancestors.get(ma).is_some_and(|set| set.contains(ta)),
    }
}

/// Inbound mentions (research R5): the mentions, anywhere in the corpus, of the items in
/// `targets` or of items inside them. A document is scanned only if its text blocks contain one
/// of the targets' IDs or names, or (terms enabled) the lowercase first word of one of their
/// terms in the lowercased block text; that prefilter only skips documents that cannot contain
/// a match, so the result equals the full scan restricted to the targets.
pub fn inbound(
    corpus: &Corpus,
    parsed: &Parsed,
    index: &MentionIndex<'_>,
    targets: &BTreeSet<Address>,
) -> Vec<Mention> {
    let target_docs: BTreeSet<usize> = targets.iter().filter_map(|t| index.doc_of(t)).collect();
    let mut needles: BTreeSet<&str> = BTreeSet::new();
    let mut lower_needles: BTreeSet<String> = BTreeSet::new();
    for d in &target_docs {
        let doc = &parsed.documents[*d];
        if let Some(id) = &doc.id {
            needles.insert(id.as_str());
        }
        for cands in index.names.values() {
            needles.extend(
                cands
                    .iter()
                    .filter(|(_, cd)| cd == d)
                    .map(|(name, _)| *name),
            );
        }
        for (first, cands) in &index.terms {
            if cands.iter().any(|(_, cd)| cd == d) {
                lower_needles.insert(first.clone());
            }
        }
    }
    if needles.is_empty() && lower_needles.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, doc) in parsed.documents.iter().enumerate() {
        crate::work::step(1);
        let hit = doc.text_blocks.iter().any(|b| {
            needles.iter().any(|n| b.text.contains(n))
                || (!lower_needles.is_empty() && {
                    let lower = b.text.to_lowercase();
                    lower_needles.iter().any(|n| lower.contains(n.as_str()))
                })
        });
        if !hit {
            continue;
        }
        let Some(content) = corpus.files().get(&doc.path) else {
            continue;
        };
        let mut found = Vec::new();
        index.scan_document(i, content, &mut found);
        out.extend(found.into_iter().filter(|m| {
            index.doc_of(&m.target).is_some_and(|td| {
                target_docs.contains(&td)
                    && targets
                        .iter()
                        .any(|t| within(&parsed.documents[td], &m.target, t))
            })
        }));
    }
    sort(&mut out);
    out
}
