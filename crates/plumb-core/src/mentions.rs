//! 003 mentions: text that names an item without a declared reference (FR-001–FR-013;
//! research R2, R3, R5).
//!
//! Advisory only (plan.md Constitution Check, Principle V): nothing in parsing, validation, the
//! graph, impact entries, requirements entries, staleness or completion calls this module. It
//! runs on the parsed documents after those results are final and its output goes only into
//! separate advisory fields (`mentions` of impact and requirements, the `mentions` counts and
//! the `link-mentions` next step of status, the post-edit hook's mention block, `plumb
//! mentions`).
//!
//! Matching (contracts/syntax.md "What a mention is"):
//! - **address**: at a token start (tokens are maximal runs of ASCII letters, digits, `-` and
//!   `_`), a token equal to an unambiguous document ID; `#` plus the following token makes it a
//!   section address when that anchor is an unambiguous section of the document (longest),
//!   otherwise the file is meant;
//! - **name**: a value of a `[mentions].names` field carried by exactly one document,
//!   byte-exact. The token boundary applies at each outer end of the value whose own character
//!   there is a token character; a value that starts or ends with another character (`§ 4`,
//!   `(A)`) is its own boundary at that end;
//! - **term**: at a word start (words are maximal runs of Unicode letters and digits), a term
//!   declared in exactly one file, compared under 001's normalization (lowercase, whitespace runs
//!   as one space), ending at a word boundary; only when `[mentions].terms` is set.
//!
//! - **path** (006 FR-010–FR-013): an inline code span holding only a path, or a link or image
//!   destination, that resolves byte-exactly to a corpus file (relative to the mentioning file,
//!   then to the corpus root; [`resolve_path`]). Code spans and destinations are not part of the
//!   scanned text, so path mentions never overlap the others.
//!
//! Candidates at the same start are ranked by length, then address > name > term; the winner
//! consumes its range (leftmost-longest). Mentions of the mentioning document itself (its file,
//! its sections, its names and terms) are consumed but not reported (FR-004). Documents
//! without a usable ID (missing, malformed or declared twice) have no mentioning item and are
//! not scanned.
//!
//! Status (FR-005, FR-007; research R3): a mention of T in mentioning item N is **linked** when
//! N, an enclosing section of N or N's file declares a reference (any type, resolved: an edge
//! of the graph) to T, to a node enclosing T, or to a node inside T; else **marked** when a
//! mention marker naming T or a node enclosing T applies to it (inline: the same text block;
//! marker block: the heading's section range); else **unlinked**.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::graph::EdgeKind;
use crate::impact::TargetError;
use crate::model::{Address, RelPath};
use crate::parse::Document;
use crate::parse::frontmatter::YamlNode;
use crate::parse::lines::LineIndex;
use crate::parse::markdown::{MentionMarker, MentionScope};
use crate::schema::{CaseRule, RefClass};
use crate::scope::{CompiledScope, ScopeMembership};
use crate::validate::terms::normalize_term;
use crate::{Corpus, InputError, Parsed};

/// data-model.md `Mention.kind`. The order is the tie-break order at equal start and length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum MentionKind {
    Address,
    Name,
    Term,
    // 006 FR-010: a path in an inline code span or a link or image destination.
    Path,
}

impl MentionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MentionKind::Address => "address",
            MentionKind::Name => "name",
            MentionKind::Term => "term",
            MentionKind::Path => "path",
        }
    }
}

/// data-model.md `Mention.status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum MentionStatus {
    Unlinked,
    Linked,
    Marked,
    /// 006 FR-022: an unlinked mention whose key has a record in `plumb.notlinks`.
    Dismissed,
}

impl MentionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            MentionStatus::Unlinked => "unlinked",
            MentionStatus::Linked => "linked",
            MentionStatus::Marked => "marked",
            MentionStatus::Dismissed => "dismissed",
        }
    }
}

/// One mention (data-model.md `Mention`; contracts/output-json.md). Sorted by (`path`, `line`,
/// `column`, `target`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Mention {
    /// File of the occurrence.
    pub path: RelPath,
    /// 1-based line of the occurrence's first character.
    pub line: u32,
    /// 1-based column of the occurrence's first character, in Unicode scalar values.
    pub column: u32,
    /// The mentioning item: the innermost anchored section containing the occurrence, or the
    /// file.
    pub source: Address,
    /// The mentioned item: the section or file the address names, the document carrying the
    /// name, or the file declaring the term.
    pub target: Address,
    pub kind: MentionKind,
    /// The matched text, with every whitespace run (a line break, several spaces) as one
    /// space; for a `path` mention the path as written (a link destination without its
    /// `#fragment`, not percent-decoded).
    pub text: String,
    pub status: MentionStatus,
    /// The suggested reference type: `[mentions].addresses` for address, name and path
    /// mentions, `[mentions].terms` for term mentions; `null` when not configured.
    pub ref_type: Option<String>,
    /// Resolution 1: the `plumb link` command that declares the reference (with the suggested
    /// type, or a placeholder naming the hard and soft reference types), shell-quoted.
    pub link_command: String,
    /// Resolution 2: the mention marker stating that the mention is not a reference.
    pub marker: String,
    /// 006 resolution 3: the `plumb notlink` command that records that the text is not a link
    /// (with a placeholder for the reason), shell-quoted.
    pub notlink_command: String,
}

/// data-model.md `UnusedMarker.scope`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum MarkerScope {
    /// Inline form: the mentions of its text block.
    Block,
    /// Marker-block form: the mentions of its heading's section and subsections.
    Section,
}

impl MarkerScope {
    pub fn as_str(self) -> &'static str {
        match self {
            MarkerScope::Block => "block",
            MarkerScope::Section => "section",
        }
    }
}

/// data-model.md `UnusedMarker.reason`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum UnusedReason {
    /// The marker names no existing node.
    UnknownTarget,
    /// The marker names an ID or anchor declared more than once.
    AmbiguousTarget,
    /// No mention in its scope names the marker's target or a node inside it.
    CoversNothing,
    /// Every mention it covers is linked by a declared reference.
    Redundant,
}

impl UnusedReason {
    pub fn as_str(self) -> &'static str {
        match self {
            UnusedReason::UnknownTarget => "unknown-target",
            UnusedReason::AmbiguousTarget => "ambiguous-target",
            UnusedReason::CoversNothing => "covers-nothing",
            UnusedReason::Redundant => "redundant",
        }
    }
}

/// data-model.md `UnusedMarker`: a mention marker that marks nothing (never a finding).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct UnusedMarker {
    pub path: RelPath,
    pub line: u32,
    /// The marker's address as written.
    pub target: String,
    pub scope: MarkerScope,
    pub reason: UnusedReason,
}

/// data-model.md `AmbiguousName`: a name value carried by more than one document (never
/// matched). Sorted by (`name`, `field`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AmbiguousName {
    pub name: String,
    pub field: String,
    /// The documents carrying it, sorted.
    pub documents: Vec<Address>,
}

/// data-model.md `MentionsResult.scope`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct MentionsScope {
    /// The narrowing targets as given (empty: the whole corpus).
    pub targets: Vec<String>,
    /// Narrowed to files changed since the baseline lock.
    pub touched: bool,
    /// Linked and marked mentions and unused markers are listed too.
    pub all: bool,
}

/// data-model.md `MentionsResult.counts`: over the whole scope, independent of `all`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct MentionCounts {
    pub unlinked: usize,
    pub linked: usize,
    pub marked: usize,
    /// 006 FR-022: unlinked mentions with a not-a-link record.
    pub dismissed: usize,
}

/// data-model.md `MentionsResult.config`: the `[mentions]` table in force.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct MentionsConfigView {
    pub addresses: Option<String>,
    pub terms: Option<String>,
    pub names: Vec<String>,
}

/// The `result` of `plumb mentions` (data-model.md `MentionsResult`).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct MentionsResult {
    pub scope: MentionsScope,
    /// Unlinked mentions in the scope (with `all`: every mention), sorted.
    pub entries: Vec<Mention>,
    /// Unused mention markers in the scope, sorted by (path, line); only with `all`.
    pub unused_markers: Vec<UnusedMarker>,
    /// Name values carried by more than one document (never matched).
    pub ambiguous_names: Vec<AmbiguousName>,
    pub counts: MentionCounts,
    pub config: MentionsConfigView,
    /// 002 meaning: declared documents, sections and references missing from the graph (so
    /// mentions of them may be missing); `complete` is `false` when it is not zero.
    pub graph_findings: usize,
    /// Set when a narrowing target was refused; the lists and counts are then empty.
    pub refused: Option<TargetError>,
    /// 006 FR-023: records of `plumb.notlinks` that apply to no current mention (with `all`;
    /// sorted by key). With narrowing, those whose mentioning item is in the scope.
    pub unused_notlinks: Vec<crate::notlinks::UnusedNotlink>,
    /// 006 FR-025: the problems of `plumb.notlinks`.
    pub notlinks_problems: Vec<crate::notlinks::NotlinksProblem>,
}

/// What `plumb mentions` lists.
pub struct MentionsRequest<'a> {
    /// Files (corpus-relative paths), document IDs or section addresses; empty: the corpus.
    pub targets: &'a [String],
    pub touched: bool,
    pub all: bool,
}

/// A `plumb mentions` run.
#[derive(Clone, Debug)]
pub struct MentionsRun {
    pub result: MentionsResult,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// One occurrence found by the scanner, before its status is decided.
#[derive(Clone, Debug)]
struct Hit {
    /// Index of the mentioning document in `Parsed.documents`.
    doc: usize,
    /// Index of the text block in that document.
    block: usize,
    /// Source byte offset of the occurrence.
    at: usize,
    line: u32,
    column: u32,
    source: Address,
    target: Address,
    kind: MentionKind,
    text: String,
}

/// 006 FR-027/FR-028: a name value (as written, or folded for case `ignore`) and the
/// documents carrying it, each with the name source it is carried through.
#[derive(Clone, Debug)]
struct NameCand {
    value: String,
    /// (document index, name source index), sorted.
    carriers: Vec<(usize, usize)>,
}

/// 006 FR-027 (case `ignore`): 001's term normalization of a name value: each character
/// lowercased on its own (Unicode default lowercase), whitespace runs as one space, trimmed.
fn fold_name(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for (i, w) in v.split_whitespace().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.extend(w.chars().flat_map(char::to_lowercase));
    }
    out
}

/// The byte length of the text at the start of `rest` that folds ([`fold_name`]) to the
/// folded `value`: each character lowercased, a space of `value` matching a whitespace run.
fn match_folded(rest: &str, value: &str) -> Option<usize> {
    let mut chars = rest.char_indices().peekable();
    let mut buf: std::collections::VecDeque<char> = std::collections::VecDeque::new();
    let mut end = 0;
    for vc in value.chars() {
        crate::work::step(1);
        if vc == ' ' {
            if !buf.is_empty() {
                return None;
            }
            let mut n = 0;
            while let Some(&(i, c)) = chars.peek() {
                if !c.is_whitespace() {
                    break;
                }
                chars.next();
                n += 1;
                end = i + c.len_utf8();
            }
            if n == 0 {
                return None;
            }
            continue;
        }
        if buf.is_empty() {
            let (i, c) = chars.next()?;
            if c.is_whitespace() {
                return None;
            }
            buf.extend(c.to_lowercase());
            end = i + c.len_utf8();
        }
        if buf.pop_front()? != vc {
            return None;
        }
    }
    buf.is_empty().then_some(end)
}

/// An unambiguous document: its index in `Parsed.documents` and its unambiguous anchors.
struct IdEntry<'a> {
    doc: usize,
    anchors: BTreeSet<&'a str>,
}

/// The per-run lookup tables (research R2): addresses, names and terms.
pub struct MentionIndex<'a> {
    corpus: &'a Corpus,
    parsed: &'a Parsed,
    ids: BTreeMap<&'a str, IdEntry<'a>>,
    /// 006 research R5 `PathIndex`: corpus path → document index, for documents with a usable,
    /// unambiguous ID.
    paths: BTreeMap<&'a str, usize>,
    /// Names that start with a token character, by their first token, longest name first
    /// (case `exact`).
    names: BTreeMap<String, Vec<NameCand>>,
    /// Names that start with another character, by that character, longest first.
    punct_names: BTreeMap<char, Vec<NameCand>>,
    /// 006 FR-027: case-`ignore` names, folded ([`fold_name`]), by their folded first
    /// character, longest first. Looked up with the first character of the text's character
    /// lowercased, so `İ` (two characters lowercased) and `K` (Kelvin sign) find their names.
    folded_first: BTreeMap<char, Vec<NameCand>>,
    /// 006 research R9: each document's membership in each name source's scope.
    membership: ScopeMembership,
    /// First word of a normalized term → (normalized term, document index), longest first.
    terms: BTreeMap<String, Vec<(String, usize)>>,
    /// Name values carried by more than one document, sorted (never matched).
    pub ambiguous_names: Vec<AmbiguousName>,
    /// The placeholder for the reference type in a link command without a suggested type.
    placeholder: String,
    /// 006 FR-022: the keys of the not-a-link records (from, to, text).
    dismissals: BTreeSet<crate::notlinks::OwnedKey>,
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

/// A word of a shell command line, single-quoted when it contains anything but
/// `[A-Za-z0-9#/._:=@+-]` (the quoting of the MCP tools' full commands): an address stays
/// unquoted, a placeholder such as `<requires|see-also>` is quoted.
fn shell_word(s: &str) -> String {
    let plain = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "#/._:=@+-".contains(c));
    if plain {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// True if `m` is `t` or lies inside `t` (a section of file `t`, or a subsection of `t`).
/// `doc` is the document of `m` (needed only when both are sections of one document).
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

/// The innermost section of `doc` whose range contains source offset `at`, `None` for the
/// file (sections are in source order with nested ranges).
fn innermost(doc: &Document, at: usize) -> Option<usize> {
    let before = doc.sections.partition_point(|s| s.range.start <= at);
    (0..before)
        .rev()
        .find(|&i| doc.sections[i].range.contains(&at))
}

impl<'a> MentionIndex<'a> {
    /// Build the index for a parsed corpus under `corpus.schema`'s `[mentions]`.
    pub fn new(corpus: &'a Corpus, parsed: &'a Parsed) -> MentionIndex<'a> {
        let config = &corpus.schema.mentions;
        let mut ids: BTreeMap<&'a str, IdEntry<'a>> = BTreeMap::new();
        for (i, doc) in parsed.documents.iter().enumerate() {
            crate::work::step(1);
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

        // Names (006 FR-027, FR-028): value → (document, name source) for every unambiguous
        // document, per case rule; a value is resolved per mentioning file among the carriers
        // whose name source has the file in scope.
        let scopes: Vec<CompiledScope> = config
            .names
            .iter()
            .map(|n| {
                CompiledScope::compile(&n.scope).unwrap_or_else(|_| {
                    CompiledScope::compile(&crate::schema::Scope::All).expect("whole corpus")
                })
            })
            .collect();
        let membership = ScopeMembership::new(
            &scopes,
            parsed
                .documents
                .iter()
                .map(|d| (d.path.as_str(), d.doc_type.as_deref())),
        );
        let mut exact: BTreeMap<String, BTreeSet<(usize, usize)>> = BTreeMap::new();
        // Folded value → (smallest spelling as written, carriers).
        let mut folded: BTreeMap<String, (String, BTreeSet<(usize, usize)>)> = BTreeMap::new();
        for entry in ids.values() {
            let doc = &parsed.documents[entry.doc];
            for (si, src) in config.names.iter().enumerate() {
                for v in field_values(doc, &src.field) {
                    crate::work::step(1);
                    if v.is_empty() {
                        continue;
                    }
                    match src.case {
                        CaseRule::Exact => {
                            exact
                                .entry(v.to_string())
                                .or_default()
                                .insert((entry.doc, si));
                        }
                        CaseRule::Ignore => {
                            let f = fold_name(v);
                            if f.is_empty() {
                                continue;
                            }
                            let e = folded
                                .entry(f)
                                .or_insert_with(|| (v.to_string(), BTreeSet::new()));
                            if v < e.0.as_str() {
                                e.0 = v.to_string();
                            }
                            e.1.insert((entry.doc, si));
                        }
                    }
                }
            }
        }
        // FR-028: a value is ambiguous for the mentioning files that see several of its
        // documents in scope; listed once per (value, field, candidate set).
        let mut ambiguous_names = Vec::new();
        let mentioning: Vec<usize> = ids.values().map(|e| e.doc).collect();
        // FR-028 across case rules: an occurrence of an exact value `v` is also an occurrence of
        // the case-`ignore` value `fold_name(v)`, so their carriers are candidates together. A
        // set already listed for an exact spelling is not listed again for the folded value.
        let mut listed: BTreeMap<String, BTreeSet<Vec<usize>>> = BTreeMap::new();
        // `exact`: the value is an exact spelling (its sets are recorded under `key`, the
        // folded value); otherwise the folded value `key` (sets recorded there are skipped).
        let mut ambiguity =
            |shown: &str, key: &str, exact: bool, carriers: &BTreeSet<(usize, usize)>| {
                let docs: BTreeSet<usize> = carriers.iter().map(|(d, _)| *d).collect();
                if docs.len() < 2 {
                    return;
                }
                let mut sets: BTreeSet<Vec<usize>> = BTreeSet::new();
                for &m in &mentioning {
                    crate::work::step(1);
                    let set: BTreeSet<usize> = carriers
                        .iter()
                        .filter(|(_, si)| membership.contains(m, *si))
                        .map(|(d, _)| *d)
                        .collect();
                    if set.len() > 1 {
                        sets.insert(set.into_iter().collect());
                    }
                }
                for set in sets {
                    let seen = listed.entry(key.to_string()).or_default();
                    if exact {
                        seen.insert(set.clone());
                    } else if seen.contains(&set) {
                        continue;
                    }
                    let documents: Vec<Address> = set
                        .iter()
                        .filter_map(|d| parsed.documents[*d].file_address())
                        .collect();
                    let fields: BTreeSet<&str> = carriers
                        .iter()
                        .filter(|(d, _)| set.contains(d))
                        .map(|(_, si)| config.names[*si].field.as_str())
                        .collect();
                    for field in fields {
                        ambiguous_names.push(AmbiguousName {
                            name: shown.to_string(),
                            field: field.to_string(),
                            documents: documents.clone(),
                        });
                    }
                }
            };
        let mut names: BTreeMap<String, Vec<NameCand>> = BTreeMap::new();
        let mut punct_names: BTreeMap<char, Vec<NameCand>> = BTreeMap::new();
        for (value, carriers) in &exact {
            let key = fold_name(value);
            match folded.get(&key) {
                Some((_, more)) => {
                    ambiguity(value, &key, true, &carriers.union(more).copied().collect())
                }
                None => ambiguity(value, &key, true, carriers),
            }
            let cand = NameCand {
                value: value.clone(),
                carriers: carriers.iter().copied().collect(),
            };
            let first = leading_token(value);
            if !first.is_empty() {
                names.entry(first.to_string()).or_default().push(cand);
            } else if let Some(c) = value.chars().next() {
                punct_names.entry(c).or_default().push(cand);
            }
        }
        let mut folded_first: BTreeMap<char, Vec<NameCand>> = BTreeMap::new();
        for (value, (shown, carriers)) in &folded {
            ambiguity(shown, value, false, carriers);
            let cand = NameCand {
                value: value.clone(),
                carriers: carriers.iter().copied().collect(),
            };
            if let Some(c) = value.chars().next() {
                folded_first.entry(c).or_default().push(cand);
            }
        }
        for v in names
            .values_mut()
            .chain(punct_names.values_mut())
            .chain(folded_first.values_mut())
        {
            v.sort_by(|a, b| {
                b.value
                    .len()
                    .cmp(&a.value.len())
                    .then(a.value.cmp(&b.value))
            });
        }
        ambiguous_names.sort();
        ambiguous_names.dedup();

        // Terms: declared in exactly one file, by an unambiguous document.
        let mut terms: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
        if config.terms.is_some() {
            let mut declared: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
            for (i, doc) in parsed.documents.iter().enumerate() {
                for t in &doc.terms {
                    crate::work::step(1);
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

        // `<hard types|soft types>`, each class by name (FR-009: a placeholder naming them).
        let types: Vec<&str> = [RefClass::Hard, RefClass::Soft]
            .iter()
            .flat_map(|class| {
                corpus
                    .schema
                    .ref_types
                    .values()
                    .filter(move |t| t.class == *class)
                    .map(|t| t.name.as_str())
            })
            .collect();
        let paths = ids
            .values()
            .map(|e| (parsed.documents[e.doc].path.as_str(), e.doc))
            .collect();
        MentionIndex {
            corpus,
            parsed,
            ids,
            paths,
            names,
            punct_names,
            folded_first,
            membership,
            terms,
            ambiguous_names,
            placeholder: format!("<{}>", types.join("|")),
            dismissals: crate::notlinks::keys(corpus),
        }
    }

    /// The document an address belongs to, if its ID is known (unambiguous).
    fn doc_of(&self, addr: &Address) -> Option<usize> {
        self.ids.get(addr.doc_id()).map(|e| e.doc)
    }

    /// The mentioning item for a position in `doc` whose innermost section is `owner`: that
    /// section if it is a graph node, else the nearest enclosing section that is, else the
    /// file.
    fn item_at(&self, doc: &Document, owner: Option<usize>) -> Option<Address> {
        let id = doc.id.as_ref()?;
        if let Some(i) = owner {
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

    /// Every occurrence in document `di` (with content `content`), appended to `out` unsorted.
    fn scan_document(&self, di: usize, content: &str, out: &mut Vec<Hit>) {
        let doc = &self.parsed.documents[di];
        let usable = doc
            .file_address()
            .is_some_and(|a| self.parsed.graph.node(&a).is_some());
        if !usable {
            return; // no usable ID: no mentioning item
        }
        let mut lines: Option<LineIndex> = None;
        let mut word = String::new();
        for (bi, block) in doc.text_blocks.iter().enumerate() {
            crate::work::step(1);
            let Some(source) = self.item_at(doc, block.owner) else {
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
                let punct = !is_token_char(c) && self.punct_names.contains_key(&c);
                let folded = !self.folded_first.is_empty()
                    && c.to_lowercase()
                        .next()
                        .is_some_and(|l| self.folded_first.contains_key(&l));
                if !token_start && !word_start && !punct && !folded {
                    continue;
                }
                let after_token = before.is_some_and(is_token_char);
                let Some((end, kind, target)) = self.best_at(
                    di,
                    text,
                    p,
                    (token_start, word_start, punct, after_token),
                    &mut word,
                ) else {
                    continue;
                };
                skip_to = end;
                if self.doc_of(&target) == Some(di) {
                    continue; // own file, sections, names or terms (FR-004)
                }
                let lines = lines.get_or_insert_with(|| LineIndex::new(content));
                let at = block.source_offset(p);
                let line = lines.line(at);
                let line_start = content[..at].rfind('\n').map_or(0, |i| i + 1);
                out.push(Hit {
                    doc: di,
                    block: bi,
                    at,
                    line,
                    column: content[line_start..at].chars().count() as u32 + 1,
                    source: source.clone(),
                    target,
                    kind,
                    text: collapse_ws(&text[p..end]),
                });
            }
        }
        self.scan_paths(di, out);
    }

    /// 006 FR-010–FR-013: the path mentions of document `di` (code spans and link or image
    /// destinations), appended to `out`. A mention of the document itself is not reported.
    fn scan_paths(&self, di: usize, out: &mut Vec<Hit>) {
        let doc = &self.parsed.documents[di];
        let sources = doc
            .code_spans
            .iter()
            .map(|s| (s.owner, s.block, s.at, s.line, s.column, &s.text, None))
            .chain(doc.link_dests.iter().map(|l| {
                (
                    l.owner,
                    l.block,
                    l.at,
                    l.line,
                    l.column,
                    &l.dest,
                    l.fragment.as_deref(),
                )
            }));
        for (owner, block, at, line, column, text, fragment) in sources {
            crate::work::step(1);
            let Some(target) = self.path_target(&doc.path, text, fragment) else {
                continue;
            };
            if self.doc_of(&target) == Some(di) {
                continue; // own file (FR-004)
            }
            let Some(source) = self.item_at(doc, owner) else {
                continue;
            };
            out.push(Hit {
                doc: di,
                block,
                at,
                line,
                column,
                source,
                target,
                kind: MentionKind::Path,
                text: text.clone(),
            });
        }
    }

    /// FR-012, FR-013: the item a candidate path written in the file at `from` names: the
    /// resolved document's section when `fragment` is one of its unambiguous anchors, else the
    /// file.
    fn path_target(&self, from: &RelPath, path: &str, fragment: Option<&str>) -> Option<Address> {
        crate::work::lookup(self.paths.len());
        let di = resolve_path(&self.paths, from.as_str(), path)?;
        let id = self.parsed.documents[di].id.as_ref()?;
        let entry = self.ids.get(id.as_str())?;
        match fragment.filter(|f| entry.anchors.contains(f)) {
            Some(a) => Address::parse(&format!("{id}#{a}")),
            None => Some(Address::file(id)),
        }
    }

    /// The best candidate starting at `p`: (end, kind, target).
    /// `at`: (token start, word start, an exact name starts with this non-token character,
    /// the previous character is a token character).
    fn best_at(
        &self,
        di: usize,
        text: &str,
        p: usize,
        at: (bool, bool, bool, bool),
        word: &mut String,
    ) -> Option<(usize, MentionKind, Address)> {
        let (token_start, word_start, punct, after_token) = at;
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
        // A name needs a token boundary after it only where its own last character is a
        // token character; otherwise that character is the boundary (lead decision on `§ 4`).
        let name_fits = |name: &str| {
            rest.starts_with(name)
                && (!name.ends_with(is_token_char)
                    || !rest[name.len()..].starts_with(is_token_char))
        };
        if token_start {
            let token = leading_token(rest);
            crate::work::lookup(self.ids.len());
            if let Some((id, entry)) = self.ids.get_key_value(token) {
                let file_end = p + token.len();
                let anchor = text[file_end..]
                    .strip_prefix('#')
                    .map(leading_token)
                    .filter(|a| entry.anchors.contains(a));
                let file = Address::parse(id).expect("an ID is an address");
                match anchor {
                    Some(a) => offer(
                        file_end + 1 + a.len(),
                        MentionKind::Address,
                        Address::parse(&format!("{id}#{a}")).unwrap_or(file),
                    ),
                    None => offer(file_end, MentionKind::Address, file),
                }
            }
        }
        // FR-028: every name value matching here, exact and case-`ignore` alike, as (length,
        // value); per length, longest first, the in-scope carriers of all of them together
        // decide: one document is a mention, several are ambiguous (try a shorter length).
        let mut matched: Vec<(usize, &NameCand)> = Vec::new();
        let c = rest.chars().next().expect("a character at p");
        if token_start {
            crate::work::lookup(self.names.len());
            for cand in self.names.get(leading_token(rest)).into_iter().flatten() {
                crate::work::step(1);
                if name_fits(&cand.value) {
                    matched.push((cand.value.len(), cand));
                }
            }
        }
        if punct {
            crate::work::lookup(self.punct_names.len());
            for cand in self.punct_names.get(&c).into_iter().flatten() {
                crate::work::step(1);
                if name_fits(&cand.value) {
                    matched.push((cand.value.len(), cand));
                }
            }
        }
        if let Some(l) = c.to_lowercase().next()
            && !self.folded_first.is_empty()
        {
            crate::work::lookup(self.folded_first.len());
            for cand in self.folded_first.get(&l).into_iter().flatten() {
                crate::work::step(1);
                // A value starting with a token character needs a token boundary before it.
                if cand.value.starts_with(is_token_char) && after_token {
                    continue;
                }
                if let Some(len) = self.folded_fits(rest, cand) {
                    matched.push((len, cand));
                }
            }
        }
        matched.sort_by_key(|m| std::cmp::Reverse(m.0));
        let mut i = 0;
        while i < matched.len() {
            let len = matched[i].0;
            let j = i + matched[i..].iter().take_while(|m| m.0 == len).count();
            if let Some(file) = self.resolve_names(di, matched[i..j].iter().map(|m| m.1)) {
                offer(p + len, MentionKind::Name, file);
                break;
            }
            i = j;
        }
        if word_start && !self.terms.is_empty() {
            // 001 normalization (`str::to_lowercase`, so a final sigma reads as `ς`): the
            // first word of a term is a whole word, lowercased as a whole.
            word.clear();
            word.push_str(&leading_word(rest).to_lowercase());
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

    /// FR-028: the document that name values matching one occurrence name in mentioning
    /// document `di`: the only carrier whose name source has `di` in scope; `None` when none or
    /// several (ambiguous for `di`).
    fn resolve_names<'c>(
        &self,
        di: usize,
        cands: impl Iterator<Item = &'c NameCand>,
    ) -> Option<Address> {
        let mut found: Option<usize> = None;
        for &(doc, si) in cands.flat_map(|c| &c.carriers) {
            crate::work::step(1);
            if !self.membership.contains(di, si) {
                continue;
            }
            match found {
                None => found = Some(doc),
                Some(d) if d == doc => {}
                Some(_) => return None,
            }
        }
        self.parsed.documents[found?].file_address()
    }

    /// FR-027 (case `ignore`): the length of the text at the start of `rest` that folds to
    /// `cand`'s value, with the name boundary rule at its end.
    fn folded_fits(&self, rest: &str, cand: &NameCand) -> Option<usize> {
        let len = match_folded(rest, &cand.value)?;
        (!cand.value.ends_with(is_token_char) || !rest[len..].starts_with(is_token_char))
            .then_some(len)
    }

    /// The occurrences in document `di` only.
    fn scan_doc_hits(&self, di: usize) -> Vec<Hit> {
        let mut out = Vec::new();
        let doc = &self.parsed.documents[di];
        if let Some(content) = self.corpus.files().get(&doc.path) {
            self.scan_document(di, content, &mut out);
        }
        out
    }

    /// Research R5: the occurrences, anywhere in the corpus, whose target is one of `targets`.
    /// A document is scanned only if its text blocks contain one of the targets' IDs or names,
    /// or (terms enabled) the first word of one of their terms in the block text, both read
    /// through [`fold_lower`], or (006) one of its code spans or link destinations ends in the
    /// file name of a target's document; that prefilter only skips documents that cannot contain a match,
    /// so the result equals the full scan restricted to the targets.
    fn inbound_hits(&self, targets: &BTreeSet<Address>) -> Vec<Hit> {
        let target_docs: BTreeSet<usize> = targets.iter().filter_map(|t| self.doc_of(t)).collect();
        if target_docs.is_empty() {
            return Vec::new();
        }
        let mut needles: BTreeSet<&str> = BTreeSet::new();
        let mut lower_needles: BTreeSet<String> = BTreeSet::new();
        for cands in self.names.values().chain(self.punct_names.values()) {
            for cand in cands {
                crate::work::step(1);
                if cand.carriers.iter().any(|(d, _)| target_docs.contains(d)) {
                    needles.insert(&cand.value);
                }
            }
        }
        // 006: a case-`ignore` name's first chunk, folded as the block text is.
        for cands in self.folded_first.values() {
            for cand in cands {
                crate::work::step(1);
                if cand.carriers.iter().any(|(d, _)| target_docs.contains(d))
                    && let Some(first) = cand.value.split(' ').next()
                {
                    lower_needles.insert(fold_lower(first));
                }
            }
        }
        for (first, cands) in &self.terms {
            crate::work::step(1);
            if cands.iter().any(|(_, d)| target_docs.contains(d)) {
                lower_needles.insert(fold_lower(first));
            }
        }
        // 006: a path source can resolve to a target only when its last segment is the
        // target's file name (resolution is byte-exact).
        let mut file_names: BTreeSet<&str> = BTreeSet::new();
        for d in &target_docs {
            let doc = &self.parsed.documents[*d];
            if let Some(id) = &doc.id {
                needles.insert(id.as_str());
            }
            file_names.insert(last_segment(doc.path.as_str()));
        }
        let mut out = Vec::new();
        for (i, doc) in self.parsed.documents.iter().enumerate() {
            crate::work::step(1);
            let named = |p: &str| {
                crate::work::lookup(file_names.len());
                file_names.contains(last_segment(p))
            };
            let hit = doc.text_blocks.iter().any(|b| {
                crate::work::step(1);
                needles.iter().any(|n| b.text.contains(n))
                    || (!lower_needles.is_empty() && {
                        let lower = fold_lower(&b.text);
                        lower_needles.iter().any(|n| lower.contains(n.as_str()))
                    })
            }) || doc.code_spans.iter().any(|s| named(&s.text))
                || doc.link_dests.iter().any(|l| named(&l.dest));
            if !hit {
                continue;
            }
            let Some(content) = self.corpus.files().get(&doc.path) else {
                continue;
            };
            let mut found = Vec::new();
            self.scan_document(i, content, &mut found);
            out.extend(found.into_iter().filter(|h| {
                crate::work::lookup(targets.len());
                targets.contains(&h.target)
            }));
        }
        out
    }

    /// How a mention marker resolves: its node, or why it names none.
    fn resolve_marker(&self, m: &MentionMarker) -> Result<Address, UnusedReason> {
        let Some(a) = Address::parse(&m.target) else {
            return Err(UnusedReason::UnknownTarget);
        };
        if self.parsed.graph.node(&a).is_some() {
            Ok(a)
        } else if self.parsed.graph.is_ambiguous(&a) {
            Err(UnusedReason::AmbiguousTarget)
        } else {
            Err(UnusedReason::UnknownTarget)
        }
    }

    /// FR-005: whether `source` (in document `doc`), an enclosing section or its file declares
    /// a reference (any type, resolved) to `target`, to a node enclosing it or to a node
    /// inside it.
    fn linked(&self, doc: &Document, source: &Address, target: &Address) -> bool {
        let g = &self.parsed.graph;
        let Some(id) = doc.id.as_ref() else {
            return false;
        };
        let Some(td) = self.doc_of(target).map(|d| &self.parsed.documents[d]) else {
            return false;
        };
        let mut chain = vec![source.clone()];
        if let Some(a) = source.anchor() {
            for up in doc.ancestors.get(a).into_iter().flatten() {
                chain.extend(Address::parse(&format!("{id}#{up}")));
            }
            chain.push(Address::file(id));
        }
        for n in chain.iter().filter_map(|a| g.node(a)) {
            for (to, kind) in g.outgoing(n) {
                crate::work::step(1);
                if !matches!(kind, EdgeKind::Ref { .. }) {
                    continue;
                }
                let u = g.address(to);
                if within(td, target, u) || within(td, u, target) {
                    return true;
                }
            }
        }
        false
    }

    /// The mention markers of document `di`: (marker, block index for inline markers).
    fn markers(&self, di: usize) -> Vec<(&'a MentionMarker, Option<usize>)> {
        let doc = &self.parsed.documents[di];
        doc.text_blocks
            .iter()
            .enumerate()
            .flat_map(|(bi, b)| b.inline_markers.iter().map(move |m| (m, Some(bi))))
            .chain(doc.mention_markers.iter().map(|m| (m, None)))
            .collect()
    }

    /// Decide the status of every occurrence of document `di` and render the suggestions.
    /// Returns the mentions (in `hits` order) and, per marker of the document (in
    /// [`Self::markers`] order), `None` when it covers no occurrence, else whether it covers
    /// one that is not linked.
    fn classify_doc(&self, di: usize, hits: &[Hit]) -> (Vec<Mention>, Vec<Option<bool>>) {
        let doc = &self.parsed.documents[di];
        let markers = self.markers(di);
        let resolved: Vec<Option<Address>> = markers
            .iter()
            .map(|(m, _)| self.resolve_marker(m).ok())
            .collect();
        let mut used: Vec<Option<bool>> = vec![None; markers.len()];
        let mut out = Vec::with_capacity(hits.len());
        for h in hits {
            let linked = self.linked(doc, &h.source, &h.target);
            let mut marked = false;
            if let Some(td) = self.doc_of(&h.target).map(|d| &self.parsed.documents[d]) {
                for (i, ((m, block), node)) in markers.iter().zip(&resolved).enumerate() {
                    crate::work::step(1);
                    let Some(node) = node else { continue };
                    let applies = match &m.scope {
                        MentionScope::Block => *block == Some(h.block),
                        MentionScope::Section { range, .. } => range.contains(&h.at),
                    };
                    if applies && within(td, &h.target, node) {
                        marked = true;
                        let u = used[i].get_or_insert(false);
                        *u |= !linked;
                    }
                }
            }
            let status = if linked {
                MentionStatus::Linked
            } else if marked {
                MentionStatus::Marked
            } else if !self.dismissals.is_empty() && {
                crate::work::lookup(self.dismissals.len());
                self.dismissals.contains(&(
                    h.source.as_str().to_string(),
                    h.target.as_str().to_string(),
                    h.text.clone(),
                ))
            } {
                MentionStatus::Dismissed
            } else {
                MentionStatus::Unlinked
            };
            out.push(self.mention(doc, h, status));
        }
        (out, used)
    }

    /// The output form of an occurrence with its status and suggestions.
    fn mention(&self, doc: &Document, h: &Hit, status: MentionStatus) -> Mention {
        let config = &self.corpus.schema.mentions;
        let ref_type = match h.kind {
            MentionKind::Address | MentionKind::Name | MentionKind::Path => {
                config.addresses.clone()
            }
            MentionKind::Term => config.terms.clone(),
        };
        let link_command = format!(
            "plumb link {} {} {}",
            shell_word(h.source.as_str()),
            shell_word(ref_type.as_deref().unwrap_or(&self.placeholder)),
            shell_word(h.target.as_str())
        );
        Mention {
            path: doc.path.clone(),
            line: h.line,
            column: h.column,
            source: h.source.clone(),
            target: h.target.clone(),
            kind: h.kind,
            text: h.text.clone(),
            status,
            ref_type,
            link_command,
            marker: format!("<!-- plumb:mention {} -->", h.target),
            notlink_command: format!(
                "plumb notlink {} {} --text {} --reason {}",
                shell_word(h.source.as_str()),
                shell_word(h.target.as_str()),
                shell_word(&h.text),
                shell_word("<why it is not a link>")
            ),
        }
    }

    /// The unused markers of document `di` (with their source offsets), given the `used`
    /// flags of [`Self::classify_doc`] over every occurrence of the document.
    fn unused(&self, di: usize, used: &[Option<bool>]) -> Vec<(UnusedMarker, usize)> {
        let doc = &self.parsed.documents[di];
        self.markers(di)
            .into_iter()
            .zip(used)
            .filter_map(|((m, _), u)| {
                let reason = match (self.resolve_marker(m), u) {
                    (Err(r), _) => r,
                    (Ok(_), None) => UnusedReason::CoversNothing,
                    (Ok(_), Some(false)) => UnusedReason::Redundant,
                    (Ok(_), Some(true)) => return None,
                };
                Some((
                    UnusedMarker {
                        path: doc.path.clone(),
                        line: m.line,
                        target: m.target.clone(),
                        scope: match m.scope {
                            MentionScope::Block => MarkerScope::Block,
                            MentionScope::Section { .. } => MarkerScope::Section,
                        },
                        reason,
                    },
                    m.range.start,
                ))
            })
            .collect()
    }

    /// Classify `hits` (of any documents) and keep the unlinked ones, sorted, each once.
    fn unlinked(&self, mut hits: Vec<Hit>) -> Vec<Mention> {
        hits.sort_by_key(|h| h.doc);
        let mut out = Vec::new();
        let mut i = 0;
        while i < hits.len() {
            let d = hits[i].doc;
            let j = i + hits[i..].iter().take_while(|h| h.doc == d).count();
            let (ms, _) = self.classify_doc(d, &hits[i..j]);
            out.extend(
                ms.into_iter()
                    .filter(|m| m.status == MentionStatus::Unlinked),
            );
            i = j;
        }
        sort(&mut out);
        out.dedup();
        out
    }

    /// Every mention of the corpus with its status (sorted) and, per mention, its document
    /// index; every unused marker (sorted) with its source offset.
    fn everything(&self) -> Everything {
        let mut mentions: Vec<(Mention, usize)> = Vec::new();
        let mut unused = Vec::new();
        for di in 0..self.parsed.documents.len() {
            let hits = self.scan_doc_hits(di);
            let (ms, used) = self.classify_doc(di, &hits);
            mentions.extend(ms.into_iter().map(|m| (m, di)));
            unused.extend(self.unused(di, &used));
        }
        mentions.sort_by(|(a, _), (b, _)| key(a).cmp(&key(b)));
        unused.sort();
        Everything { mentions, unused }
    }
}

struct Everything {
    mentions: Vec<(Mention, usize)>,
    unused: Vec<(UnusedMarker, usize)>,
}

/// The keys of the dismissed mentions (the records in use).
fn dismissed(e: &Everything) -> BTreeSet<crate::notlinks::OwnedKey> {
    e.mentions
        .iter()
        .filter(|(m, _)| m.status == MentionStatus::Dismissed)
        .map(|(m, _)| {
            (
                m.source.as_str().to_string(),
                m.target.as_str().to_string(),
                m.text.clone(),
            )
        })
        .collect()
}

/// 006 FR-023: the keys of the records of `plumb.notlinks` that dismiss a current mention
/// (`notlink --prune` keeps exactly these).
pub fn dismissed_keys(corpus: &Corpus, parsed: &Parsed) -> BTreeSet<crate::notlinks::OwnedKey> {
    dismissed(&MentionIndex::new(corpus, parsed).everything())
}

/// 006 FR-024: the status of the mention with key `(from, to, text)` (the best one when the
/// mentioning item mentions the same text several times: unlinked first), `None` when no
/// current mention has the key. Scans only the mentioning item's document.
pub fn status_of(
    corpus: &Corpus,
    parsed: &Parsed,
    key: &crate::notlinks::OwnedKey,
) -> Option<MentionStatus> {
    let index = MentionIndex::new(corpus, parsed);
    let from = Address::parse(&key.0)?;
    let di = index.doc_of(&from)?;
    let hits = index.scan_doc_hits(di);
    let (ms, _) = index.classify_doc(di, &hits);
    ms.into_iter()
        .filter(|m| m.source.as_str() == key.0 && m.target.as_str() == key.1 && m.text == key.2)
        .map(|m| m.status)
        .min_by_key(|s| match s {
            MentionStatus::Unlinked => 0,
            MentionStatus::Dismissed => 1,
            MentionStatus::Marked => 2,
            MentionStatus::Linked => 3,
        })
}

/// The byte length of the text at the start of `text` that matches the normalized `term`
/// (001 `normalize_term`: `str::to_lowercase` of the words, a whitespace run for each space),
/// ending at a word boundary. Each of the term's words is compared with the text's
/// whitespace-free chunk (the last one with a prefix of it) lowercased as a whole string, as
/// `normalize_term` lowercases it (context-dependent mappings such as a final sigma agree, since
/// the chunk ends where the term's word ends). Lowercasing maps a character to one to three
/// characters, so only chunks and prefixes of at most as many characters as the term's word are
/// lowercased: the work is bounded by the term's length.
fn match_term(text: &str, term: &str) -> Option<usize> {
    let parts: Vec<&str> = term.split(' ').collect();
    let mut pos = 0;
    for (k, part) in parts.iter().enumerate() {
        let want = part.chars().count();
        let rest = &text[pos..];
        // The chunk: the non-whitespace run here, read up to `want` characters (+1 to see
        // whether it is longer).
        let mut ends: Vec<usize> = Vec::with_capacity(want + 1);
        for (i, c) in rest.char_indices() {
            if c.is_whitespace() || ends.len() > want {
                break;
            }
            ends.push(i + c.len_utf8());
        }
        let last = k + 1 == parts.len();
        if !last {
            // The whole chunk is the word.
            let chunk_end = *ends.last()?;
            if ends.len() > want
                || !rest[chunk_end..].starts_with(char::is_whitespace)
                || rest[..chunk_end].to_lowercase() != *part
            {
                return None;
            }
            let ws = rest[chunk_end..]
                .find(|c: char| !c.is_whitespace())
                .unwrap_or(rest.len() - chunk_end);
            pos += chunk_end + ws;
            continue;
        }
        // The last word: the shortest prefix of the chunk that lowercases to it and ends at a
        // word boundary.
        for &e in ends.iter().take(want) {
            if rest[e..].starts_with(char::is_alphanumeric) {
                continue;
            }
            if rest[..e].to_lowercase() == *part {
                return Some(pos + e);
            }
        }
        return None;
    }
    None
}

/// `s` lowercased, with `ς` read as `σ` (the per-character lowercase): the inbound prefilter's
/// view of a term's first word and of a block's text. `str::to_lowercase` is context-dependent
/// only for a final sigma: the scanner lowercases a word alone (`ΝΌΜΟΣ` → `νόμος`), while the
/// same `Σ` in a longer string can read as `σ` (`ΝΌΜΟΣ.Α` → `νόμοσ.α`, a case-ignorable `.` and
/// a letter follow). Every other mapping is per character, so whenever a word lowercases to a
/// term's first word, the folded block text contains the folded first word.
fn fold_lower(s: &str) -> String {
    // `str::to_lowercase` (with its ASCII fast path) differs from the per-character mapping
    // only where it writes `ς` for `Σ`; reading every `ς` as `σ` removes that difference.
    let lower = s.to_lowercase();
    if lower.contains('ς') {
        lower.replace('ς', "σ")
    } else {
        lower
    }
}

/// The last `/`-separated segment of `p`.
fn last_segment(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// 006 contracts/syntax.md: a candidate path is `["/"] segment *("/" segment)`, each segment
/// one or more characters other than `/`, `\`, whitespace, `*`, `?`, `[`, `]`, `:` and `#`, the
/// last one containing a `.` and not being `.` or `..` (FR-011: it ends in a file name).
fn valid_path(c: &str) -> bool {
    let body = c.strip_prefix('/').unwrap_or(c);
    !body.is_empty()
        && body.split('/').all(|s| {
            !s.is_empty()
                && !s.chars().any(|ch| {
                    ch.is_whitespace() || matches!(ch, '\\' | '*' | '?' | '[' | ']' | ':' | '#')
                })
        })
        && last_segment(body).contains('.')
        // The last segment is the file name: `.` or `..` there would normalize to another
        // name (`docs/x.md/.` → `docs/x.md`), and the inbound prefilter relies on the raw last
        // segment being the resolved file's name (every other `.`/`..` is a directory step).
        && !matches!(last_segment(body), "." | "..")
}

/// Lexical `.`/`..` normalization of path segments; `None` when they leave the root.
fn normalize_segments<'s>(parts: impl Iterator<Item = &'s str>) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    for p in parts {
        match p {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            p => out.push(p),
        }
    }
    Some(out.join("/"))
}

/// 006 FR-011, FR-012 (research R5): the document (by `index`, corpus path → document) that the
/// candidate path `c`, written in the file at corpus path `from`, names: relative to `from`'s
/// directory first, then to the corpus root (a leading `/`: the root only); `.` and `..`
/// normalized lexically, a path leaving the root resolves to nothing; byte-exact, no
/// percent-decoding.
pub fn resolve_path<T: Copy>(index: &BTreeMap<&str, T>, from: &str, c: &str) -> Option<T> {
    if !valid_path(c) {
        return None;
    }
    let lookup = |p: Option<String>| p.and_then(|p| index.get(p.as_str()).copied());
    if let Some(rest) = c.strip_prefix('/') {
        return lookup(normalize_segments(rest.split('/')));
    }
    let dir = from.rsplit_once('/').map_or("", |(d, _)| d);
    lookup(normalize_segments(dir.split('/').chain(c.split('/'))))
        .or_else(|| lookup(normalize_segments(c.split('/'))))
}

/// `s` with every whitespace run as one space (data-model.md `Mention.text`: a line break or
/// several spaces inside a matched term read as one space).
fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            ws = true;
        } else {
            if ws {
                out.push(' ');
                ws = false;
            }
            out.push(c);
        }
    }
    out
}

fn key(m: &Mention) -> (&RelPath, u32, u32, &Address) {
    (&m.path, m.line, m.column, &m.target)
}

fn sort(out: &mut [Mention]) {
    out.sort_by(|a, b| key(a).cmp(&key(b)));
}

/// Every mention of the corpus with its status, and every unused marker, each sorted.
pub fn all(corpus: &Corpus, parsed: &Parsed) -> (Vec<Mention>, Vec<UnusedMarker>) {
    let e = MentionIndex::new(corpus, parsed).everything();
    (
        e.mentions.into_iter().map(|(m, _)| m).collect(),
        e.unused.into_iter().map(|(u, _)| u).collect(),
    )
}

/// The ambiguous names of the corpus (data-model.md `AmbiguousName`), sorted.
pub fn ambiguous_names(corpus: &Corpus, parsed: &Parsed) -> Vec<AmbiguousName> {
    MentionIndex::new(corpus, parsed).ambiguous_names
}

/// `plumb mentions` (FR-009): the unlinked mentions of the corpus, or of the mentioning items
/// in the given files and addresses (their sections included) or in touched files; with `all`
/// also linked and marked ones and unused markers.
pub fn mentions(corpus: &Corpus, req: &MentionsRequest<'_>) -> MentionsRun {
    let parsed = corpus.parse();
    let config = &corpus.schema.mentions;
    let index = MentionIndex::new(corpus, &parsed);
    let mut result = MentionsResult {
        scope: MentionsScope {
            targets: req.targets.to_vec(),
            touched: req.touched,
            all: req.all,
        },
        entries: Vec::new(),
        unused_markers: Vec::new(),
        ambiguous_names: index.ambiguous_names.clone(),
        counts: MentionCounts::default(),
        config: MentionsConfigView {
            addresses: config.addresses.clone(),
            terms: config.terms.clone(),
            names: config.name_fields().map(str::to_string).collect(),
        },
        graph_findings: crate::impact::dropped_declarations(corpus, &parsed),
        refused: None,
        unused_notlinks: Vec::new(),
        notlinks_problems: crate::notlinks::corpus_problems(corpus),
    };
    let mut narrow: Vec<Address> = Vec::new();
    for t in req.targets {
        match crate::impact::resolve(corpus, &parsed, t) {
            Ok(nodes) => narrow.extend(nodes.first().map(|n| parsed.graph.address(*n).clone())),
            Err(mut e) => {
                e.fix = e.fix.replace("run impact again", "run mentions again");
                result.refused = Some(e);
                break;
            }
        }
    }
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    let complete = corpus.input_errors.is_empty()
        && parsed.documents.iter().all(|d| d.complete)
        && result.graph_findings == 0;
    if result.refused.is_some() {
        return MentionsRun {
            result,
            complete,
            errors,
        };
    }
    let touched: Option<BTreeSet<&RelPath>> = req.touched.then(|| {
        crate::completion::untouched_files(corpus, &parsed)
            .into_iter()
            .filter(|(_, untouched)| !untouched)
            .map(|(p, _)| p)
            .collect()
    });
    // Whether item `item` of document `di` (a mention's source, or the item at a marker) is in
    // the scope.
    let in_scope = |di: usize, item: &Address| {
        let doc = &parsed.documents[di];
        touched.as_ref().is_none_or(|t| t.contains(&doc.path))
            && (narrow.is_empty() || narrow.iter().any(|n| within(doc, item, n)))
    };
    let everything = index.everything();
    // 006 FR-023: the records that dismiss no current mention (whole corpus), narrowed below.
    let unused_notlinks = if req.all {
        crate::notlinks::unused(corpus, &dismissed(&everything))
    } else {
        Vec::new()
    };
    for (m, di) in everything.mentions {
        if !in_scope(di, &m.source) {
            continue;
        }
        match m.status {
            MentionStatus::Unlinked => result.counts.unlinked += 1,
            MentionStatus::Linked => result.counts.linked += 1,
            MentionStatus::Marked => result.counts.marked += 1,
            MentionStatus::Dismissed => result.counts.dismissed += 1,
        }
        if req.all || m.status == MentionStatus::Unlinked {
            result.entries.push(m);
        }
    }
    if req.all {
        let by_path: BTreeMap<&RelPath, usize> = parsed
            .documents
            .iter()
            .enumerate()
            .map(|(i, d)| (&d.path, i))
            .collect();
        for (u, at) in everything.unused {
            crate::work::lookup(by_path.len());
            let Some(&di) = by_path.get(&u.path) else {
                continue;
            };
            let doc = &parsed.documents[di];
            let Some(item) = index.item_at(doc, innermost(doc, at)) else {
                continue;
            };
            if in_scope(di, &item) {
                result.unused_markers.push(u);
            }
        }
        let narrowed = touched.is_some() || !narrow.is_empty();
        for u in unused_notlinks {
            // With narrowing: only records whose mentioning item is a current item in scope.
            let keep = !narrowed
                || Address::parse(&u.from)
                    .is_some_and(|from| index.doc_of(&from).is_some_and(|di| in_scope(di, &from)));
            if keep {
                result.unused_notlinks.push(u);
            }
        }
    }
    MentionsRun {
        result,
        complete,
        errors,
    }
}

/// FR-011 (impact): the unlinked mentions, in other documents, of exactly the addresses in
/// `targets` (the queried items and every listed dependent), sorted.
pub fn unlinked_of(corpus: &Corpus, parsed: &Parsed, targets: &BTreeSet<Address>) -> Vec<Mention> {
    if targets.is_empty() {
        return Vec::new();
    }
    let index = MentionIndex::new(corpus, parsed);
    let hits = index.inbound_hits(targets);
    index.unlinked(hits)
}

/// FR-011 (requirements): the unlinked mentions in the text of `item` (a file: the whole file;
/// a section: the section and its subsections), sorted.
pub fn unlinked_in(corpus: &Corpus, parsed: &Parsed, item: &Address) -> Vec<Mention> {
    let index = MentionIndex::new(corpus, parsed);
    let Some(di) = index.doc_of(item) else {
        return Vec::new();
    };
    let doc = &parsed.documents[di];
    let hits: Vec<Hit> = index
        .scan_doc_hits(di)
        .into_iter()
        .filter(|h| within(doc, &h.source, item))
        .collect();
    index.unlinked(hits)
}

/// The post-edit hook's mention block (FR-010; contracts/cli.md): (a) the unlinked mentions in
/// the edited file `path`, (b) the unlinked mentions, in other documents, of `items` (the
/// innermost changed items of the edited file). Each sorted; (b) without the entries of (a).
pub fn post_edit(
    corpus: &Corpus,
    parsed: &Parsed,
    path: &RelPath,
    items: &BTreeSet<Address>,
) -> (Vec<Mention>, Vec<Mention>) {
    let index = MentionIndex::new(corpus, parsed);
    let outbound = match parsed.documents.iter().position(|d| &d.path == path) {
        Some(di) => index.unlinked(index.scan_doc_hits(di)),
        None => Vec::new(),
    };
    let mut inbound = if items.is_empty() {
        Vec::new()
    } else {
        index.unlinked(index.inbound_hits(items))
    };
    inbound.retain(|m| !outbound.contains(m));
    (outbound, inbound)
}

/// FR-012: the number of unlinked mentions in touched files and in the whole corpus.
pub fn unlinked_counts(corpus: &Corpus, parsed: &Parsed) -> (usize, usize) {
    let index = MentionIndex::new(corpus, parsed);
    let untouched = crate::completion::untouched_files(corpus, parsed);
    let mut touched = 0;
    let mut total = 0;
    for (m, _) in index.everything().mentions {
        if m.status != MentionStatus::Unlinked {
            continue;
        }
        total += 1;
        crate::work::lookup(untouched.len());
        if !untouched.get(&m.path).copied().unwrap_or(false) {
            touched += 1;
        }
    }
    (touched, total)
}

/// Research R5 check (T033): the occurrences (any status) whose target is in `targets`, found
/// with the prefilter, as (path, line, column, target), sorted. Equal to the full scan
/// ([`all`]) restricted to the targets.
pub fn inbound_positions(
    corpus: &Corpus,
    parsed: &Parsed,
    targets: &BTreeSet<Address>,
) -> Vec<(RelPath, u32, u32, Address)> {
    let index = MentionIndex::new(corpus, parsed);
    let mut v: Vec<_> = index
        .inbound_hits(targets)
        .into_iter()
        .map(|h| {
            (
                parsed.documents[h.doc].path.clone(),
                h.line,
                h.column,
                h.target,
            )
        })
        .collect();
    v.sort();
    v
}

/// The innermost items of `changed` (a set closed under containers, impact FR-015): the
/// addresses that contain no other address of the set (the post-edit hook's "changed items").
pub fn innermost_items(parsed: &Parsed, changed: &[Address]) -> BTreeSet<Address> {
    let docs: BTreeMap<&str, &Document> = parsed
        .documents
        .iter()
        .filter_map(|d| Some((d.id.as_ref()?.as_str(), d)))
        .collect();
    let mut outer: BTreeSet<Address> = BTreeSet::new();
    for a in changed {
        crate::work::step(1);
        let Some(anchor) = a.anchor() else { continue };
        outer.insert(Address::parse(a.doc_id()).expect("the ID part of an address"));
        crate::work::lookup(docs.len());
        if let Some(doc) = docs.get(a.doc_id()) {
            for up in doc.ancestors.get(anchor).into_iter().flatten() {
                outer.extend(Address::parse(&format!("{}#{up}", a.doc_id())));
            }
        }
    }
    changed
        .iter()
        .filter(|a| !outer.contains(*a))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::Corpus;
    use crate::model::RelPath;

    fn generated(n: usize) -> Corpus {
        let g = plumb_fixtures::with_mentions(1, n);
        let mut c = Corpus::new(crate::schema::parse_schema(&g.schema).unwrap());
        for (p, content) in &g.files {
            c.insert_file(RelPath::new(p).unwrap(), content);
        }
        c
    }

    /// 006 FR-027: case-`ignore` names fold each character on its own and read a whitespace
    /// run as one space.
    #[test]
    fn folded_names() {
        use super::{fold_name, match_folded};
        assert_eq!(
            fold_name("  Data   PROTECTION\tOfficer "),
            "data protection officer"
        );
        assert_eq!(
            match_folded("DATA\n  Protection x", "data protection"),
            Some(17)
        );
        assert_eq!(match_folded("Data-protection", "data protection"), None);
        assert_eq!(match_folded("GLOSSARY.", "glossary"), Some(8));
        assert_eq!(match_folded("Glossar", "glossary"), None);
        // `İ` lowercases to two characters (`i` and a combining dot).
        assert_eq!(match_folded("İx", &fold_name("İx")), Some(3));
        assert_eq!(match_folded("Ix", &fold_name("İx")), None);
    }

    /// The full scan with statuses, the inbound scan and the unlinked counts are linear: 4× the
    /// files cost less than 6× the counted work (scanned blocks and characters, candidates,
    /// lookups, reference checks). Checked to fail when the linked rule scans every edge per
    /// mention instead of the source chain's own references (quadratic: 5.3M → 67M).
    #[test]
    fn mention_work_is_linear() {
        let measure = |n: usize| {
            let c = generated(n);
            let parsed = c.parse();
            crate::work::take();
            let (all, _) = super::all(&c, &parsed);
            let full = crate::work::take();
            let first = parsed.documents.iter().find(|d| d.id.is_some()).unwrap();
            let targets = BTreeSet::from([first.file_address().unwrap()]);
            let _ = super::unlinked_of(&c, &parsed, &targets);
            let inbound = crate::work::take();
            let _ = super::unlinked_counts(&c, &parsed);
            let counts = crate::work::take();
            assert!(all.len() > n / 4, "{} mentions", all.len());
            (full, inbound, counts)
        };
        let (small, large) = (measure(500), measure(2000));
        for (s, l, what) in [
            (small.0, large.0, "full scan"),
            (small.1, large.1, "inbound scan"),
            (small.2, large.2, "counts"),
        ] {
            assert!(s > 0 && l < s * 6, "{what}: {s} → {l}");
        }
    }
}
