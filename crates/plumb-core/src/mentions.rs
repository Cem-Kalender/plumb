//! 003 mentions: text that names an item without a declared reference (FR-001–FR-013;
//! research R2, R3, R5).
//!
//! Advisory only (plan.md Constitution Check, Principle V): nothing in parsing, validation, the
//! graph, impact entries, requirements entries, staleness or completion calls this module,
//! except validation's opt-in `citation.undefined` findings for numberings with `undefined =
//! "finding"` (006 FR-034, [`strict_undefined`], which never reads `plumb.notlinks`). It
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
//!   `(A)`) is its own boundary at that end; 008 US4: with `{ headings = true }` anchored
//!   sections carry their heading titles too, resolved with the mentioning document's own
//!   sections first (`value_sets`);
//! - **term**: at a word start (words are maximal runs of Unicode letters and digits), a term
//!   declared in exactly one file, compared under 001's normalization (lowercase, whitespace runs
//!   as one space), ending at a word boundary; only when `[mentions].terms` is set.
//!
//! - **path** (006 FR-010–FR-013, 008 US1): an inline code span holding only a path, or a link
//!   or image destination, whose ranked readings name a corpus file with a usable ID
//!   ([`crate::path_resolution`]: the file's directory, every declared path root containing it,
//!   the corpus root; percent-decoded). An occurrence marker in the path's block may select a
//!   farther candidate; a self tie is listed in `ambiguous_paths`, never a mention. Code spans
//!   and destinations are not part of the scanned text, so path mentions never overlap the
//!   others. 008 US4: with `code_spans = true`, a code span that does not resolve as a path is
//!   also matched as a whole (`MentionIndex::span_match`) and, when so matched, is never an
//!   unresolved path.
//!
//! - **key** (006 FR-030–FR-033): a citation of a numbering's key (`numbering::Matcher`, with
//!   its unanchored prefilter) that resolves to exactly one definition: the register's own
//!   definition in a register (consumed, not reported), else the definitions in the registers
//!   of the numberings whose scope contains the mentioning file. Several definitions: an
//!   ambiguous key (consumed, listed in `ambiguous_keys`); none: an undefined citation
//!   (consumed, listed in `undefined`, never a mention).
//!
//! Candidates at the same start are ranked by length, then address > key > name > term; the winner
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
use crate::numbering::{CompiledNumbering, KeyIndex, fold_key};
use crate::parse::Document;
use crate::parse::frontmatter::YamlNode;
use crate::parse::lines::LineIndex;
use crate::parse::markdown::{MentionMarker, MentionScope};
use crate::schema::{AmbiguousRule, CaseRule, RefClass, UndefinedRule};
use crate::scope::{CompiledScope, ScopeMembership};
use crate::validate::terms::normalize_term;
use crate::{Corpus, InputError, Parsed};

/// data-model.md `Mention.kind`. The order is the tie-break order at equal start and length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum MentionKind {
    Address,
    /// 006 FR-033: a citation of a key defined in a register (its definition's innermost
    /// addressable item is the mentioned item).
    Key,
    Name,
    Term,
    // 006 FR-010: a path in an inline code span or a link or image destination.
    Path,
}

impl MentionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MentionKind::Address => "address",
            MentionKind::Key => "key",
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
    /// The suggested reference type: `[mentions].addresses` for address, key, name and path
    /// mentions, `[mentions].terms` for term mentions; `null` when not configured.
    pub ref_type: Option<String>,
    /// Resolution 1: the `plumb link` command that declares the reference (with the suggested
    /// type, or a placeholder naming the hard and soft reference types), shell-quoted. 012
    /// FR-045: omitted for a mention in a generated file (`link` refuses a write there).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_command: Option<String>,
    /// Resolution 2: the mention marker stating that the mention is not a reference. 012
    /// FR-045: omitted for a mention in a generated file (a marker there is the finding
    /// `generated.marker`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<String>,
    /// 006 resolution 3: the `plumb notlink` command that records that the text is not a link
    /// (with a placeholder for the reason), shell-quoted.
    pub notlink_command: String,
    /// 012 FR-030 (advisory): on a path mention the ranking resolved without a selecting
    /// marker, every other file its readings name (the mentioning file included), sorted by
    /// `path`; a mention marker in the same block naming one selects it. Omitted when empty:
    /// always for other kinds, marker-selected and self mentions. Never read by a status, a
    /// count, a finding, `--apply` or `lock`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_candidates: Vec<OtherCandidate>,
    /// 012 FR-045: `true` when the mentioning item is in a generated file (`[corpus]
    /// generated`): plumb never writes there (`link` and `--apply` refuse), so record it as not
    /// a link or declare the reference in the file's source. Omitted when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub generated: bool,
}

/// 012 data-model.md `Mention.other_candidates` (FR-030): another file the readings of a
/// mention's written path name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct OtherCandidate {
    /// The file's corpus path.
    pub path: RelPath,
    /// The item the path would name in it (006 FR-013's fragment rule): the file, or its
    /// section.
    pub address: Address,
}

/// 012 data-model.md `UnusedMarker.paths` (FR-033): a path occurrence of a `not-a-candidate`
/// marker's block.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct MarkerPath {
    /// The path as written (a link destination without its `#fragment`).
    pub text: String,
    /// The corpus paths of its candidates (the files its readings name), sorted; empty for an
    /// unresolved path.
    pub candidates: Vec<RelPath>,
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
    /// 012 FR-033: an inline marker in a block with a path occurrence that covers no mention
    /// and names a file that is no candidate and no suffix match of any path of the block.
    /// Listed in every listing mode.
    NotACandidate,
}

impl UnusedReason {
    pub fn as_str(self) -> &'static str {
        match self {
            UnusedReason::UnknownTarget => "unknown-target",
            UnusedReason::AmbiguousTarget => "ambiguous-target",
            UnusedReason::CoversNothing => "covers-nothing",
            UnusedReason::Redundant => "redundant",
            UnusedReason::NotACandidate => "not-a-candidate",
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
    /// 012 FR-033: for a `not-a-candidate` marker, each path occurrence of its block; omitted
    /// when empty (every other reason).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<MarkerPath>,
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
    /// 008 FR-031: the heading source's entry (`field` `#heading`): the sections whose
    /// heading title it is, sorted; omitted when empty (field sources' entries).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<Address>,
    /// 008: the other items of the candidate set, carried through other sources (sections for
    /// a field entry, documents for the heading entry), for the text output; not in JSON.
    #[serde(skip)]
    #[cfg_attr(feature = "json-schema", schemars(skip))]
    pub others: Vec<Address>,
    /// How many name sources carry `others` (text output wording); not in JSON.
    #[serde(skip)]
    #[cfg_attr(feature = "json-schema", schemars(skip))]
    pub other_sources: usize,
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
    /// 006 FR-036: open undefined citations.
    pub undefined: usize,
    /// 006 FR-035: undefined citations of advisory numberings with a not-a-link record.
    pub undefined_dismissed: usize,
    /// 008 FR-005: ambiguous paths (omitted when zero).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ambiguous_paths: usize,
    /// 008 FR-012: open unresolved paths (omitted when zero).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unresolved_paths: usize,
    /// 008 FR-013: unresolved paths with a not-a-link record (omitted when zero).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unresolved_dismissed: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// 008 data-model.md `PathCandidate`: one file an ambiguous path names.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct PathCandidate {
    /// The candidate's corpus path.
    pub path: RelPath,
    /// The item the path names in it: the file, or its section for a destination whose
    /// fragment is one of its anchors.
    pub address: Address,
    /// The `plumb link` command declaring the reference to it, shell-quoted; `null` for the
    /// mentioning file itself.
    pub link_command: Option<String>,
}

/// 008 data-model.md `AmbiguousPath` (FR-004, FR-005): a path whose nearest-ranked file is the
/// mentioning file while a farther reading names another candidate (a self tie). Never a
/// mention; sorted by (`path`, `line`, `column`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AmbiguousPath {
    /// File of the occurrence.
    pub path: RelPath,
    pub line: u32,
    /// 1-based column, in Unicode scalar values.
    pub column: u32,
    /// The mentioning item.
    pub source: Address,
    /// The path as written (a link destination without its `#fragment`).
    pub text: String,
    /// Every candidate, sorted by path.
    pub candidates: Vec<PathCandidate>,
}

/// 008 data-model.md `UnresolvedPath` (FR-011, FR-012; contracts/cli.md "US2: unresolved
/// paths"): a path that names no corpus file under any reading while every reading lies in the
/// corpus domain. Never a mention; sorted by (`path`, `line`, `column`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct UnresolvedPath {
    /// File of the occurrence.
    pub path: RelPath,
    pub line: u32,
    /// 1-based column, in Unicode scalar values.
    pub column: u32,
    /// The mentioning item.
    pub source: Address,
    /// The path as written (a link destination without its `#fragment`); the not-a-link
    /// record's `text` (its `to` is `path:`).
    pub text: String,
    /// `dismissed` when a not-a-link record applies (advisory only, FR-013).
    pub status: CitationStatus,
    /// Advisory: the one corpus file (other than the mentioning file) whose trailing path
    /// components are the decoded written path's, normalised as a reading is (011 FR-010);
    /// otherwise the closest corpus path to the decoded path as written (`hints::closest`, which
    /// may be the mentioning file), or `null`. Under `unresolved_paths = "finding"` it is the
    /// `path.unresolved` finding's `suggestion` (011 FR-011).
    pub hint: Option<String>,
    /// Advisory (011 FR-010): when 2 or 3 corpus files other than the mentioning file end with
    /// the written path's components, those files, sorted by path, in addition to `hint`;
    /// omitted otherwise. Never in a finding.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matches: Vec<String>,
    /// The `plumb notlink` command that records the path as intentional, with a placeholder for
    /// the reason; `null` under `unresolved_paths = "finding"` (FR-014).
    pub notlink_command: Option<String>,
}

/// 011 FR-010 (spec Clarifications): the most suffix matches listed as `matches`; with more,
/// no list.
const MAX_MATCHES: usize = 3;

/// 006 data-model.md `UndefinedCitation.status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum CitationStatus {
    Open,
    /// A not-a-link record (`to = <numbering>:<key>`) applies (advisory numberings only).
    Dismissed,
}

/// 006 data-model.md `UndefinedCitation` (FR-034; contracts/cli.md): a citation of a key that
/// no register of its numbering defines for the citing file. Sorted by (`path`, `line`,
/// `column`, `numbering`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct UndefinedCitation {
    pub path: RelPath,
    pub line: u32,
    /// 1-based column, in Unicode scalar values.
    pub column: u32,
    /// The mentioning item: the innermost anchored section containing the citation, or the
    /// file.
    pub source: Address,
    pub numbering: String,
    /// The cited key as written (the not-a-link record's `to` is `<numbering>:<key>`).
    pub key: String,
    /// The matched text as written.
    pub text: String,
    pub status: CitationStatus,
    /// Up to two defined keys of the numbering immediately before K and up to two immediately
    /// after it, in (length, byte) order of the keys under the numbering's case rule; each as
    /// written at its first definition.
    pub hint: Vec<String>,
    /// The `plumb notlink` command that records the citation as intentional (a reserved
    /// number), with a placeholder for the reason; `null` for a numbering with `undefined =
    /// "finding"`, whose undefined citations cannot be dismissed (FR-035).
    pub notlink_command: Option<String>,
}

/// 006 data-model.md `AmbiguousKey`: a key defined in several registers whose numberings have
/// the citing file in scope (never a mention). Listed once per (numbering, key, candidate
/// set), sorted.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AmbiguousKey {
    /// The first numbering (name order) with one of the definitions.
    pub numbering: String,
    /// The key as written at its first definition.
    pub key: String,
    /// The innermost addressable items containing the definitions, sorted.
    pub definitions: Vec<Address>,
}

/// data-model.md `MentionsResult.config`: the `[mentions]` table in force.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct MentionsConfigView {
    pub addresses: Option<String>,
    pub terms: Option<String>,
    pub names: Vec<String>,
    /// 011 FR-024: `[mentions] quiet_terms` as written; omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quiet_terms: Vec<String>,
    /// 012 FR-012: `[mentions] quiet_names` as written; omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quiet_names: Vec<String>,
}

/// 012 data-model.md `CommonName` (FR-011): a name (a field value or a section title) with an
/// open name mention in D of the N scanned documents, D² > N, counted per (mentioned item,
/// carried value, name source). Every count is corpus-wide, in every mode.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct CommonName {
    /// The value as carried (a folded value: its smallest spelling as written).
    pub name: String,
    /// The field name, or `#heading` for a section title.
    pub field: String,
    /// The mentioned item.
    pub names: Address,
    /// D: the documents with a usable ID holding an `unlinked` name mention of it.
    pub documents: usize,
    /// N: the scanned documents (documents with a usable ID).
    pub scanned: usize,
    /// The `unlinked` name mentions of it.
    pub mentions: usize,
}

/// 011 data-model.md `CommonTerm` (FR-020, FR-021): a declared term with an open mention in D of
/// the N scanned documents, D² > N. Every count is corpus-wide, in every mode.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct CommonTerm {
    /// The term's declared spelling: the spelling of its first declaration in (path, line)
    /// order (`validate::terms::declared_spellings`).
    pub term: String,
    /// The ID of the document declaring the term.
    pub defined_in: String,
    /// D: the documents with a usable ID holding an `unlinked` mention of the term.
    pub documents: usize,
    /// N: the scanned documents (documents with a usable ID).
    pub scanned: usize,
    /// M: the `unlinked` mentions of the term.
    pub mentions: usize,
}

/// 012 data-model.md `LocalKey` (spec FR-023): a key that a document which is a register of no
/// numbering writes in a defining shape, its own label (FR-020), with the occurrences of it in
/// that document that are therefore no citation (FR-021).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct LocalKey {
    /// The document's file.
    pub path: RelPath,
    /// The document's ID.
    pub document: String,
    /// The key as written at its first defining block.
    pub key: String,
    /// That block's line.
    pub line: u32,
    /// The numberings applying at the document whose key this is (names, sorted).
    pub numberings: Vec<String>,
    /// The occurrences of the key in the document that are no citation, the defining ones
    /// included (an occurrence in a region a matching numbering binds is a citation, FR-022).
    pub occurrences: usize,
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
    /// 006 FR-036: the open undefined citations in the scope (with `all`: the dismissed ones
    /// too), sorted.
    pub undefined: Vec<UndefinedCitation>,
    /// 006 FR-033: keys defined in several registers in scope of the citing file (never
    /// matched), sorted.
    pub ambiguous_keys: Vec<AmbiguousKey>,
    /// 008 FR-005: the ambiguous paths in the scope (every listing mode), sorted; omitted when
    /// empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ambiguous_paths: Vec<AmbiguousPath>,
    /// 008 FR-012: the open unresolved paths in the scope (with `all`: the dismissed ones too),
    /// sorted; omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved_paths: Vec<UnresolvedPath>,
    /// 011 FR-020, FR-021, FR-023: the common terms, sorted by (`documents` descending, `term`);
    /// in a narrowed or `--touched` run only those with an `unlinked` mention in the scope;
    /// omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub common_terms: Vec<CommonTerm>,
    /// 012 FR-011: the common names, sorted by (`documents` descending, `name`, `names`); in a
    /// narrowed or `--touched` run only those with an `unlinked` mention in the scope; omitted
    /// when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub common_names: Vec<CommonName>,
    /// 012 FR-023: the local labels that change a result, sorted by (`path`, `line`, `key`);
    /// narrowed by document (every listing mode); omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub local_keys: Vec<LocalKey>,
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
    /// 008 FR-003: the inline markers of the block (indices into its `inline_markers`) that
    /// selected this path's candidate; they count as used whatever the status.
    selectors: Vec<usize>,
    /// 012 FR-030: the other candidates of a path mention resolved without a selecting marker.
    other_candidates: Vec<OtherCandidate>,
}

/// 006 FR-034: an undefined citation found by the scanner, before its status is decided.
#[derive(Clone, Debug)]
struct UHit {
    doc: usize,
    line: u32,
    column: u32,
    source: Address,
    /// Index into `MentionIndex::numberings`.
    numbering: usize,
    text: String,
}

/// What the scanner finds in documents: occurrences, undefined citations and ambiguous keys.
#[derive(Clone, Debug, Default)]
pub(crate) struct Scan {
    hits: Vec<Hit>,
    undefined: Vec<UHit>,
    ambiguous: Vec<AmbiguousKey>,
    /// 008 FR-004: the ambiguous paths (self ties).
    ambiguous_paths: Vec<AmbiguousPath>,
    /// 008 FR-011: the unresolved paths, before their status and hint are decided.
    unresolved: Vec<PathHit>,
    /// 008 FR-003: inline markers (block, index in its `inline_markers`) that selected the
    /// mentioning file itself (a self mention, not a hit): they count as used.
    self_selected: Vec<(usize, usize)>,
    /// 008 FR-025: the occurrences of ambiguous keys with a candidate of a numbering with
    /// `ambiguous = "finding"`.
    strict_ambiguous: Vec<StrictAmbiguous>,
    /// 012 FR-021: the occurrences of local labels (consumed, no citation).
    shadowed: Vec<Shadowed>,
    /// 012 FR-033 (research R7): per text block holding inline mention markers, its path
    /// occurrences.
    block_paths: BTreeMap<usize, Vec<BlockPath>>,
}

/// 012 FR-033: a path occurrence of a block with inline markers: its text, its candidates
/// (document indices, ranked) and every file a marker there could select (candidates and
/// suffix matches).
#[derive(Clone, Debug)]
struct BlockPath {
    text: String,
    candidates: Vec<usize>,
    files: BTreeSet<usize>,
}

/// 012 FR-021 (research R5): an occurrence of a local label: the numberings whose label it is
/// (indices into `MentionIndex::numberings`) and the key as written there.
#[derive(Clone, Debug)]
struct Shadowed {
    numberings: Vec<usize>,
    text: String,
}

/// The parts of a document's scan ([`MentionIndex::scan_document`]). The parts are independent:
/// each appends to its own lists of [`Scan`] (paths: `hits` of kind `Path`, `ambiguous_paths`,
/// `unresolved`, `self_selected`; text: every other occurrence, undefined citation and
/// ambiguous key, from the text blocks and, with `code_spans`, from code spans matched as a
/// whole), so a part's findings never depend on whether the other part ran.
#[derive(Clone, Copy, Debug)]
struct Parts {
    /// Addresses, keys, names and terms in the text blocks (and whole code spans).
    text: bool,
    /// Path mentions, ambiguous and unresolved paths (008 US1, US2).
    paths: bool,
}

impl Parts {
    const ALL: Parts = Parts {
        text: true,
        paths: true,
    };
}

/// 008 FR-011: an unresolved path found by the scanner.
#[derive(Clone, Debug)]
struct PathHit {
    doc: usize,
    line: u32,
    column: u32,
    source: Address,
    /// The path as written.
    text: String,
}

/// 008 FR-025 (contracts/schema-toml.md `citation.ambiguous`): an ambiguous key occurrence
/// with a candidate of a numbering with `ambiguous = "finding"`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StrictAmbiguous {
    pub path: RelPath,
    pub line: u32,
    pub column: u32,
    /// The key as written.
    pub text: String,
    /// The innermost addressable items containing the definitions, sorted.
    pub definitions: Vec<Address>,
}

/// 006 FR-033: what a key candidate resolves to.
#[derive(Clone, Debug)]
enum Cited {
    /// A defined key (or the register's own definition: the scan consumes it unreported).
    Item(Address),
    /// Undefined in each of these numberings (indices into `MentionIndex::numberings`).
    Undefined(Vec<usize>),
    /// The key, and (008 FR-025) whether a numbering with `ambiguous = "finding"` has one of
    /// the definitions.
    Ambiguous(AmbiguousKey, bool),
    /// Defined only in documents without a usable ID (no item to name), or (011 FR-024) a quiet
    /// term: consumed, reported nowhere.
    Nothing,
    /// 012 FR-021: an occurrence of a local label of these numberings (indices into
    /// `MentionIndex::numberings`): consumed, no citation; counted in `local_keys`.
    Local(Vec<usize>),
}

/// The winning candidate at a position: (end, kind, what it names).
type Best = (usize, MentionKind, Cited);

/// 006 FR-027/FR-028 with 008 FR-031: an item carrying a name value through a name source:
/// (document index, name source index, section index). The section is `Some` for a heading
/// title (008 US4: the name source index is then `names.len()`), `None` for a document.
type Carrier = (usize, usize, Option<usize>);

/// 006 FR-027/FR-028: a name value (as written, or folded for case `ignore`) and the items
/// carrying it, each with the name source it is carried through.
#[derive(Clone, Debug)]
struct NameCand<'a> {
    value: std::borrow::Cow<'a, str>,
    /// Sorted.
    carriers: Vec<Carrier>,
    /// An exact spelling (its resolution covers the folded value's carriers too).
    exact: bool,
    /// 008 FR-031: for a value a section carries, its resolution per mentioning document,
    /// computed once ([`value_sets`]); `None`: 0.1.4's resolution.
    res: Option<Box<NameRes>>,
    /// 012 FR-012: the value equals a `[mentions] quiet_names` entry under its source's case
    /// rule: it competes as a name match, consumes its text and is reported nowhere.
    quiet: bool,
    /// For a folded value (case `ignore`): its smallest spelling as written (the carried value
    /// `common_names` shows, 012 FR-011); `None` for an exact spelling (the value itself).
    shown: Option<Box<str>>,
}

impl NameCand<'_> {
    /// The carried value as written (012 FR-011, FR-012).
    fn shown(&self) -> &str {
        self.shown.as_deref().unwrap_or(&self.value)
    }

    /// Whether an occurrence of this value can name an item of one of `docs` in another
    /// document ([`MentionIndex::inbound_hits`]' prefilter). Without section carriers: when one
    /// of `docs` carries it (0.1.4). With them (008 FR-031) the occurrence names what
    /// [`NameRes::get`] gives: a mentioning document whose own sections carry the value gets
    /// one of those sections (its own document: never reported, FR-004), any other the single
    /// item of its group's set; so only a group whose single item lies in `docs` counts. A
    /// value carried by many documents (a common heading title) resolves for no group and is
    /// no needle.
    fn may_name(&self, docs: &BTreeSet<usize>) -> bool {
        match &self.res {
            Some(res) => res.base.iter().flatten().any(|(d, _)| docs.contains(d)),
            None => self.carriers.iter().any(|(d, _, _)| docs.contains(d)),
        }
    }
}

/// 006 FR-027 (case `ignore`): 001's term normalization of a name value: each character
/// lowercased on its own (Unicode default lowercase, `ς` read as `σ`: [`final_sigma`]),
/// whitespace runs as one space, trimmed.
fn fold_name(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for (i, w) in v.split_whitespace().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.extend(w.chars().flat_map(char::to_lowercase).map(final_sigma));
    }
    out
}

/// `ς` read as `σ`: 001's normalization (`str::to_lowercase`) writes a sigma as `ς` or `σ` by
/// its position in the word, so folded values and text compare both as `σ` (a name ending in
/// `ς` matches its capitalized `Σ` form).
fn final_sigma(c: char) -> char {
    if c == 'ς' { 'σ' } else { c }
}

/// The byte length of the text at the start of `rest` that folds ([`fold_name`]) to the
/// folded `value`: each character lowercased, a space of `value` matching a whitespace run.
fn match_folded(rest: &str, value: &str) -> Option<usize> {
    let mut chars = rest.char_indices().peekable();
    // The lowercase characters of the current text character not yet compared (no allocation:
    // this runs for every candidate at every word start).
    let mut buf = 'x'.to_lowercase();
    buf.next();
    let mut end = 0;
    for vc in value.chars() {
        crate::work::step(1);
        if vc == ' ' {
            if buf.len() != 0 {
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
        if buf.len() == 0 {
            let (i, c) = chars.next()?;
            if c.is_whitespace() {
                return None;
            }
            buf = c.to_lowercase();
            end = i + c.len_utf8();
        }
        if buf.next().map(final_sigma)? != vc {
            return None;
        }
    }
    (buf.len() == 0).then_some(end)
}

/// The folded token at the start of `rest`, at most `max` bytes, appended to `out`: the longest
/// run of token characters ([`is_token_char`], ASCII) the text's characters lowercase to (as
/// [`match_folded`] reads them), so `K` (Kelvin sign) reads as `k` and `İ` as `i`. Every folded
/// value starting with a token character that matches at `rest` has its leading token as a
/// prefix of this run: the run is the text's lowercased characters up to the first one that is
/// not a token character, and the value's leading token is compared to exactly those.
fn folded_token(rest: &str, max: usize, out: &mut String) {
    for c in rest.chars() {
        for l in c.to_lowercase() {
            if out.len() == max || !is_token_char(l) {
                return;
            }
            out.push(l);
        }
    }
}

/// An unambiguous document: its index in `Parsed.documents` and its unambiguous anchors.
struct IdEntry<'a> {
    doc: usize,
    anchors: BTreeSet<&'a str>,
    /// 006 US6: the keys of the document's entry nodes.
    entries: BTreeSet<&'a str>,
}

/// 012 FR-001 (research R1; data-model.md "Record coverage"): one mention record of
/// `plumb.notlinks`, its `from` and `to` as written and parsed.
#[derive(Clone, Debug)]
struct Record {
    key: crate::notlinks::OwnedKey,
    /// `from` parsed (`None`: not an address, so the record applies to nothing).
    from: Option<Address>,
    /// `to` parsed when it is an address; `None` for `<numbering>:<key>` and `path:` (compared
    /// as written) and for a `to` that is no address.
    to: Option<Address>,
}

/// The target of an occurrence a record may apply to: a node (a mention's mentioned item), or
/// the literal `to` of an undefined citation (`<numbering>:<key>`) or an unresolved path
/// (`path:`).
#[derive(Clone, Copy, Debug)]
enum RecordTarget<'t> {
    Node(&'t Address),
    Literal(&'t str),
}

impl Record {
    fn new(key: crate::notlinks::OwnedKey) -> Record {
        Record {
            from: Address::parse(&key.0),
            to: Address::parse(&key.1),
            key,
        }
    }
}

/// 012 FR-001 (research R1): the mention records of `plumb.notlinks` by text (replaces 006's
/// exact-key set). A record `(from, to, text)` applies to an occurrence `(source, target,
/// text')` when `text == text'`, `from` contains `source` (`from == source` or `from` is one
/// of `Document::containers(source)`), and `to` contains `target` (an address) or equals it
/// (`<numbering>:<key>`, `path:`).
#[derive(Clone, Debug, Default)]
struct RecordIndex {
    by_text: BTreeMap<String, Vec<Record>>,
}

impl RecordIndex {
    /// The valid mention records of the corpus (conflicting records included: the key still
    /// dismisses); empty when the file is absent or not loaded.
    fn new(corpus: &Corpus) -> RecordIndex {
        let mut by_text: BTreeMap<String, Vec<Record>> = BTreeMap::new();
        for key in crate::notlinks::keys(corpus) {
            by_text
                .entry(key.2.clone())
                .or_default()
                .push(Record::new(key));
        }
        RecordIndex { by_text }
    }

    fn is_empty(&self) -> bool {
        self.by_text.is_empty()
    }
}

/// The per-run lookup tables (research R2): addresses, names and terms.
pub struct MentionIndex<'a> {
    corpus: &'a Corpus,
    parsed: &'a Parsed,
    ids: BTreeMap<&'a str, IdEntry<'a>>,
    /// 006 research R5 `PathIndex`: corpus path → document index, for documents with a usable,
    /// unambiguous ID.
    paths: BTreeMap<&'a str, usize>,
    /// 007 data-model.md `MentionIndex.path_roots`: the `dir`s of `[mentions] path_roots`,
    /// sorted by descending length (step 2 of [`resolve_path`]).
    path_roots: Vec<String>,
    /// Names that start with a token character, by their first token, longest name first
    /// (case `exact`).
    names: BTreeMap<std::borrow::Cow<'a, str>, Vec<NameCand<'a>>>,
    /// Names that start with another character, by that character, longest first.
    punct_names: BTreeMap<char, Vec<NameCand<'a>>>,
    /// 006 FR-027: case-`ignore` names, folded ([`fold_name`]), by their folded first
    /// character, longest first. Looked up with the first character of the text's character
    /// lowercased, so `İ` (two characters lowercased) and `K` (Kelvin sign) find their names.
    folded_first: BTreeMap<char, Vec<NameCand<'a>>>,
    /// Per [`Self::folded_first`] bucket, the positions (ascending) of its values that start with
    /// a character that is not a token character; buckets without one are absent. The name
    /// boundary rule (docs/mentions.md "Kind" table: a boundary is needed at each end of a value
    /// whose character there is a letter, digit, `-` or `_`; 003 FR-001, 006 FR-027) means a
    /// value starting with a token character never matches right after a token character, so
    /// there only these values are tried. The same rule already holds for the exact names:
    /// [`Self::names`] are looked up only at token starts, [`Self::punct_names`] anywhere.
    folded_inner: BTreeMap<char, Vec<usize>>,
    /// The bucket's other values (starting with a token character), by their leading token
    /// ([`leading_token`] of the folded value): bucket positions (ascending) in
    /// `folded_first[<the token's first character>]`. Such a value can only match where the
    /// lowercased text starts with its leading token, so at a position the tried values are
    /// those whose leading token is a prefix of the text's folded token there
    /// ([`folded_token`]): one lookup per prefix length instead of the whole bucket.
    folded_tokens: BTreeMap<String, Vec<usize>>,
    /// The longest key of [`Self::folded_tokens`], in bytes (ASCII).
    folded_token_max: usize,
    /// 006 research R9: each document's membership in each name source's scope (008 US4: the
    /// heading source last).
    membership: ScopeMembership,
    /// 008 FR-031: the mentioning documents grouped by name-source scopes.
    groups: ScopeGroups,
    /// First word of a normalized term → (normalized term, document index, quiet), longest
    /// first. 011 FR-024 (research R5): a quiet term (`[mentions] quiet_terms`) is matched as any
    /// term, so its occurrences consume their text, but the scanner reports nothing for them.
    terms: BTreeMap<String, Vec<(String, usize, bool)>>,
    /// Name values carried by more than one document, sorted (never matched).
    pub ambiguous_names: Vec<AmbiguousName>,
    /// 012 FR-010, FR-013: the title and title count of each anchored section that is a graph
    /// node (with `{ headings = true }`).
    titles: BTreeMap<Item, SectionTitle>,
    /// The placeholder for the reference type in a link command without a suggested type.
    placeholder: String,
    /// 006 FR-022, 012 FR-001: the not-a-link mention records, applied by containment.
    records: RecordIndex,
    /// 006 FR-030: the schema's numberings, in name order.
    numberings: Vec<CompiledNumbering<'a>>,
    /// 006 research R9: each document's membership in each numbering's scope.
    num_membership: ScopeMembership,
    /// 006 FR-031: every definition.
    keys: KeyIndex,
    /// Per numbering: its defined keys under its case rule, in (length, byte) order, each with
    /// its spelling at the first definition (the hint order, FR-034).
    ordered_keys: Vec<Vec<(String, String)>>,
    /// No names and no terms: only addresses and keys are candidates (the scanner's fast path).
    addresses_only: bool,
    /// 008 FR-011: every corpus file (with or without a usable ID, unreadable ones included):
    /// a path naming one is never unresolved.
    corpus_files: BTreeSet<&'a str>,
    /// 008 FR-010: the corpus domain, compiled at the first path without a candidate (`None`
    /// when `[corpus]` does not compile: then no reading lies in it).
    domain: std::sync::OnceLock<Option<crate::scope::CorpusPatterns>>,
    /// 008 FR-012: the corpus paths for the unresolved paths' hints, built at the first hint.
    path_hints: std::sync::OnceLock<crate::hints::NearIndex>,
    /// 011 FR-010, FR-013: the corpus paths by file name for the unresolved paths' suffix
    /// hints, built at the first hint.
    suffix_hints: std::sync::OnceLock<crate::hints::SuffixIndex<'a>>,
    /// 008 FR-014: `unresolved_paths = "finding"` (records never apply; no notlink command).
    strict_paths: bool,
    /// 008 US3: the regions of every numbering's `binds` (empty without the key).
    bindings: crate::bindings::Bindings,
    /// 012 FR-020 (research R5): per document, its local labels (numbering, label), sorted by
    /// (numbering, folded key); computed at the document's first scan.
    locals: Vec<std::sync::OnceLock<Vec<(usize, crate::numbering::LocalLabel)>>>,
    /// The keys of [`Self::punct_names`], [`Self::folded_first`] and [`Self::folded_inner`],
    /// for the scanner's test at every character.
    punct_keys: CharKeys,
    folded_first_keys: CharKeys,
    folded_inner_keys: CharKeys,
}

/// A set of characters, ASCII ones in a bitmap: the scanner tests every character of the text
/// against the first characters of the names.
#[derive(Clone, Debug, Default)]
struct CharKeys {
    ascii: u128,
    other: BTreeSet<char>,
}

impl CharKeys {
    fn new(keys: impl Iterator<Item = char>) -> CharKeys {
        let mut out = CharKeys::default();
        for c in keys {
            if c.is_ascii() {
                out.ascii |= 1 << u32::from(c);
            } else {
                out.other.insert(c);
            }
        }
        out
    }

    fn contains(&self, c: char) -> bool {
        if c.is_ascii() {
            self.ascii >> u32::from(c) & 1 == 1
        } else {
            self.other.contains(&c)
        }
    }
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
    let mut out = String::with_capacity(s.len() + 2);
    push_shell_word(&mut out, s);
    out
}

/// [`shell_word`] appended to `out`.
fn push_shell_word(out: &mut String, s: &str) {
    let plain = !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"#/._:=@+-".contains(&c));
    if plain {
        out.push_str(s);
    } else {
        out.push('\'');
        for (i, part) in s.split('\'').enumerate() {
            if i > 0 {
                out.push_str("'\\''");
            }
            out.push_str(part);
        }
        out.push('\'');
    }
}

/// A command line of plain words (`head`, pushed as is) followed by shell words.
fn command(head: &str, words: &[&str], tail: &str) -> String {
    let mut out = String::with_capacity(
        head.len() + tail.len() + words.iter().map(|w| w.len() + 3).sum::<usize>(),
    );
    out.push_str(head);
    for w in words {
        out.push(' ');
        push_shell_word(&mut out, w);
    }
    out.push_str(tail);
    out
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
    if m.is_entry() {
        // 006 US6: an entry lies inside its owner section, that section's ancestors and file.
        return !t.is_entry() && doc.containers(m).contains(t);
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

/// The name lookup tables of [`MentionIndex`] (006 FR-027, FR-028; 008 FR-030, FR-031).
struct NameTables<'a> {
    names: BTreeMap<std::borrow::Cow<'a, str>, Vec<NameCand<'a>>>,
    punct_names: BTreeMap<char, Vec<NameCand<'a>>>,
    folded_first: BTreeMap<char, Vec<NameCand<'a>>>,
    folded_inner: BTreeMap<char, Vec<usize>>,
    folded_tokens: BTreeMap<String, Vec<usize>>,
    membership: ScopeMembership,
    groups: ScopeGroups,
    ambiguous_names: Vec<AmbiguousName>,
    titles: BTreeMap<Item, SectionTitle>,
}

/// 012 FR-010, FR-013: the title of an anchored section that is a graph node (008 FR-030) and
/// the number of top-level headings of level 2–6 with that title in the documents with a usable,
/// unambiguous ID (compared under the heading entry's case rule; the section's own heading
/// included). The section carries its title as a name only when `headings` is 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionTitle {
    pub title: String,
    pub headings: usize,
}

/// The `field` of the heading source's `ambiguous_names` entries (008 FR-031).
const HEADING_FIELD: &str = "#heading";

/// A candidate item: (document index, section index; `None` for the document).
type Item = (usize, Option<usize>);

/// A candidate set: its items, each with the name sources it carries the value through.
type CandidateSet = BTreeMap<Item, BTreeSet<usize>>;

/// The mentioning documents grouped by their membership in every name source's scope: a
/// candidate set depends on the mentioning document only through that membership and (008
/// FR-031) whether the document's own sections carry the value, so it is computed once per
/// group (research R7: no work per mentioning document and value).
struct ScopeGroups {
    /// Per document index: its group (`usize::MAX` for a document that mentions nothing).
    group_of: Vec<usize>,
    /// Per group: one member.
    reps: Vec<usize>,
    /// Per group: the number of members.
    sizes: Vec<usize>,
}

impl ScopeGroups {
    fn new(
        membership: &ScopeMembership,
        sources: usize,
        docs: usize,
        mentioning: &[usize],
    ) -> Self {
        let mut index: BTreeMap<Vec<bool>, usize> = BTreeMap::new();
        let mut g = ScopeGroups {
            group_of: vec![usize::MAX; docs],
            reps: Vec::new(),
            sizes: Vec::new(),
        };
        for &m in mentioning {
            crate::work::step(sources.max(1));
            let sig: Vec<bool> = (0..sources).map(|si| membership.contains(m, si)).collect();
            let next = g.reps.len();
            let gi = *index.entry(sig).or_insert(next);
            if gi == next {
                g.reps.push(m);
                g.sizes.push(0);
            }
            g.sizes[gi] += 1;
            g.group_of[m] = gi;
        }
        g
    }
}

/// 006 FR-028 with 008 FR-031: the candidate set of a name for the mentioning documents of one
/// scope group (member `rep`), before the own-document rule: the items among `carriers` whose
/// name source has `rep` in scope (an item carrying the value through several sources counts
/// once), an item enclosing another item dropped. Enclosure holds only within one document:
/// its document item encloses each of its sections, and (sections being in source order with
/// nested ranges) a section encloses another of the set exactly when the next section of the
/// set in that document starts inside it; so one pass over the sorted items, O(k log k).
/// Without section carriers this is 0.1.4's set.
fn base_set<'c>(
    docs: &[Document],
    membership: &ScopeMembership,
    rep: usize,
    carriers: impl Iterator<Item = &'c Carrier>,
) -> CandidateSet {
    let mut set = CandidateSet::new();
    let mut sections = false;
    for &(d, si, sec) in carriers {
        crate::work::step(1);
        if membership.contains(rep, si) {
            sections |= sec.is_some();
            set.entry((d, sec)).or_default().insert(si);
        }
    }
    if !sections {
        return set;
    }
    let items: Vec<Item> = set.keys().copied().collect();
    for (i, &(d, sec)) in items.iter().enumerate() {
        crate::work::step(1);
        let Some(&(next_doc, Some(b))) = items.get(i + 1) else {
            continue;
        };
        if next_doc != d {
            continue;
        }
        let enclosing = match sec {
            None => true,
            Some(a) => docs[d].sections[b].range.start < docs[d].sections[a].range.end,
        };
        if enclosing {
            set.remove(&(d, sec));
        }
    }
    set
}

/// 008 FR-031: the candidate sets of one value: per scope group its [`base_set`], whether a
/// member of the group sees it (a member whose own sections are in it sees only those), and
/// per mentioning document whose own sections carry the value, the set of those sections.
struct ValueSets {
    base: Vec<CandidateSet>,
    base_seen: Vec<bool>,
    own: BTreeMap<usize, CandidateSet>,
}

/// Cost: O(groups × carriers of the value) per value, never per mentioning document. A value
/// carried by sections reaches this even with one carrier (the one-carrier early return in
/// `name_tables` is skipped, since the mentioning document's own sections must win), so the
/// heading source costs O(values × groups) in all: one [`base_set`] per distinct scope
/// signature (cached) and one pass over each group's set.
fn value_sets(
    docs: &[Document],
    membership: &ScopeMembership,
    groups: &ScopeGroups,
    carriers: &BTreeSet<Carrier>,
) -> ValueSets {
    let sources: BTreeSet<usize> = carriers.iter().map(|c| c.1).collect();
    let mut cache: BTreeMap<Vec<bool>, CandidateSet> = BTreeMap::new();
    let mut out = ValueSets {
        base: Vec::with_capacity(groups.reps.len()),
        base_seen: Vec::with_capacity(groups.reps.len()),
        own: BTreeMap::new(),
    };
    for (g, &rep) in groups.reps.iter().enumerate() {
        crate::work::step(sources.len());
        let sig: Vec<bool> = sources
            .iter()
            .map(|&si| membership.contains(rep, si))
            .collect();
        let set = cache
            .entry(sig)
            .or_insert_with(|| base_set(docs, membership, rep, carriers.iter()))
            .clone();
        let mut owners = 0;
        for (&(d, sec), srcs) in &set {
            crate::work::step(1);
            if sec.is_some() && groups.group_of.get(d) == Some(&g) {
                let own = out.own.entry(d).or_default();
                if own.is_empty() {
                    owners += 1;
                }
                own.insert((d, sec), srcs.clone());
            }
        }
        out.base_seen.push(groups.sizes[g] > owners);
        out.base.push(set);
    }
    out
}

/// 008 FR-031: a value's resolution per mentioning document (from its [`ValueSets`]): the one
/// item of its candidate set, `None` when it has none or several.
#[derive(Clone, Debug)]
struct NameRes {
    base: Vec<Option<Item>>,
    own: BTreeMap<usize, Option<Item>>,
}

fn single(set: &CandidateSet) -> Option<Item> {
    match set.len() {
        1 => set.keys().next().copied(),
        _ => None,
    }
}

impl NameRes {
    fn new(v: &ValueSets) -> NameRes {
        NameRes {
            base: v.base.iter().map(single).collect(),
            own: v.own.iter().map(|(d, s)| (*d, single(s))).collect(),
        }
    }

    /// The item an occurrence in mentioning document `di` names (`di` mentions: it has a
    /// group).
    fn get(&self, groups: &ScopeGroups, di: usize) -> Option<Item> {
        match self.own.get(&di) {
            Some(item) => *item,
            None => *self.base.get(*groups.group_of.get(di)?)?,
        }
    }
}

/// The address of a candidate item: the document's file, or its section.
fn item_address(docs: &[Document], (d, sec): (usize, Option<usize>)) -> Option<Address> {
    let doc = &docs[d];
    match sec {
        None => doc.file_address(),
        Some(s) => Some(Address::section(doc.id.as_ref()?, &doc.sections[s].anchor)),
    }
}

/// The name tables of the unambiguous documents `ids` (006 FR-027, FR-028): value → carriers
/// per case rule, and the ambiguous values. With `{ headings = true }` (008 FR-030) each
/// anchored section that is a graph node carries its heading title through the heading source
/// (index `config.names.len()`) when no other heading has that title (012 FR-010: every
/// top-level heading of level 2–6 of the documents of `ids`, anchored or not, counted under the
/// heading entry's case rule, research R3); a heading that is a counting `heading`-form
/// definition (in `keys`) drops its key from the title. 012 FR-012: values equal to a
/// `quiet_names` entry under their source's case rule are flagged quiet.
fn name_tables<'a>(
    parsed: &'a Parsed,
    config: &'a crate::schema::MentionsConfig,
    ids: &BTreeMap<&'a str, IdEntry<'a>>,
    keys: &KeyIndex,
) -> NameTables<'a> {
    use std::borrow::Cow;
    let docs = &parsed.documents;
    let heading_source = config.names.len();
    let mut scopes: Vec<CompiledScope> = config
        .names
        .iter()
        .map(|n| {
            CompiledScope::compile(&n.scope).unwrap_or_else(|_| {
                CompiledScope::compile(&crate::schema::Scope::All).expect("whole corpus")
            })
        })
        .collect();
    if let Some(h) = &config.headings {
        scopes.push(CompiledScope::compile(&h.scope).unwrap_or_else(|_| {
            CompiledScope::compile(&crate::schema::Scope::All).expect("whole corpus")
        }));
    }
    let membership = ScopeMembership::new(
        &scopes,
        docs.iter()
            .map(|d| (d.path.as_str(), d.doc_type.as_deref())),
    );
    let mut exact: BTreeMap<Cow<'a, str>, BTreeSet<Carrier>> = BTreeMap::new();
    // Folded value → (smallest spelling as written, carriers).
    let mut folded: BTreeMap<String, (String, BTreeSet<Carrier>)> = BTreeMap::new();
    let mut add = |v: Cow<'a, str>, case: CaseRule, carrier: Carrier| match case {
        CaseRule::Exact => {
            exact.entry(v).or_default().insert(carrier);
        }
        CaseRule::Ignore => {
            let f = fold_name(&v);
            if f.is_empty() {
                return;
            }
            let e = folded
                .entry(f)
                .or_insert_with(|| (v.to_string(), BTreeSet::new()));
            if *v < *e.0 {
                e.0 = v.to_string();
            }
            e.1.insert(carrier);
        }
    };
    // 008 FR-030: the key of each counting `heading`-form definition, by (document, heading
    // start); the longest when several numberings define one heading.
    let mut heading_keys: BTreeMap<(usize, usize), &str> = BTreeMap::new();
    if config.headings.is_some() {
        for d in keys.defs.values().flatten() {
            crate::work::step(1);
            if d.defining_form == crate::schema::DefiningForm::Heading {
                let k = heading_keys.entry((d.doc, d.range.start)).or_insert(&d.key);
                if d.key.len() > k.len() {
                    *k = &d.key;
                }
            }
        }
    }
    // 012 FR-010 (research R3): the title counts over every top-level heading of level 2–6 of
    // the documents with a usable, unambiguous ID, keyed under the heading entry's case rule.
    let title_key = |t: &str, case: CaseRule| match case {
        CaseRule::Exact => t.to_string(),
        CaseRule::Ignore => fold_name(t),
    };
    let mut title_counts: BTreeMap<String, usize> = BTreeMap::new();
    if let Some(h) = &config.headings {
        for entry in ids.values() {
            for heading in &docs[entry.doc].headings {
                crate::work::step(1);
                let key = heading_keys.get(&(entry.doc, heading.start)).copied();
                if let Some(t) = crate::heading_names::title(&heading.text, key) {
                    *title_counts.entry(title_key(&t, h.case)).or_default() += 1;
                }
            }
        }
    }
    let mut titles: BTreeMap<Item, SectionTitle> = BTreeMap::new();
    for entry in ids.values() {
        let doc = &docs[entry.doc];
        for (si, src) in config.names.iter().enumerate() {
            for v in field_values(doc, &src.field) {
                crate::work::step(1);
                if !v.is_empty() {
                    add(Cow::Borrowed(v), src.case, (entry.doc, si, None));
                }
            }
        }
        if let Some(h) = &config.headings {
            for (i, s) in doc.sections.iter().enumerate() {
                crate::work::step(1);
                if !entry.anchors.contains(s.anchor.as_str()) {
                    continue; // not a graph node (anchor declared twice)
                }
                let key = heading_keys.get(&(entry.doc, s.range.start)).copied();
                if let Some(t) = crate::heading_names::title(&s.heading_text, key) {
                    crate::work::lookup(title_counts.len());
                    let headings = title_counts
                        .get(&title_key(&t, h.case))
                        .copied()
                        .unwrap_or(0);
                    titles.insert(
                        (entry.doc, Some(i)),
                        SectionTitle {
                            title: t.clone(),
                            headings,
                        },
                    );
                    // 012 FR-010: a title another heading has is no name.
                    if headings <= 1 {
                        add(Cow::Owned(t), h.case, (entry.doc, heading_source, Some(i)));
                    }
                }
            }
        }
    }
    // FR-028 (008 FR-031): a value is ambiguous for the mentioning files whose candidate set
    // has several items; listed once per (value, source, candidate set).
    let mut ambiguous_names = Vec::new();
    let mentioning: Vec<usize> = ids.values().map(|e| e.doc).collect();
    let groups = ScopeGroups::new(
        &membership,
        heading_source + usize::from(config.headings.is_some()),
        docs.len(),
        &mentioning,
    );
    // FR-028 across case rules: an occurrence of an exact value `v` is also an occurrence of
    // the case-`ignore` value `fold_name(v)`, so their carriers are candidates together. A
    // set already listed for an exact spelling is not listed again for the folded value.
    let mut listed: BTreeMap<String, BTreeSet<Vec<Item>>> = BTreeMap::new();
    // `exact`: the value is an exact spelling (its sets are recorded under `key`, the
    // folded value); otherwise the folded value `key` (sets recorded there are skipped).
    // Returns the value's resolution when a section carries it (008).
    let mut ambiguity = |shown: &str,
                         key: &str,
                         exact: bool,
                         carriers: &BTreeSet<Carrier>|
     -> Option<Box<NameRes>> {
        let has_section = carriers.iter().any(|c| c.2.is_some());
        // One item is never ambiguous.
        let first = carriers.first().map(|c| (c.0, c.2));
        if !has_section && carriers.iter().all(|c| Some((c.0, c.2)) == first) {
            return None;
        }
        let vs = value_sets(docs, &membership, &groups, carriers);
        let mut sets: BTreeSet<Vec<(Item, BTreeSet<usize>)>> = BTreeSet::new();
        for (set, seen) in vs.base.iter().zip(&vs.base_seen) {
            if *seen && set.len() > 1 {
                sets.insert(set.clone().into_iter().collect());
            }
        }
        for set in vs.own.values() {
            if set.len() > 1 {
                sets.insert(set.clone().into_iter().collect());
            }
        }
        for set in sets {
            let items: Vec<Item> = set.iter().map(|(i, _)| *i).collect();
            let seen = listed.entry(key.to_string()).or_default();
            if exact {
                seen.insert(items.clone());
            } else if seen.contains(&items) {
                continue;
            }
            let documents: Vec<Address> = items
                .iter()
                .filter(|i| i.1.is_none())
                .filter_map(|i| item_address(docs, *i))
                .collect();
            let mut sections: Vec<Address> = items
                .iter()
                .filter(|i| i.1.is_some())
                .filter_map(|i| item_address(docs, *i))
                .collect();
            sections.sort();
            // 0.1.4: every source through which an item of the set carries the value.
            let fields: BTreeSet<usize> = carriers
                .iter()
                .filter(|c| items.contains(&(c.0, c.2)))
                .map(|c| c.1)
                .collect();
            let sources = fields.len();
            for si in fields {
                ambiguous_names.push(if si == heading_source {
                    AmbiguousName {
                        name: shown.to_string(),
                        field: HEADING_FIELD.to_string(),
                        documents: Vec::new(),
                        sections: sections.clone(),
                        others: documents.clone(),
                        other_sources: sources - 1,
                    }
                } else {
                    AmbiguousName {
                        name: shown.to_string(),
                        field: config.names[si].field.clone(),
                        documents: documents.clone(),
                        sections: Vec::new(),
                        others: sections.clone(),
                        // The sections carry it through the heading source only.
                        other_sources: usize::from(!sections.is_empty()),
                    }
                });
            }
        }
        has_section.then(|| Box::new(NameRes::new(&vs)))
    };
    // 012 FR-012: the quiet entries, as written (exact sources) and folded (`ignore` sources).
    let quiet_exact: BTreeSet<&str> = config.quiet_names.iter().map(String::as_str).collect();
    let quiet_folded: BTreeSet<String> = config.quiet_names.iter().map(|q| fold_name(q)).collect();
    let mut names: BTreeMap<Cow<'a, str>, Vec<NameCand<'a>>> = BTreeMap::new();
    let mut punct_names: BTreeMap<char, Vec<NameCand<'a>>> = BTreeMap::new();
    for (value, carriers) in &exact {
        // Without case-`ignore` names no folded value is ever looked up (`listed` is read
        // only for folded values).
        let key = if folded.is_empty() {
            String::new()
        } else {
            fold_name(value)
        };
        let res = match folded.get(&key) {
            Some((_, more)) => {
                ambiguity(value, &key, true, &carriers.union(more).copied().collect())
            }
            None => ambiguity(value, &key, true, carriers),
        };
        let cand = NameCand {
            value: value.clone(),
            carriers: carriers.iter().copied().collect(),
            exact: true,
            res,
            quiet: quiet_exact.contains(&**value),
            shown: None,
        };
        let first = leading_token(value);
        if !first.is_empty() {
            let first = match value {
                Cow::Borrowed(v) => Cow::Borrowed(leading_token(v)),
                Cow::Owned(_) => Cow::Owned(first.to_string()),
            };
            names.entry(first).or_default().push(cand);
        } else if let Some(c) = value.chars().next() {
            punct_names.entry(c).or_default().push(cand);
        }
    }
    let mut folded_first: BTreeMap<char, Vec<NameCand<'a>>> = BTreeMap::new();
    for (value, (shown, carriers)) in folded {
        let res = ambiguity(&shown, &value, false, &carriers);
        if let Some(c) = value.chars().next() {
            let quiet = quiet_folded.contains(&value);
            folded_first.entry(c).or_default().push(NameCand {
                value: value.into(),
                carriers: carriers.into_iter().collect(),
                exact: false,
                res,
                quiet,
                shown: Some(shown.into()),
            });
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
    // After sorting: the positions index the buckets as they are scanned.
    let folded_inner = folded_first
        .iter()
        .filter_map(|(c, cands)| {
            let inner: Vec<usize> = cands
                .iter()
                .enumerate()
                .filter(|(_, cand)| !cand.value.starts_with(is_token_char))
                .map(|(i, _)| i)
                .collect();
            (!inner.is_empty()).then_some((*c, inner))
        })
        .collect();
    let mut folded_tokens: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for cands in folded_first.values() {
        for (i, cand) in cands.iter().enumerate() {
            let token = leading_token(&cand.value);
            if !token.is_empty() {
                folded_tokens.entry(token.to_string()).or_default().push(i);
            }
        }
    }
    ambiguous_names.sort();
    ambiguous_names.dedup();
    NameTables {
        names,
        punct_names,
        folded_first,
        folded_inner,
        folded_tokens,
        membership,
        groups,
        ambiguous_names,
        titles,
    }
}

impl<'a> MentionIndex<'a> {
    /// Build the index for a parsed corpus under `corpus.schema`'s `[mentions]`.
    pub fn new(corpus: &'a Corpus, parsed: &'a Parsed) -> MentionIndex<'a> {
        Self::build(corpus, parsed, true)
    }

    /// Build the index; without `names` the name sources (field values and heading titles) and
    /// the terms are left out, so only addresses, keys and paths are candidates. Such an index
    /// answers every question that does not read a name or term: path resolution (008 FR-001–
    /// FR-004, FR-011) without `code_spans` (FR-033 reads names in code spans).
    fn build(corpus: &'a Corpus, parsed: &'a Parsed, names: bool) -> MentionIndex<'a> {
        static NO_NAMES: std::sync::LazyLock<crate::schema::MentionsConfig> =
            std::sync::LazyLock::new(crate::schema::MentionsConfig::default);
        let config = &corpus.schema.mentions;
        let name_config: &crate::schema::MentionsConfig = if names { config } else { &NO_NAMES };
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
            let entries = doc
                .entries
                .iter()
                .filter(|e| parsed.graph.node(&Address::entry(id, &e.key)).is_some())
                .map(|e| e.key.as_str())
                .collect();
            ids.insert(
                id.as_str(),
                IdEntry {
                    doc: i,
                    anchors,
                    entries,
                },
            );
        }

        // Terms: declared in exactly one file, by an unambiguous document.
        let mut terms: BTreeMap<String, Vec<(String, usize, bool)>> = BTreeMap::new();
        if name_config.terms.is_some() {
            let quiet: BTreeSet<String> = name_config
                .quiet_terms
                .iter()
                .map(|q| normalize_term(q))
                .collect();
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
                    let is_quiet = quiet.contains(&term);
                    terms.entry(first).or_default().push((term, doc, is_quiet));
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
        // 006 FR-030–FR-033: numberings, their scopes and every definition.
        let numberings = crate::numbering::compile(&corpus.schema);
        let num_scopes: Vec<CompiledScope> = numberings.iter().map(|n| n.scope.clone()).collect();
        let num_membership = ScopeMembership::new(
            &num_scopes,
            parsed
                .documents
                .iter()
                .map(|d| (d.path.as_str(), d.doc_type.as_deref())),
        );
        let files = corpus.files();
        let keys = KeyIndex::build(&numberings, &parsed.documents, |di| {
            files.get(&parsed.documents[di].path).map(String::as_str)
        });
        let ordered_keys = numberings
            .iter()
            .map(|n| {
                let mut v: Vec<(String, String)> = keys
                    .defs
                    .iter()
                    .filter(|((name, _), _)| *name == n.numbering.name)
                    .map(|((_, folded), defs)| (folded.clone(), defs[0].key.clone()))
                    .collect();
                v.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then(a.0.cmp(&b.0)));
                v
            })
            .collect();
        let NameTables {
            names,
            punct_names,
            folded_first,
            folded_inner,
            folded_tokens,
            membership,
            groups,
            ambiguous_names,
            titles,
        } = name_tables(parsed, name_config, &ids, &keys);
        let bindings = crate::bindings::Bindings::new(&numberings, parsed);
        let addresses_only = names.is_empty()
            && punct_names.is_empty()
            && folded_first.is_empty()
            && terms.is_empty();
        MentionIndex {
            punct_keys: CharKeys::new(punct_names.keys().copied()),
            folded_first_keys: CharKeys::new(folded_first.keys().copied()),
            folded_inner_keys: CharKeys::new(folded_inner.keys().copied()),
            corpus,
            parsed,
            ids,
            paths,
            path_roots: {
                let mut r: Vec<String> = config.path_roots.iter().map(|r| r.dir.clone()).collect();
                r.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
                r
            },
            names,
            punct_names,
            folded_first,
            folded_inner,
            folded_token_max: folded_tokens.keys().map(String::len).max().unwrap_or(0),
            folded_tokens,
            membership,
            groups,
            terms,
            ambiguous_names,
            titles,
            placeholder: format!("<{}>", types.join("|")),
            records: RecordIndex::new(corpus),
            numberings,
            num_membership,
            keys,
            ordered_keys,
            addresses_only,
            corpus_files: corpus
                .files()
                .keys()
                .map(RelPath::as_str)
                .chain(
                    corpus
                        .input_errors
                        .iter()
                        .filter(|e| {
                            matches!(
                                e.kind,
                                crate::InputErrorKind::Encoding | crate::InputErrorKind::Unreadable
                            )
                        })
                        .map(|e| e.path.as_str()),
                )
                .collect(),
            domain: std::sync::OnceLock::new(),
            path_hints: std::sync::OnceLock::new(),
            suffix_hints: std::sync::OnceLock::new(),
            strict_paths: config.unresolved_paths == crate::schema::PathRule::Finding,
            bindings,
            locals: (0..parsed.documents.len())
                .map(|_| std::sync::OnceLock::new())
                .collect(),
        }
    }

    /// 008 FR-010, FR-011: a path whose readings name no candidate is unresolved when no
    /// reading names a corpus file (with or without a usable ID) and every reading lies in the
    /// corpus domain (a reading leaving the corpus root lies outside it).
    fn is_unresolved(&self, readings: &[crate::path_resolution::Reading]) -> bool {
        let domain = self
            .domain
            .get_or_init(|| crate::scope::CorpusPatterns::compile(&self.corpus.schema.corpus).ok());
        let Some(domain) = domain else {
            return false;
        };
        !self.names_corpus_file(readings)
            && readings
                .iter()
                .all(|r| r.path.as_deref().is_some_and(|p| domain.contains(p)))
    }

    /// 008 FR-011, FR-033: whether a reading names a corpus file, with or without a usable ID.
    /// The one test shared by US2 (such a path is never unresolved) and US4 (such a code span
    /// resolves as a path and is never matched as a whole): a path with a candidate (a
    /// mention, a self mention or an ambiguous path) names one by construction.
    fn names_corpus_file(&self, readings: &[crate::path_resolution::Reading]) -> bool {
        readings.iter().any(|r| {
            crate::work::lookup(self.corpus_files.len());
            r.path
                .as_deref()
                .is_some_and(|p| self.corpus_files.contains(p))
        })
    }

    /// 008 FR-013, FR-014: `dismissed` when a not-a-link record `(source, path:, text)` applies
    /// (never under `unresolved_paths = "finding"`).
    fn path_status(&self, u: &PathHit) -> CitationStatus {
        let dismissed = !self.strict_paths
            && self.applies_any(
                u.doc,
                &u.source,
                RecordTarget::Literal(crate::notlinks::PATH_TARGET),
                &u.text,
            );
        if dismissed {
            CitationStatus::Dismissed
        } else {
            CitationStatus::Open
        }
    }

    /// 008 FR-012: the output form of the unresolved paths `hits`, sorted.
    fn unresolved_listing<'h>(
        &self,
        hits: impl Iterator<Item = &'h PathHit>,
    ) -> Vec<UnresolvedPath> {
        let mut out: Vec<UnresolvedPath> = hits.map(|u| self.unresolved_path(u)).collect();
        out.sort();
        out
    }

    /// 008 FR-012, FR-013: the output form of an unresolved path, with its status (a
    /// not-a-link record `(source, path:, text)` applies, advisory only) and its hint. 011
    /// FR-010 (research R2 step 4): the corpus files other than the mentioning file that end
    /// with the decoded written path's components; exactly one is the hint, otherwise the hint
    /// is 0.1.8's (the closest corpus path by edit distance, which may be the mentioning file),
    /// and 2 or 3 are also listed as `matches`.
    fn unresolved_path(&self, u: &PathHit) -> UnresolvedPath {
        let path = &self.parsed.documents[u.doc].path;
        // An unresolved path always decodes (`readings` decoded it); `None` is no hint.
        let (hint, matches) = match crate::path_resolution::decoded(&u.text) {
            None => (None, Vec::new()),
            Some(d) => {
                let suffix = self
                    .suffix_hints
                    .get_or_init(|| {
                        crate::hints::SuffixIndex::new(self.corpus_files.iter().copied())
                    })
                    .matches(&d, path.as_str());
                if let [one] = suffix.as_slice() {
                    (Some((*one).to_string()), Vec::new())
                } else {
                    let near = self
                        .path_hints
                        .get_or_init(|| {
                            crate::hints::NearIndex::new(self.corpus_files.iter().copied())
                        })
                        .near(&d)
                        .first()
                        .map(|h| h.to_string());
                    let listed = if (2..=MAX_MATCHES).contains(&suffix.len()) {
                        suffix.iter().map(|p| (*p).to_string()).collect()
                    } else {
                        Vec::new()
                    };
                    (near, listed)
                }
            }
        };
        UnresolvedPath {
            path: path.clone(),
            line: u.line,
            column: u.column,
            source: u.source.clone(),
            text: u.text.clone(),
            status: self.path_status(u),
            hint,
            matches,
            notlink_command: (!self.strict_paths).then(|| {
                command(
                    "plumb notlink",
                    &[
                        u.source.as_str(),
                        crate::notlinks::PATH_TARGET,
                        "--text",
                        &u.text,
                        "--reason",
                        "<why>",
                    ],
                    "",
                )
            }),
        }
    }

    /// 006 FR-033: whether numbering `k` is considered in document `di`: `di` is in its scope
    /// or is one of its registers (which cites its own keys), or (008 FR-022) a region it
    /// binds touches `di`.
    fn numbering_applies(&self, di: usize, k: usize) -> bool {
        self.num_membership.contains(di, k)
            || self.numberings[k].is_register(&self.parsed.documents[di])
            || self.bindings.binds_doc(k, di)
    }

    /// 006 FR-032: the key candidates of a text block of document `di`: (start, end,
    /// numbering), sorted by start, then numbering.
    fn key_candidates(&self, di: usize, text: &str) -> Vec<(usize, usize, usize)> {
        self.key_candidates_of(&self.applying_numberings(di), text)
    }

    /// The numberings considered in document `di` ([`Self::numbering_applies`]), ascending.
    fn applying_numberings(&self, di: usize) -> Vec<usize> {
        (0..self.numberings.len())
            .filter(|&k| {
                crate::work::step(1);
                self.numbering_applies(di, k)
            })
            .collect()
    }

    /// [`Self::key_candidates`] with the numberings considered in the document given.
    fn key_candidates_of(&self, numberings: &[usize], text: &str) -> Vec<(usize, usize, usize)> {
        let mut out = Vec::new();
        for &k in numberings {
            crate::work::step(1);
            out.extend(
                self.numberings[k]
                    .matcher
                    .key_starts(text)
                    .into_iter()
                    .map(|r| (r.start, r.end, k)),
            );
        }
        out.sort_unstable();
        out
    }

    /// The innermost addressable item containing a definition, if its document has a usable
    /// ID.
    fn definition_item(&self, d: &crate::numbering::Definition) -> Option<Address> {
        let doc = &self.parsed.documents[d.doc];
        let id = doc.id.as_ref()?;
        let entry = self.ids.get(id.as_str()).filter(|e| e.doc == d.doc)?;
        // 006 US6: a table-row or list-item definition with an entry node names the entry.
        if !matches!(d.form, crate::parse::markdown::BlockForm::Heading { .. })
            && entry.entries.contains(d.key.as_str())
        {
            return Some(Address::entry(id, &d.key));
        }
        self.item_at(doc, d.owner)
    }

    /// 006 FR-033: the resolution of the key candidates `cands` (numbering, end) at one start
    /// `p` of text block `block` of document `di`: (end, what it names). A register's own
    /// definition wins; otherwise the longest candidates of numberings with `di` in scope,
    /// their definitions pooled. 008 FR-022: where a matching numbering binds a region
    /// containing the token, the same resolution restricted to the innermost binders (also
    /// outside their scope); a counting definition is never a citation (FR-023).
    fn resolve_key(
        &self,
        di: usize,
        block: &crate::parse::markdown::TextBlock,
        p: usize,
        cands: &[(usize, usize)],
    ) -> Option<(usize, Cited)> {
        let text = block.text.as_str();
        if !self.bindings.is_empty() {
            let mut matching: Vec<usize> = cands.iter().map(|(k, _)| *k).collect();
            matching.sort_unstable();
            matching.dedup();
            let at = block.source_offset(p);
            if let Some(read) = self.bindings.read_at(di, at, &matching) {
                // FR-023: the token that defines a key (of any numbering) stays a definition.
                let defining = cands
                    .iter()
                    .filter(|&&(k, end)| {
                        let n = self.numberings[k].numbering;
                        self.keys
                            .get(&n.name, &fold_key(&text[p..end], n.case))
                            .iter()
                            .any(|d| d.doc == di && d.at == at)
                    })
                    .map(|(_, end)| *end)
                    .max();
                if let Some(end) = defining {
                    return Some((end, Cited::Nothing));
                }
                let bound: Vec<(usize, usize)> = cands
                    .iter()
                    .copied()
                    .filter(|(k, _)| read.binary_search(k).is_ok())
                    .collect();
                return self.resolve_among(di, text, p, &bound, |_| true);
            }
        }
        // 012 FR-021: outside every binding, a local label of the document is no citation.
        let in_scope = |k: usize| self.num_membership.contains(di, k);
        if !self.locals_of(di).is_empty() {
            let end = cands
                .iter()
                .filter(|(k, _)| in_scope(*k))
                .map(|(_, e)| *e)
                .max()?;
            let (local, rest): (Vec<_>, Vec<_>) = cands
                .iter()
                .copied()
                .filter(|&(k, e)| e == end && in_scope(k))
                .partition(|&(k, _)| self.is_local(di, k, &text[p..end]));
            if !local.is_empty() {
                if rest.is_empty() {
                    return Some((
                        end,
                        Cited::Local(local.into_iter().map(|(k, _)| k).collect()),
                    ));
                }
                // A numbering whose label it is not reads the token as before (FR-021).
                return self.resolve_among(di, text, p, &rest, in_scope);
            }
        }
        self.resolve_among(di, text, p, cands, in_scope)
    }

    /// 012 FR-020 (research R5): the local labels of document `di`: none in a register of any
    /// numbering; otherwise, for each numbering with `di` in its scope (one that only binds a
    /// region of `di` is read only inside it, where the binding wins, FR-022), the keys `di`
    /// writes in a defining shape ([`crate::numbering::local_labels`]) outside every region a
    /// numbering matching the key binds (such a block is a citation, FR-022, and defines no
    /// label).
    fn locals_of(&self, di: usize) -> &[(usize, crate::numbering::LocalLabel)] {
        self.locals[di].get_or_init(|| {
            let doc = &self.parsed.documents[di];
            let mut out = Vec::new();
            if self.numberings.is_empty() || self.numberings.iter().any(|n| n.is_register(doc)) {
                return out;
            }
            let Some(content) = self.corpus.files().get(&doc.path) else {
                return out;
            };
            // FR-020, FR-022: a defining block inside a region a numbering matching its key
            // binds is a citation there and defines no label.
            let bound = |key: &str, at: usize| {
                if self.bindings.is_empty() {
                    return false;
                }
                let matching: Vec<usize> = (0..self.numberings.len())
                    .filter(|&k| self.numberings[k].matcher.match_at(key, 0).is_some())
                    .collect();
                self.bindings.read_at(di, at, &matching).is_some()
            };
            for (k, n) in self.numberings.iter().enumerate() {
                crate::work::step(1);
                if self.num_membership.contains(di, k) {
                    out.extend(
                        crate::numbering::local_labels(n, doc, content, bound)
                            .into_iter()
                            .map(|l| (k, l)),
                    );
                }
            }
            out.sort_by(|a, b| (a.0, &a.1.folded_key).cmp(&(b.0, &b.1.folded_key)));
            out
        })
    }

    /// The local label of numbering `k` in document `di` that `key` (as written) is, if any.
    fn local_label(&self, di: usize, k: usize, key: &str) -> Option<&crate::numbering::LocalLabel> {
        let folded = fold_key(key, self.numberings[k].numbering.case);
        let locals = self.locals_of(di);
        locals
            .binary_search_by(|(lk, l)| (*lk, l.folded_key.as_str()).cmp(&(k, folded.as_str())))
            .ok()
            .map(|i| &locals[i].1)
    }

    /// A `local_keys` element's key as compared: folded (ASCII-lowercased) when one of its
    /// numberings has `case = "ignore"`, as written otherwise (the identity of the label in
    /// `mention_changes`, 012 FR-004).
    pub(crate) fn folded_local_key(&self, k: &LocalKey) -> String {
        let ignore = self.numberings.iter().any(|n| {
            n.numbering.case == crate::schema::CaseRule::Ignore
                && k.numberings.contains(&n.numbering.name)
        });
        if ignore {
            k.key.to_ascii_lowercase()
        } else {
            k.key.clone()
        }
    }

    fn is_local(&self, di: usize, k: usize, key: &str) -> bool {
        self.local_label(di, k, key).is_some()
    }

    /// 012 FR-023: the `local_keys` elements of document `di` from the local-label occurrences
    /// its scan found: one per label (the earliest-defined label of the occurrence's
    /// numberings), with the numberings whose label it was and the number of occurrences;
    /// sorted by (`line`, `key`).
    fn local_keys_of(&self, di: usize, shadowed: &[Shadowed]) -> Vec<LocalKey> {
        let doc = &self.parsed.documents[di];
        let Some(id) = &doc.id else {
            return Vec::new();
        };
        let mut by_label: BTreeMap<(u32, &str), (BTreeSet<&str>, usize)> = BTreeMap::new();
        for s in shadowed {
            let labels: Vec<(usize, &crate::numbering::LocalLabel)> = s
                .numberings
                .iter()
                .filter_map(|&k| self.local_label(di, k, &s.text).map(|l| (k, l)))
                .collect();
            let Some(first) = labels.iter().map(|(_, l)| (l.line, l.key.as_str())).min() else {
                continue;
            };
            let (names, count) = by_label.entry(first).or_default();
            names.extend(
                labels
                    .iter()
                    .map(|(k, _)| self.numberings[*k].numbering.name.as_str()),
            );
            *count += 1;
        }
        by_label
            .into_iter()
            .map(|((line, key), (names, occurrences))| LocalKey {
                path: doc.path.clone(),
                document: id.as_str().to_string(),
                key: key.to_string(),
                line,
                numberings: names.into_iter().map(str::to_string).collect(),
                occurrences,
            })
            .collect()
    }

    /// [`Self::resolve_key`] over `cands`: step 1 a register's own definition, step 2 the
    /// numberings `pooled` admits, at the longest end.
    fn resolve_among(
        &self,
        di: usize,
        text: &str,
        p: usize,
        cands: &[(usize, usize)],
        pooled: impl Fn(usize) -> bool,
    ) -> Option<(usize, Cited)> {
        let doc = &self.parsed.documents[di];
        let folded =
            |k: usize, end: usize| fold_key(&text[p..end], self.numberings[k].numbering.case);
        // Step 1: the register's own definition (longest first).
        let mut own: Option<(usize, Cited)> = None;
        for &(k, end) in cands {
            crate::work::lookup(self.keys.defs.len());
            if !self.numberings[k].is_register(doc) || own.as_ref().is_some_and(|(e, _)| *e >= end)
            {
                continue;
            }
            let name = &self.numberings[k].numbering.name;
            if let Some(d) = self
                .keys
                .get(name, &folded(k, end))
                .iter()
                .find(|d| d.doc == di)
            {
                let cited = self.definition_item(d).map_or(Cited::Nothing, Cited::Item);
                own = Some((end, cited));
            }
        }
        if own.is_some() {
            return own;
        }
        // Step 2: numberings with `di` in scope, at the longest end.
        let end = cands
            .iter()
            .filter(|(k, _)| pooled(*k))
            .map(|(_, e)| *e)
            .max()?;
        let pool: Vec<usize> = cands
            .iter()
            .filter(|(k, e)| *e == end && pooled(*k))
            .map(|(k, _)| *k)
            .collect();
        let mut items: BTreeSet<Address> = BTreeSet::new();
        let mut first: Option<(usize, &str)> = None;
        let mut any = false;
        // 008 FR-025: a numbering with `ambiguous = "finding"` has one of the definitions.
        let mut strict = false;
        for &k in &pool {
            crate::work::lookup(self.keys.defs.len());
            let defs = self
                .keys
                .get(&self.numberings[k].numbering.name, &folded(k, end));
            strict |= !defs.is_empty()
                && self.numberings[k].numbering.ambiguous == AmbiguousRule::Finding;
            for d in defs {
                crate::work::step(1);
                any = true;
                first.get_or_insert((k, d.key.as_str()));
                items.extend(self.definition_item(d));
            }
        }
        let cited = match items.len() {
            _ if !any => Cited::Undefined(pool),
            0 => Cited::Nothing,
            1 => Cited::Item(items.into_iter().next().expect("one item")),
            _ => {
                let (k, key) = first.expect("a definition");
                Cited::Ambiguous(
                    AmbiguousKey {
                        numbering: self.numberings[k].numbering.name.clone(),
                        key: key.to_string(),
                        definitions: items.into_iter().collect(),
                    },
                    strict,
                )
            }
        };
        Some((end, cited))
    }

    /// FR-034: up to two defined keys of numbering `k` immediately before the (undefined) key
    /// `text` and up to two immediately after it, in (length, byte) order under its case rule.
    fn hint(&self, k: usize, text: &str) -> Vec<String> {
        let folded = fold_key(text, self.numberings[k].numbering.case);
        let keys = &self.ordered_keys[k];
        let at =
            keys.partition_point(|(f, _)| (f.len(), f.as_str()) < (folded.len(), folded.as_str()));
        let after = keys[at..].iter().skip_while(|(f, _)| *f == folded).take(2);
        keys[at.saturating_sub(2)..at]
            .iter()
            .chain(after)
            .map(|(_, written)| written.clone())
            .collect()
    }

    /// 012 FR-001: whether `r` applies to the occurrence of text `text` in document `di` with
    /// mentioning item `source` and target `target`.
    fn record_applies(
        &self,
        r: &Record,
        di: usize,
        source: &Address,
        target: RecordTarget<'_>,
        text: &str,
    ) -> bool {
        if r.key.2 != text {
            return false;
        }
        let Some(from) = &r.from else {
            return false;
        };
        let contains = |doc: &Document, outer: &Address, inner: &Address| {
            outer == inner || doc.containers(inner).contains(outer)
        };
        if !contains(&self.parsed.documents[di], from, source) {
            return false;
        }
        match target {
            RecordTarget::Literal(to) => r.key.1 == to,
            RecordTarget::Node(t) => match &r.to {
                None => false,
                Some(to) if to == t => true,
                Some(to) => self
                    .doc_of(t)
                    .is_some_and(|td| contains(&self.parsed.documents[td], to, t)),
            },
        }
    }

    /// 012 FR-001: the records that apply to the occurrence ([`Self::record_applies`]).
    fn applying<'s>(
        &'s self,
        di: usize,
        source: &'s Address,
        target: RecordTarget<'s>,
        text: &'s str,
    ) -> impl Iterator<Item = &'s Record> + 's {
        let cands = if self.records.is_empty() {
            None
        } else {
            crate::work::lookup(self.records.by_text.len());
            self.records.by_text.get(text)
        };
        cands.into_iter().flatten().filter(move |r| {
            crate::work::step(1);
            self.record_applies(r, di, source, target, text)
        })
    }

    /// 012 FR-001: whether a record applies to the occurrence.
    fn applies_any(
        &self,
        di: usize,
        source: &Address,
        target: RecordTarget<'_>,
        text: &str,
    ) -> bool {
        self.applying(di, source, target, text).next().is_some()
    }

    /// The status of an undefined citation whose `to` is `to` (`<numbering>:<key>`).
    fn undefined_status(&self, u: &UHit, to: &str) -> CitationStatus {
        let strict = self.numberings[u.numbering].numbering.undefined == UndefinedRule::Finding;
        let dismissed =
            !strict && self.applies_any(u.doc, &u.source, RecordTarget::Literal(to), &u.text);
        if dismissed {
            CitationStatus::Dismissed
        } else {
            CitationStatus::Open
        }
    }

    /// The output form of an undefined citation with its status.
    fn undefined_citation(&self, u: &UHit) -> UndefinedCitation {
        let n = self.numberings[u.numbering].numbering;
        let strict = n.undefined == UndefinedRule::Finding;
        let to = format!("{}:{}", n.name, u.text);
        let status = self.undefined_status(u, &to);
        UndefinedCitation {
            path: self.parsed.documents[u.doc].path.clone(),
            line: u.line,
            column: u.column,
            source: u.source.clone(),
            numbering: n.name.clone(),
            key: u.text.clone(),
            text: u.text.clone(),
            status,
            hint: self.hint(u.numbering, &u.text),
            notlink_command: (!strict).then(|| {
                format!(
                    "plumb notlink {} {} --text {} --reason {}",
                    shell_word(u.source.as_str()),
                    shell_word(&to),
                    shell_word(&u.text),
                    shell_word("<why the key is cited although no register defines it>")
                )
            }),
        }
    }

    /// The document an address belongs to, if its ID is known (unambiguous).
    fn doc_of(&self, addr: &Address) -> Option<usize> {
        self.ids.get(addr.doc_id()).map(|e| e.doc)
    }

    /// The candidate item of a document or section address (`None` for an entry or an unknown
    /// address).
    fn item_of(&self, addr: &Address) -> Option<Item> {
        let d = self.doc_of(addr)?;
        if addr.is_file() {
            return Some((d, None));
        }
        let anchor = addr.anchor()?;
        let sec = self.parsed.documents[d]
            .sections
            .iter()
            .position(|s| s.anchor.as_str() == anchor)?;
        Some((d, Some(sec)))
    }

    /// The name candidates whose value an occurrence with text `text` matched: exact spellings
    /// equal to it, then folded values equal to its folded form.
    fn cands_of_text<'s>(&'s self, text: &str) -> impl Iterator<Item = &'s NameCand<'a>> {
        let token = leading_token(text);
        let first = text.chars().next();
        let exact = if token.is_empty() {
            first.and_then(|c| self.punct_names.get(&c))
        } else {
            self.names.get(token)
        };
        let folded = fold_name(text);
        let folded_bucket = folded
            .chars()
            .next()
            .and_then(|c| self.folded_first.get(&c));
        let text = text.to_string();
        exact
            .into_iter()
            .flatten()
            .filter(move |c| collapse_ws(&c.value) == text)
            .chain(
                folded_bucket
                    .into_iter()
                    .flatten()
                    .filter(move |c| *c.value == folded),
            )
    }

    /// 012 FR-011 (research R4): the carried value (as written) and name source of a name
    /// mention: the value its text matched that its mentioned item carries, an exact spelling
    /// first, then the first source (in `names` order, the heading source last) through which
    /// the item carries it.
    fn carried_of(&self, m: &Mention) -> Option<(String, usize)> {
        let (d, sec) = self.item_of(&m.target)?;
        self.cands_of_text(&m.text).find_map(|c| {
            c.carriers
                .iter()
                .find(|&&(cd, _, cs)| cd == d && cs == sec)
                .map(|&(_, si, _)| (c.shown().to_string(), si))
        })
    }

    /// 012 FR-010, FR-013: the title of the anchored section `addr` and its title count, with
    /// `{ headings = true }`.
    pub(crate) fn section_title(&self, addr: &Address) -> Option<&SectionTitle> {
        self.titles.get(&self.item_of(addr)?)
    }

    /// N: the scanned documents (documents with a usable, unambiguous ID).
    pub(crate) fn scanned(&self) -> usize {
        self.ids.len()
    }

    /// The field of name source `si` as `common_names` and `ambiguous_names` show it.
    fn source_field(&self, si: usize) -> String {
        let names = &self.corpus.schema.mentions.names;
        names
            .get(si)
            .map_or_else(|| HEADING_FIELD.to_string(), |n| n.field.clone())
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

    /// The mentioning item at source offset `at` of `doc` (innermost section `owner`): the
    /// entry whose row or item contains it (006 US6, FR-053), else [`Self::item_at`].
    fn mentioning_item(&self, doc: &Document, at: usize, owner: Option<usize>) -> Option<Address> {
        if !doc.entries.is_empty() {
            let id = doc.id.as_ref()?;
            let entry = self.ids.get(id.as_str())?;
            if let Some(e) = doc
                .entry_at(at)
                .filter(|e| entry.entries.contains(e.key.as_str()))
            {
                return Some(Address::entry(id, &e.key));
            }
        }
        self.item_at(doc, owner)
    }

    /// Every occurrence in document `di` (with content `content`), appended to `out` unsorted.
    fn scan_document(&self, di: usize, content: &str, parts: Parts, out: &mut Scan) {
        let doc = &self.parsed.documents[di];
        let usable = doc
            .file_address()
            .is_some_and(|a| self.parsed.graph.node(&a).is_some());
        if !usable {
            return; // no usable ID: no mentioning item
        }
        if parts.text {
            self.scan_text(di, content, out);
        }
        if parts.paths {
            self.scan_paths(di, out);
        }
        if parts.text && self.corpus.schema.mentions.code_spans {
            self.scan_code_spans(di, out);
        }
    }

    /// The text blocks of document `di` (a document with a usable ID): addresses, keys, names
    /// and terms, appended to `out`.
    fn scan_text(&self, di: usize, content: &str, out: &mut Scan) {
        let doc = &self.parsed.documents[di];
        let mut lines: Option<LineIndex> = None;
        let mut word = String::new();
        let mut matched: Vec<(usize, &NameCand<'_>)> = Vec::new();
        let has_punct = !self.punct_names.is_empty();
        let has_folded = !self.folded_first.is_empty();
        // 006 FR-033: the numberings considered in this document (the same for every block).
        let numberings = self.applying_numberings(di);
        for (bi, block) in doc.text_blocks.iter().enumerate() {
            crate::work::step(1);
            // The mentioning item, computed at the block's first candidate (most blocks have
            // none); a block without one reports nothing.
            let mut item: Option<Option<Address>> = None;
            let text = block.text.as_str();
            // 006 FR-032: key candidates of this block (start, end, numbering), by start.
            let key_cands = if numberings.is_empty() {
                Vec::new()
            } else {
                self.key_candidates_of(&numberings, text)
            };
            let has_keys = !key_cands.is_empty();
            let mut next_key = 0;
            let mut here: Vec<(usize, usize)> = Vec::new();
            // Whether the previous character is a token character, and alphanumeric (each
            // character is tested once).
            let (mut prev_token, mut prev_alnum) = (false, false);
            let mut skip_to = 0;
            for (p, c) in text.char_indices() {
                let c_token = is_token_char(c);
                let c_alnum = c.is_alphanumeric();
                let (after_token, after_alnum) = (prev_token, prev_alnum);
                (prev_token, prev_alnum) = (c_token, c_alnum);
                if p < skip_to {
                    continue;
                }
                if has_keys {
                    here.clear();
                    while next_key < key_cands.len() && key_cands[next_key].0 <= p {
                        let (start, end, k) = key_cands[next_key];
                        if start == p {
                            here.push((k, end));
                        }
                        next_key += 1;
                    }
                }
                let token_start = c_token && !after_token;
                let word_start = c_alnum && !after_alnum;
                let punct = has_punct && !c_token && self.punct_keys.contains(c);
                // Right after a token character only the bucket's values that start with
                // another character can match ([`MentionIndex::folded_inner`]).
                let folded = has_folded && {
                    let keys = if after_token {
                        &self.folded_inner_keys
                    } else {
                        &self.folded_first_keys
                    };
                    // An ASCII character lowercases to one ASCII character (never `ς`).
                    if c.is_ascii() {
                        keys.contains(c.to_ascii_lowercase())
                    } else {
                        c.to_lowercase()
                            .next()
                            .is_some_and(|l| keys.contains(final_sigma(l)))
                    }
                };
                if !token_start && !word_start && !punct && !folded && here.is_empty() {
                    continue;
                }
                let Some((end, kind, cited)) = self.best_at(
                    di,
                    block,
                    p,
                    (token_start, word_start, punct, after_token),
                    &here,
                    (&mut word, &mut matched),
                ) else {
                    continue;
                };
                skip_to = end;
                let Some(source) = item
                    .get_or_insert_with(|| self.mentioning_item(doc, block.start(), block.owner))
                    .as_ref()
                else {
                    break;
                };
                let target = match cited {
                    Cited::Item(t) => t,
                    Cited::Nothing => continue,
                    Cited::Local(numberings) => {
                        out.shadowed.push(Shadowed {
                            numberings,
                            text: text[p..end].to_string(),
                        });
                        continue;
                    }
                    Cited::Ambiguous(a, strict) => {
                        if strict {
                            let (line, column) =
                                position(&mut lines, content, block.source_offset(p));
                            out.strict_ambiguous.push(StrictAmbiguous {
                                path: doc.path.clone(),
                                line,
                                column,
                                text: text[p..end].to_string(),
                                definitions: a.definitions.clone(),
                            });
                        }
                        out.ambiguous.push(a);
                        continue;
                    }
                    Cited::Undefined(ks) => {
                        let (line, column) = position(&mut lines, content, block.source_offset(p));
                        for k in ks {
                            out.undefined.push(UHit {
                                doc: di,
                                line,
                                column,
                                source: source.clone(),
                                numbering: k,
                                text: text[p..end].to_string(),
                            });
                        }
                        continue;
                    }
                };
                if self.doc_of(&target) == Some(di) {
                    continue; // own file, sections, names, terms or keys (FR-004)
                }
                let at = block.source_offset(p);
                let (line, column) = position(&mut lines, content, at);
                out.hits.push(Hit {
                    doc: di,
                    block: bi,
                    at,
                    line,
                    column,
                    source: source.clone(),
                    target,
                    kind,
                    text: collapse_ws(&text[p..end]),
                    selectors: Vec::new(),
                    other_candidates: Vec::new(),
                });
            }
        }
    }

    /// 008 FR-033: whether a code span of document `doc` resolves as a path: a reading of it
    /// names a corpus file ([`Self::names_corpus_file`]: a mention, a self mention, an
    /// ambiguous path, or a file without a usable ID, lead decision on FR-033 and U11); such a
    /// span is never matched as a whole. An unresolved path does not resolve: it is matched,
    /// and when matched it is not listed as unresolved ([`Self::scan_paths`]).
    fn span_is_path(&self, doc: &Document, span: &crate::parse::markdown::CodeSpan) -> bool {
        crate::path_resolution::readings(&self.path_roots, doc.path.as_str(), &span.text)
            .is_some_and(|r| self.names_corpus_file(&r))
    }

    /// 008 FR-033: the address, key, name, heading-title or term match covering the whole
    /// content of a code span of document `di` that does not resolve as a path, if any: (end,
    /// kind, what it names), tie order 006/FR-033 ([`Self::best_at`] at the content's start).
    fn span_match(
        &self,
        di: usize,
        span: &crate::parse::markdown::CodeSpan,
    ) -> Option<(MentionKind, Cited)> {
        let text = span.text.as_str();
        let c = text.chars().next()?;
        if self.span_is_path(&self.parsed.documents[di], span) {
            return None;
        }
        let keys: Vec<(usize, usize)> = if self.numberings.is_empty() {
            Vec::new()
        } else {
            self.key_candidates(di, text)
                .into_iter()
                .filter(|&(start, _, _)| start == 0)
                .map(|(_, end, k)| (k, end))
                .collect()
        };
        let token_start = is_token_char(c);
        let punct = !token_start && self.punct_names.contains_key(&c);
        let (mut word, mut matched) = (String::new(), Vec::new());
        // The span's content as a one-run block (US3 reads bindings at its source offsets).
        let block = crate::parse::markdown::TextBlock {
            owner: span.owner,
            text: span.text.clone(),
            offsets: vec![(0, span.at as u32)],
            ..Default::default()
        };
        let (end, kind, cited) = self.best_at(
            di,
            &block,
            0,
            (token_start, c.is_alphanumeric(), punct, false),
            &keys,
            (&mut word, &mut matched),
        )?;
        (end == text.len()).then_some((kind, cited))
    }

    /// 008 FR-033 (`code_spans = true`): the code spans of document `di` matched as a whole
    /// ([`Self::span_match`]), appended to `out` as the text scan appends its occurrences:
    /// mentions (not of the document itself), undefined citations, ambiguous keys. Positioned
    /// at the content's start.
    fn scan_code_spans(&self, di: usize, out: &mut Scan) {
        let doc = &self.parsed.documents[di];
        for span in &doc.code_spans {
            crate::work::step(1);
            let Some((kind, cited)) = self.span_match(di, span) else {
                continue;
            };
            let Some(source) = self.mentioning_item(doc, span.at, span.owner) else {
                continue;
            };
            match cited {
                Cited::Item(target) => {
                    if self.doc_of(&target) == Some(di) {
                        continue; // own file, sections, names, terms or keys (FR-004)
                    }
                    out.hits.push(Hit {
                        doc: di,
                        block: span.block,
                        at: span.at,
                        line: span.line,
                        column: span.column,
                        source,
                        target,
                        kind,
                        text: collapse_ws(&span.text),
                        selectors: Vec::new(),
                        other_candidates: Vec::new(),
                    });
                }
                Cited::Nothing => {}
                Cited::Local(numberings) => out.shadowed.push(Shadowed {
                    numberings,
                    text: span.text.clone(),
                }),
                Cited::Ambiguous(a, strict) => {
                    if strict {
                        out.strict_ambiguous.push(StrictAmbiguous {
                            path: doc.path.clone(),
                            line: span.line,
                            column: span.column,
                            text: span.text.clone(),
                            definitions: a.definitions.clone(),
                        });
                    }
                    out.ambiguous.push(a);
                }
                Cited::Undefined(ks) => {
                    for k in ks {
                        out.undefined.push(UHit {
                            doc: di,
                            line: span.line,
                            column: span.column,
                            source: source.clone(),
                            numbering: k,
                            text: span.text.clone(),
                        });
                    }
                }
            }
        }
    }

    /// 006 FR-010–FR-013, 008 FR-001–FR-004: the path mentions of document `di` (code spans and
    /// link or image destinations), appended to `out.hits`; self ties to `out.ambiguous_paths`.
    /// A mention of the document itself is not reported.
    fn scan_paths(&self, di: usize, out: &mut Scan) {
        let doc = &self.parsed.documents[di];
        let sources = doc
            .code_spans
            .iter()
            .map(|s| {
                (
                    s.owner,
                    s.block,
                    s.at,
                    s.line,
                    s.column,
                    &s.text,
                    None,
                    Some(s),
                )
            })
            .chain(doc.link_dests.iter().map(|l| {
                (
                    l.owner,
                    l.block,
                    l.at,
                    l.line,
                    l.column,
                    &l.dest,
                    l.fragment.as_deref(),
                    None,
                )
            }));
        let code_spans = self.corpus.schema.mentions.code_spans;
        for (owner, block, at, line, column, text, fragment, span) in sources {
            crate::work::step(1);
            let Some(readings) =
                crate::path_resolution::readings(&self.path_roots, doc.path.as_str(), text)
            else {
                continue;
            };
            let cands = crate::path_resolution::candidates(&self.paths, &readings);
            // 008 FR-003, 012 FR-031: the occurrence markers (inline in the path's block) that
            // resolve; a marker selects a candidate or a suffix match whose target it names
            // (or a node enclosing it). Suffix matches are looked up only for a block with a
            // resolving marker.
            let nodes: Vec<(usize, Address)> = doc
                .text_blocks
                .get(block)
                .map(|b| {
                    b.inline_markers
                        .iter()
                        .enumerate()
                        .filter_map(|(j, m)| {
                            crate::work::step(1);
                            self.resolve_marker(m).ok().map(|a| (j, a))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut files: Vec<usize> = cands.clone();
            if !nodes.is_empty() {
                files.extend(
                    self.suffix_matches(text)
                        .into_iter()
                        .filter(|c| !cands.contains(c)),
                );
            }
            let targets: Vec<Address> =
                files.iter().map(|&c| self.path_item(c, fragment)).collect();
            let mut selectors: Vec<(usize, usize)> = Vec::new();
            for (j, node) in &nodes {
                for (ci, t) in targets.iter().enumerate() {
                    if within(&self.parsed.documents[files[ci]], t, node) {
                        selectors.push((*j, ci));
                    }
                }
            }
            // FR-031: a marker naming a candidate selects as in 0.1.9 (008 FR-003); a marker
            // naming a suffix match selects only when no marker of the block names a candidate.
            if selectors.iter().any(|s| s.1 < cands.len()) {
                selectors.retain(|s| s.1 < cands.len());
            }
            if !doc
                .text_blocks
                .get(block)
                .is_none_or(|b| b.inline_markers.is_empty())
            {
                out.block_paths.entry(block).or_default().push(BlockPath {
                    text: text.clone(),
                    candidates: cands.clone(),
                    files: files.iter().copied().collect(),
                });
            }
            let chosen: BTreeSet<usize> = selectors.iter().map(|s| s.1).collect();
            let selected = match chosen.len() {
                1 => chosen.first().copied(),
                _ => None,
            };
            if cands.is_empty() && selected.is_none() {
                // 008 FR-011: no candidate and no selected suffix match (012 FR-031); unresolved
                // when nothing exists under any reading and every reading lies in the corpus
                // domain, else silent. FR-033: a code span matched as a whole (`code_spans =
                // true`) is that mention, never an unresolved path.
                if self.is_unresolved(&readings)
                    && !(code_spans && span.is_some_and(|s| self.span_match(di, s).is_some()))
                    && let Some(source) = self.mentioning_item(doc, at, owner)
                {
                    out.unresolved.push(PathHit {
                        doc: di,
                        line,
                        column,
                        source,
                        text: text.clone(),
                    });
                }
                continue;
            }
            let markers = || selectors.iter().map(|s| s.0).collect::<Vec<usize>>();
            // The ranking (008, unchanged) over the candidates; a selected file (a candidate or
            // a suffix match) decides by 008 FR-003's rule.
            let outcome = match selected {
                Some(_) => crate::path_resolution::decide(&files, &di, selected),
                None => crate::path_resolution::decide(&cands, &di, None),
            };
            let (target, other_candidates) = match outcome {
                crate::path_resolution::PathOutcome::NoCandidate => continue,
                crate::path_resolution::PathOutcome::SelfMention => {
                    // FR-003: a marker that selected the file itself counts as used.
                    if selected.is_some() {
                        out.self_selected
                            .extend(markers().into_iter().map(|j| (block, j)));
                    }
                    continue;
                }
                // 012 FR-030: chosen by the ranking (no selecting marker): the other
                // candidates, sorted by path.
                crate::path_resolution::PathOutcome::Mention(i) => {
                    let mut others: Vec<OtherCandidate> = Vec::new();
                    if selected.is_none() {
                        others = cands
                            .iter()
                            .zip(&targets)
                            .enumerate()
                            .filter(|(k, _)| *k != i)
                            .map(|(_, (&c, t))| OtherCandidate {
                                path: self.parsed.documents[c].path.clone(),
                                address: t.clone(),
                            })
                            .collect();
                        others.sort();
                    }
                    (targets[i].clone(), others)
                }
                crate::path_resolution::PathOutcome::Ambiguous => {
                    let Some(source) = self.mentioning_item(doc, at, owner) else {
                        continue;
                    };
                    let addresses = self.corpus.schema.mentions.addresses.as_deref();
                    let mut candidates: Vec<PathCandidate> = cands
                        .iter()
                        .zip(&targets)
                        .map(|(&c, t)| PathCandidate {
                            path: self.parsed.documents[c].path.clone(),
                            address: t.clone(),
                            link_command: (c != di).then(|| {
                                command(
                                    "plumb link",
                                    &[
                                        source.as_str(),
                                        addresses.unwrap_or(&self.placeholder),
                                        t.as_str(),
                                    ],
                                    "",
                                )
                            }),
                        })
                        .collect();
                    candidates.sort();
                    out.ambiguous_paths.push(AmbiguousPath {
                        path: doc.path.clone(),
                        line,
                        column,
                        source,
                        text: text.clone(),
                        candidates,
                    });
                    continue;
                }
            };
            let Some(source) = self.mentioning_item(doc, at, owner) else {
                continue;
            };
            out.hits.push(Hit {
                doc: di,
                block,
                at,
                line,
                column,
                source,
                target,
                kind: MentionKind::Path,
                text: text.clone(),
                selectors: if selected.is_some() {
                    markers()
                } else {
                    Vec::new()
                },
                other_candidates,
            });
        }
    }

    /// 012 FR-031: the corpus files with a usable, unambiguous ID whose path ends with the
    /// components of the written path `text` (011 FR-010's suffix rule: decoded, the leading `/`
    /// and `.` components dropped, `..` resolved or dropped), as document indices sorted by path;
    /// the mentioning file is not excluded.
    fn suffix_matches(&self, text: &str) -> Vec<usize> {
        let Some(d) = crate::path_resolution::decoded(text) else {
            return Vec::new();
        };
        self.suffix_hints
            .get_or_init(|| crate::hints::SuffixIndex::new(self.corpus_files.iter().copied()))
            .matches(&d, "")
            .into_iter()
            .filter_map(|p| {
                crate::work::lookup(self.paths.len());
                self.paths.get(p).copied()
            })
            .collect()
    }

    /// FR-012, FR-013: the item a path names in candidate document `di` (a document with a
    /// usable, unambiguous ID): its section when `fragment` is one of its unambiguous anchors,
    /// else the file.
    fn path_item(&self, di: usize, fragment: Option<&str>) -> Address {
        let id = self.parsed.documents[di]
            .id
            .as_ref()
            .expect("a path candidate has a usable ID");
        match fragment.filter(|f| {
            self.ids
                .get(id.as_str())
                .is_some_and(|e| e.anchors.contains(f))
        }) {
            Some(a) => Address::parse(&format!("{id}#{a}")).unwrap_or_else(|| Address::file(id)),
            None => Address::file(id),
        }
    }

    /// The best candidate starting at `p` of text block `block`: (end, kind, what it names).
    /// `at`: (token start, word start, an exact name starts with this non-token character,
    /// the previous character is a token character); `keys` the key candidates (numbering,
    /// end) at `p`.
    fn best_at<'s>(
        &'s self,
        di: usize,
        block: &crate::parse::markdown::TextBlock,
        p: usize,
        at: (bool, bool, bool, bool),
        keys: &[(usize, usize)],
        (word, matched): (&mut String, &mut Vec<(usize, &'s NameCand<'a>)>),
    ) -> Option<Best> {
        let text = block.text.as_str();
        let (token_start, word_start, punct, after_token) = at;
        let mut best: Option<Best> = None;
        let mut offer_cited = |end: usize, kind: MentionKind, cited: Cited| {
            if best
                .as_ref()
                .is_none_or(|(e, k, _)| end > *e || (end == *e && kind < *k))
            {
                best = Some((end, kind, cited));
            }
        };
        // 006 FR-033: the fourth candidate source (Address > Key > Name > Term at a tie).
        if !keys.is_empty()
            && let Some((end, cited)) = self.resolve_key(di, block, p, keys)
        {
            offer_cited(end, MentionKind::Key, cited);
        }
        let mut offer = |end: usize, kind: MentionKind, target: Address| {
            offer_cited(end, kind, Cited::Item(target));
        };
        let rest = &text[p..];
        // A name needs a token boundary after it only where its own last character is a
        // token character; otherwise that character is the boundary (lead decision on `§ 4`).
        let name_fits = |name: &str| {
            rest.starts_with(name)
                && (!name.ends_with(is_token_char)
                    || !rest[name.len()..].starts_with(is_token_char))
        };
        let token = if token_start { leading_token(rest) } else { "" };
        if token_start {
            crate::work::lookup(self.ids.len());
            if let Some((id, entry)) = self.ids.get_key_value(token) {
                let file_end = p + token.len();
                let anchor = text[file_end..]
                    .strip_prefix('#')
                    .map(leading_token)
                    .filter(|a| entry.anchors.contains(a));
                let file = Address::parse(id).expect("an ID is an address");
                // 006 US6 (contracts/syntax.md): `<id>@<key>` is one address when the entry
                // node exists (the longest key that is one, trailing dots read as punctuation).
                let entry_key = text[file_end..].strip_prefix('@').and_then(|r| {
                    let mut k = &r[..r
                        .find(|c: char| {
                            !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
                        })
                        .unwrap_or(r.len())];
                    loop {
                        if entry.entries.contains(k) {
                            return Some(k);
                        }
                        k = k.strip_suffix('.')?;
                    }
                });
                match (anchor, entry_key) {
                    (_, Some(k)) => offer(
                        file_end + 1 + k.len(),
                        MentionKind::Address,
                        Address::parse(&format!("{id}@{k}")).unwrap_or(file),
                    ),
                    (Some(a), None) => offer(
                        file_end + 1 + a.len(),
                        MentionKind::Address,
                        Address::parse(&format!("{id}#{a}")).unwrap_or(file),
                    ),
                    (None, None) => offer(file_end, MentionKind::Address, file),
                }
            }
        }
        if self.addresses_only {
            return best;
        }
        // FR-028: every name value matching here, exact and case-`ignore` alike, as (length,
        // value); per length, longest first, the in-scope carriers of all of them together
        // decide: one document is a mention, several are ambiguous (try a shorter length).
        matched.clear();
        if token_start {
            crate::work::lookup(self.names.len());
            for cand in self.names.get(token).into_iter().flatten() {
                crate::work::step(1);
                if name_fits(&cand.value) {
                    matched.push((cand.value.len(), cand));
                }
            }
        }
        let c = || rest.chars().next().expect("a character at p");
        if punct {
            crate::work::lookup(self.punct_names.len());
            for cand in self.punct_names.get(&c()).into_iter().flatten() {
                crate::work::step(1);
                if name_fits(&cand.value) {
                    matched.push((cand.value.len(), cand));
                }
            }
        }
        if !self.folded_first.is_empty()
            && let Some(l) = c().to_lowercase().next().map(final_sigma)
        {
            crate::work::lookup(self.folded_first.len());
            let bucket = self.folded_first.get(&l).map_or(&[][..], Vec::as_slice);
            // The bucket's values that can match here, tried in bucket order (only ties of equal
            // length could depend on it): the values starting with another character
            // ([`Self::folded_inner`]) and, unless a token character precedes (a value starting
            // with a token character needs a token boundary before it), the values whose
            // leading token starts the text's folded token ([`Self::folded_tokens`]).
            crate::work::lookup(self.folded_inner.len());
            let mut tried: Vec<usize> = self.folded_inner.get(&l).cloned().unwrap_or_default();
            if !after_token {
                word.clear();
                folded_token(rest, self.folded_token_max, word);
                for end in 1..=word.len() {
                    crate::work::lookup(self.folded_tokens.len());
                    if let Some(at) = self.folded_tokens.get(&word[..end]) {
                        tried.extend(at);
                    }
                }
                tried.sort_unstable();
            }
            for i in tried {
                crate::work::step(1);
                let cand = &bucket[i];
                if let Some(len) = self.folded_fits(rest, cand) {
                    matched.push((len, cand));
                }
            }
        }
        if matched.len() > 1 {
            matched.sort_by_key(|m| std::cmp::Reverse(m.0));
        }
        let mut i = 0;
        while i < matched.len() {
            let len = matched[i].0;
            let j = i + matched[i..].iter().take_while(|m| m.0 == len).count();
            let group = &matched[i..j];
            let resolved = self.resolve_names(di, group.iter().map(|m| m.1));
            // 012 FR-012 (research R4, review 012-us2-1): quietness is per value. A quiet value
            // competes at this length, consuming its text and reporting nothing, where one of its
            // own carriers is in scope for this document or carries the item the length
            // resolved to (ambiguous included). It then wins over every non-quiet value of the
            // same length, even one of the same item (a quiet `code` value and a non-quiet title
            // that name one merged section): nothing is reported for the text.
            let quiet = group.iter().any(|m| m.1.quiet) && {
                let item = resolved.as_ref().and_then(|a| self.item_of(a));
                group.iter().any(|m| {
                    m.1.quiet
                        && m.1.carriers.iter().any(|&(d, si, sec)| {
                            self.membership.contains(di, si) || item == Some((d, sec))
                        })
                })
            };
            if quiet {
                offer_cited(p + len, MentionKind::Name, Cited::Nothing);
                break;
            }
            if let Some(file) = resolved {
                offer_cited(p + len, MentionKind::Name, Cited::Item(file));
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
                for (term, doc, quiet) in cands {
                    crate::work::step(1);
                    if let Some(len) = match_term(rest, term)
                        && let Some(file) = self.parsed.documents[*doc].file_address()
                    {
                        if *quiet {
                            // 011 FR-024: competes and consumes its text as a term mention
                            // does, and is reported nowhere (no hit, so no marker is used).
                            offer_cited(p + len, MentionKind::Term, Cited::Nothing);
                        } else {
                            offer_cited(p + len, MentionKind::Term, Cited::Item(file));
                        }
                        break; // longest first
                    }
                }
            }
        }
        best
    }

    /// FR-028 (008 FR-031): the item that name values matching one occurrence name in
    /// mentioning document `di`: the only item of its candidate set (precomputed per scope
    /// group, [`NameRes`]); `None` when none or several (ambiguous for `di`).
    fn resolve_names<'c>(
        &self,
        di: usize,
        cands: impl Iterator<Item = &'c NameCand<'c>> + Clone,
    ) -> Option<Address> {
        // 008 FR-031: a value a section carries resolves by its precomputed sets (an exact
        // spelling's cover the folded value's carriers too).
        if let Some(res) = cands
            .clone()
            .filter_map(|c| c.res.as_deref().map(|r| (c.exact, r)))
            .max_by_key(|(exact, _)| *exact)
            .map(|(_, r)| r)
        {
            crate::work::step(1);
            return item_address(&self.parsed.documents, res.get(&self.groups, di)?);
        }
        // No section carrier: 0.1.4's rule (the only document in scope).
        let mut found: Option<usize> = None;
        for &(doc, si, _) in cands.flat_map(|c| &c.carriers) {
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
    fn folded_fits(&self, rest: &str, cand: &NameCand<'_>) -> Option<usize> {
        let len = match_folded(rest, &cand.value)?;
        (!cand.value.ends_with(is_token_char) || !rest[len..].starts_with(is_token_char))
            .then_some(len)
    }

    /// The occurrences in document `di` only.
    fn scan_doc_hits(&self, di: usize) -> Vec<Hit> {
        self.scan_doc(di).hits
    }

    /// Everything the scanner finds in document `di` only.
    fn scan_doc(&self, di: usize) -> Scan {
        self.scan_doc_parts(di, Parts::ALL)
    }

    /// What the scanner finds in document `di` only, in the given parts of the scan. Each part
    /// finds exactly what it finds in the whole scan ([`Parts`]).
    fn scan_doc_parts(&self, di: usize, parts: Parts) -> Scan {
        let mut out = Scan::default();
        let doc = &self.parsed.documents[di];
        if let Some(content) = self.corpus.files().get(&doc.path) {
            self.scan_document(di, content, parts, &mut out);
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
        let mut out = Vec::new();
        self.inbound_scans(targets, |_, found| {
            out.extend(found.hits.into_iter().filter(|h| {
                crate::work::lookup(targets.len());
                targets.contains(&h.target)
            }));
        });
        out
    }

    /// The scan of every document [`Self::inbound_hits`]' prefilter keeps for `targets` (in
    /// document order), given to `f`: a superset of the documents holding an occurrence whose
    /// target is one of `targets`, or an ambiguous path with a candidate there, or an ambiguous
    /// key with a definition in a target document.
    fn inbound_scans(&self, targets: &BTreeSet<Address>, mut f: impl FnMut(usize, Scan)) {
        let target_docs: BTreeSet<usize> = targets.iter().filter_map(|t| self.doc_of(t)).collect();
        if target_docs.is_empty() {
            return;
        }
        let mut needles: BTreeSet<&str> = BTreeSet::new();
        let mut lower_needles: BTreeSet<String> = BTreeSet::new();
        for cands in self.names.values().chain(self.punct_names.values()) {
            for cand in cands {
                crate::work::step(1);
                if cand.may_name(&target_docs) {
                    needles.insert(&cand.value);
                }
            }
        }
        // 006: a case-`ignore` name (folded), by its first chunk. [`match_folded`] compares
        // the value to the text's characters lowercased one by one (`ς` read as `σ`, as
        // [`fold_lower`] reads the text) and a space of the value to a whitespace run, so a
        // text the value matches in contains the first chunk in its [`fold_lower`] form and the
        // whole value in that form with whitespace runs read as one space ([`fold_ws`]).
        let mut folded_values: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for cands in self.folded_first.values() {
            for cand in cands {
                crate::work::step(1);
                if cand.may_name(&target_docs)
                    && let Some(first) = cand.value.split(' ').next()
                {
                    folded_values.entry(first).or_default().insert(&cand.value);
                }
            }
        }
        for (first, cands) in &self.terms {
            crate::work::step(1);
            if cands.iter().any(|(_, d, _)| target_docs.contains(d)) {
                lower_needles.insert(fold_lower(first));
            }
        }
        // 006, 008 FR-001: a path source can resolve to a target only when its decoded last
        // segment is the target's file name (readings change directories only).
        let mut file_names: BTreeSet<&str> = BTreeSet::new();
        for d in &target_docs {
            let doc = &self.parsed.documents[*d];
            if let Some(id) = &doc.id {
                needles.insert(id.as_str());
            }
            let p = doc.path.as_str();
            file_names.insert(p.rsplit('/').next().unwrap_or(p));
        }
        // 006: a `key` mention of a target needs a definition in a target document; the
        // numbering's unanchored pattern must then match the block text of a document it
        // applies to (the scanner finds every key start with that same pattern).
        let key_nums: Vec<usize> = (0..self.numberings.len())
            .filter(|&k| {
                let name = &self.numberings[k].numbering.name;
                self.keys.defs.iter().any(|((n, _), defs)| {
                    crate::work::step(1);
                    n == name && defs.iter().any(|d| target_docs.contains(&d.doc))
                })
            })
            .collect();
        let code_spans = self.corpus.schema.mentions.code_spans;
        for (i, doc) in self.parsed.documents.iter().enumerate() {
            crate::work::step(1);
            let named = |p: &str| {
                crate::work::lookup(file_names.len());
                crate::path_resolution::file_name(p)
                    .is_some_and(|n| file_names.contains(n.as_ref()))
            };
            let names_in = |text: &str| {
                needles.iter().any(|n| text.contains(n))
                    || ((!lower_needles.is_empty() || !folded_values.is_empty()) && {
                        let lower = fold_lower(text);
                        let mut spaced: Option<String> = None;
                        lower_needles.iter().any(|n| lower.contains(n.as_str()))
                            || folded_values.iter().any(|(first, values)| {
                                lower.contains(first) && {
                                    let spaced = spaced.get_or_insert_with(|| fold_ws(&lower));
                                    values.iter().any(|v| spaced.contains(v))
                                }
                            })
                    })
            };
            // 008 FR-033: with `code_spans`, a span's content is matched like block text.
            let spans: &[crate::parse::markdown::CodeSpan] =
                if code_spans { &doc.code_spans } else { &[] };
            let hit = doc.text_blocks.iter().any(|b| {
                crate::work::step(1);
                names_in(&b.text)
            }) || doc.code_spans.iter().any(|s| named(&s.text))
                || doc.link_dests.iter().any(|l| named(&l.dest))
                || spans.iter().any(|s| names_in(&s.text))
                || key_nums.iter().any(|&k| {
                    self.numbering_applies(i, k)
                        && (doc.text_blocks.iter().any(|b| {
                            crate::work::step(1);
                            self.numberings[k].matcher.may_contain(&b.text)
                        }) || spans
                            .iter()
                            .any(|s| self.numberings[k].matcher.may_contain(&s.text)))
                });
            if !hit {
                continue;
            }
            let Some(content) = self.corpus.files().get(&doc.path) else {
                continue;
            };
            let mut found = Scan::default();
            self.scan_document(i, content, Parts::ALL, &mut found);
            f(i, found);
        }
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
        } else if source.is_entry() {
            chain.extend(doc.containers(source));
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

    /// The index in [`Self::markers`] of the `j`th inline marker of block `bi` of document `di`.
    fn marker_index(&self, di: usize, bi: usize, j: usize) -> usize {
        self.parsed.documents[di].text_blocks[..bi]
            .iter()
            .map(|b| b.inline_markers.len())
            .sum::<usize>()
            + j
    }

    /// Decide the status of every occurrence of document `di` and render the suggestions.
    /// Returns the mentions (in `hits` order) and, per marker of the document (in
    /// [`Self::markers`] order), `None` when it covers no occurrence, else whether it covers
    /// one that is not linked.
    fn classify_doc(&self, di: usize, hits: &[Hit]) -> (Vec<Mention>, Vec<Option<bool>>) {
        let doc = &self.parsed.documents[di];
        let (statuses, used) = self.statuses_doc(di, hits);
        let out = hits
            .iter()
            .zip(statuses)
            .map(|(h, status)| self.mention(doc, h, status))
            .collect();
        (out, used)
    }

    /// [`Self::classify_doc`] without rendering: the status of every occurrence (in `hits`
    /// order) and the per-marker flags.
    fn statuses_doc(&self, di: usize, hits: &[Hit]) -> (Vec<MentionStatus>, Vec<Option<bool>>) {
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
            // 008 FR-003: a marker that selected this path's candidate is used.
            for &j in &h.selectors {
                used[self.marker_index(di, h.block, j)] = Some(true);
            }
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
            } else if self.applies_any(di, &h.source, RecordTarget::Node(&h.target), &h.text) {
                MentionStatus::Dismissed
            } else {
                MentionStatus::Unlinked
            };
            out.push(status);
        }
        (out, used)
    }

    /// The output form of an occurrence with its status and suggestions.
    fn mention(&self, doc: &Document, h: &Hit, status: MentionStatus) -> Mention {
        let config = &self.corpus.schema.mentions;
        let ref_type = match h.kind {
            MentionKind::Address | MentionKind::Key | MentionKind::Name | MentionKind::Path => {
                config.addresses.clone()
            }
            MentionKind::Term => config.terms.clone(),
        };
        // 012 FR-045: no `link` command or marker for a mention in a generated file.
        let generated = self.corpus.is_generated(&doc.path);
        let link_command = (!generated).then(|| {
            command(
                "plumb link",
                &[
                    h.source.as_str(),
                    ref_type.as_deref().unwrap_or(&self.placeholder),
                    h.target.as_str(),
                ],
                "",
            )
        });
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
            other_candidates: h.other_candidates.clone(),
            generated,
            marker: (!generated).then(|| format!("<!-- plumb:mention {} -->", h.target)),
            notlink_command: {
                let mut c = command(
                    "plumb notlink",
                    &[h.source.as_str(), h.target.as_str()],
                    " --text ",
                );
                push_shell_word(&mut c, &h.text);
                c.push_str(" --reason '<why it is not a link>'");
                c
            },
        }
    }

    /// The unused markers of document `di` (with their source offsets), given the `used`
    /// flags of [`Self::classify_doc`] over every occurrence of the document.
    fn unused(
        &self,
        di: usize,
        used: &[Option<bool>],
        block_paths: &BTreeMap<usize, Vec<BlockPath>>,
    ) -> Vec<(UnusedMarker, usize)> {
        let doc = &self.parsed.documents[di];
        self.markers(di)
            .into_iter()
            .zip(used)
            .filter_map(|((m, block), u)| {
                let mut paths = Vec::new();
                let reason = match (self.resolve_marker(m), u) {
                    (Err(r), _) => r,
                    (Ok(node), None) => {
                        // 012 FR-033: in a block with a path occurrence, a marker whose node's
                        // document is no candidate and no suffix match of any of them.
                        let bps = block.and_then(|b| block_paths.get(&b));
                        let named = self.doc_of(&node);
                        match bps {
                            Some(bps)
                                if !bps
                                    .iter()
                                    .any(|bp| named.is_some_and(|d| bp.files.contains(&d))) =>
                            {
                                paths = bps
                                    .iter()
                                    .map(|bp| {
                                        let mut candidates: Vec<RelPath> = bp
                                            .candidates
                                            .iter()
                                            .map(|&c| self.parsed.documents[c].path.clone())
                                            .collect();
                                        candidates.sort();
                                        MarkerPath {
                                            text: bp.text.clone(),
                                            candidates,
                                        }
                                    })
                                    .collect();
                                UnusedReason::NotACandidate
                            }
                            _ => UnusedReason::CoversNothing,
                        }
                    }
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
                        paths,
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
        let mut undefined = Vec::new();
        let mut ambiguous = Vec::new();
        let mut ambiguous_paths = Vec::new();
        let mut unresolved_paths = Vec::new();
        let mut local_keys = Vec::new();
        for di in 0..self.parsed.documents.len() {
            let mut scan = self.scan_doc(di);
            local_keys.extend(
                self.local_keys_of(di, &scan.shadowed)
                    .into_iter()
                    .map(|k| (k, di)),
            );
            unresolved_paths.extend(std::mem::take(&mut scan.unresolved));
            let (ms, mut used) = self.classify_doc(di, &scan.hits);
            for &(bi, j) in &scan.self_selected {
                used[self.marker_index(di, bi, j)] = Some(true);
            }
            ambiguous_paths.extend(scan.ambiguous_paths.into_iter().map(|a| (a, di)));
            mentions.extend(ms.into_iter().map(|m| (m, di)));
            unused.extend(self.unused(di, &used, &scan.block_paths));
            undefined.extend(
                scan.undefined
                    .iter()
                    .map(|u| (self.undefined_citation(u), di)),
            );
            ambiguous.extend(scan.ambiguous);
        }
        mentions.sort_by(|(a, _), (b, _)| key(a).cmp(&key(b)));
        unused.sort();
        undefined.sort_by(|(a, _), (b, _)| undefined_key(a).cmp(&undefined_key(b)));
        ambiguous.sort();
        ambiguous.dedup();
        ambiguous_paths.sort();
        local_keys
            .sort_by(|(a, _), (b, _)| (&a.path, a.line, &a.key).cmp(&(&b.path, b.line, &b.key)));
        Everything {
            mentions,
            unused,
            undefined,
            ambiguous,
            ambiguous_paths,
            unresolved_paths,
            local_keys,
        }
    }

    /// Validation's strict checks in one pass (006 FR-034, 008 FR-014, FR-025), each sorted:
    /// the undefined citations of numberings with `undefined = "finding"` (documents in scope of
    /// such a numbering or bound to it), the ambiguous key occurrences with a candidate of a
    /// numbering with `ambiguous = "finding"` (documents where such a numbering is read) and,
    /// with `unresolved_paths = "finding"`, every unresolved and ambiguous path. Each document
    /// is scanned once, in the parts its checks read ([`Parts`]): the text part only where a
    /// key check applies, the path part only for strict paths.
    fn strict_findings(&self) -> StrictFindings {
        let rule = |f: fn(&crate::schema::Numbering) -> bool| -> Vec<usize> {
            (0..self.numberings.len())
                .filter(|&k| f(self.numberings[k].numbering))
                .collect()
        };
        let undefined = rule(|n| n.undefined == UndefinedRule::Finding);
        let ambiguous = rule(|n| n.ambiguous == AmbiguousRule::Finding);
        let paths = self.strict_paths;
        let mut out = StrictFindings::default();
        for di in 0..self.parsed.documents.len() {
            crate::work::step(1);
            let u = undefined
                .iter()
                .any(|&k| self.num_membership.contains(di, k) || self.bindings.binds_doc(k, di));
            let a = ambiguous.iter().any(|&k| self.numbering_applies(di, k));
            if !(u || a || paths) {
                continue;
            }
            let scan = self.scan_doc_parts(
                di,
                Parts {
                    text: u || a,
                    paths,
                },
            );
            if u {
                out.undefined.extend(
                    scan.undefined
                        .iter()
                        .filter(|x| undefined.contains(&x.numbering))
                        .map(|x| self.undefined_citation(x)),
                );
            }
            if a {
                out.ambiguous.extend(scan.strict_ambiguous);
            }
            if paths {
                out.unresolved_paths
                    .extend(scan.unresolved.iter().map(|x| self.unresolved_path(x)));
                out.ambiguous_paths.extend(scan.ambiguous_paths);
            }
        }
        out.undefined
            .sort_by(|a, b| undefined_key(a).cmp(&undefined_key(b)));
        out.ambiguous.sort();
        out.unresolved_paths.sort();
        out.ambiguous_paths.sort();
        out
    }
}

struct Everything {
    mentions: Vec<(Mention, usize)>,
    unused: Vec<(UnusedMarker, usize)>,
    /// 006: every undefined citation with its document index, sorted.
    undefined: Vec<(UndefinedCitation, usize)>,
    /// 006: every ambiguous key, sorted, each once.
    ambiguous: Vec<AmbiguousKey>,
    /// 008: every ambiguous path with its document index, sorted.
    ambiguous_paths: Vec<(AmbiguousPath, usize)>,
    /// 008: every unresolved path as found (its document in [`PathHit::doc`]), unsorted; the
    /// output form, with its hint, is built only where it is listed
    /// ([`MentionIndex::unresolved_listing`]).
    unresolved_paths: Vec<PathHit>,
    /// 012 FR-023: every local key with its document index, sorted.
    local_keys: Vec<(LocalKey, usize)>,
}

fn undefined_key(u: &UndefinedCitation) -> (&RelPath, u32, u32, &str) {
    (&u.path, u.line, u.column, u.numbering.as_str())
}

/// 012 research R2: one document's part of the mention state, each list in its
/// `plumb mentions --all` form (unused markers with their source offsets, ambiguous keys as
/// the document's scan finds them), and the keys of the records its dismissed occurrences use.
#[derive(Clone, Debug, Default)]
pub(crate) struct DocPart {
    pub(crate) entries: Vec<Mention>,
    pub(crate) undefined: Vec<UndefinedCitation>,
    pub(crate) unresolved_paths: Vec<UnresolvedPath>,
    pub(crate) ambiguous_paths: Vec<AmbiguousPath>,
    pub(crate) ambiguous_keys: Vec<AmbiguousKey>,
    pub(crate) unused_markers: Vec<(UnusedMarker, usize)>,
    pub(crate) used_records: BTreeSet<crate::notlinks::OwnedKey>,
    pub(crate) local_keys: Vec<LocalKey>,
}

impl MentionIndex<'_> {
    /// 012 research R2: document `di`'s part of the state [`mentions`] lists with `all`
    /// (exactly what [`Self::everything`] and [`mentions`] derive from the document); `scan` is
    /// the document's scan by this index when one was already made ([`Self::inbound_documents`]),
    /// so it is not scanned again.
    pub(crate) fn doc_part(&self, di: usize, scan: Option<Scan>) -> DocPart {
        let doc = &self.parsed.documents[di];
        let scan = scan.unwrap_or_else(|| self.scan_doc(di));
        let (entries, mut used) = self.classify_doc(di, &scan.hits);
        for &(bi, j) in &scan.self_selected {
            used[self.marker_index(di, bi, j)] = Some(true);
        }
        let unused_markers = self
            .unused(di, &used, &scan.block_paths)
            .into_iter()
            .filter(|(_, at)| {
                self.mentioning_item(doc, *at, innermost(doc, *at))
                    .is_some()
            })
            .collect();
        let undefined: Vec<UndefinedCitation> = scan
            .undefined
            .iter()
            .map(|u| self.undefined_citation(u))
            .collect();
        let mut used_records = BTreeSet::new();
        self.used_by_occurrences(
            entries.iter().map(|m| (m, di)),
            undefined.iter().map(|u| (u, di)),
            scan.unresolved.iter(),
            &mut used_records,
        );
        DocPart {
            local_keys: self.local_keys_of(di, &scan.shadowed),
            unresolved_paths: self.unresolved_listing(scan.unresolved.iter()),
            entries,
            undefined,
            ambiguous_paths: scan.ambiguous_paths,
            ambiguous_keys: scan.ambiguous,
            unused_markers,
            used_records,
        }
    }

    /// 012 research R2 step 1: the documents holding an occurrence whose target is one of
    /// `targets`, an ambiguous path with a candidate among them, or an ambiguous key with a
    /// definition among them; with the scans of those documents (each [`Self::scan_doc`]'s
    /// result), for [`Self::doc_part`].
    pub(crate) fn inbound_documents(
        &self,
        targets: &BTreeSet<Address>,
    ) -> (BTreeSet<usize>, BTreeMap<usize, Scan>) {
        let mut out = BTreeSet::new();
        let mut scans = BTreeMap::new();
        self.inbound_scans(targets, |di, found| {
            let hit = found.hits.iter().any(|h| targets.contains(&h.target))
                || found
                    .ambiguous_paths
                    .iter()
                    .any(|a| a.candidates.iter().any(|c| targets.contains(&c.address)))
                || found
                    .ambiguous
                    .iter()
                    .any(|k| k.definitions.iter().any(|d| targets.contains(d)));
            if hit {
                out.insert(di);
                scans.insert(di, found);
            }
        });
        (out, scans)
    }

    /// 012 research R2 step 2: the ambiguous keys document `di`'s scan finds.
    pub(crate) fn ambiguous_keys_in(&self, di: usize) -> Vec<AmbiguousKey> {
        self.scan_doc(di).ambiguous
    }

    /// 012 research R2 step 1: whether document `di`'s text blocks (and, with `code_spans`, its
    /// code spans) may contain `text`, read through [`fold_lower`] with whitespace runs as one
    /// space (a superset of where a name with that value can match, under either case rule).
    pub(crate) fn may_contain(&self, di: usize, text: &str) -> bool {
        let needle = fold_ws(&fold_lower(text));
        let doc = &self.parsed.documents[di];
        let spans: &[crate::parse::markdown::CodeSpan] = if self.corpus.schema.mentions.code_spans {
            &doc.code_spans
        } else {
            &[]
        };
        doc.text_blocks
            .iter()
            .map(|b| b.text.as_str())
            .chain(spans.iter().map(|s| s.text.as_str()))
            .any(|x| {
                crate::work::step(1);
                fold_ws(&fold_lower(x)).contains(&needle)
            })
    }

    /// 012 research R2 step 2: whether document `di`'s text blocks (or code spans) contain
    /// `key` as written, or folded (any case).
    pub(crate) fn may_cite(&self, di: usize, key: &str) -> bool {
        let lower = fold_lower(key);
        let doc = &self.parsed.documents[di];
        doc.text_blocks
            .iter()
            .map(|b| b.text.as_str())
            .chain(doc.code_spans.iter().map(|s| s.text.as_str()))
            .any(|x| x.contains(key) || fold_lower(x).contains(&lower))
    }

    /// 012 research R2: the records of `plumb.notlinks` unused by `used`, as [`mentions`]
    /// lists them, whose `from` names a document in `docs`.
    pub(crate) fn unused_records_in(
        &self,
        used: &BTreeSet<crate::notlinks::OwnedKey>,
        docs: &BTreeSet<usize>,
    ) -> Vec<crate::notlinks::UnusedNotlink> {
        crate::notlinks::unused(self.corpus, used)
            .into_iter()
            .filter(|u| {
                Address::parse(&u.from)
                    .and_then(|f| self.doc_of(&f))
                    .is_some_and(|d| docs.contains(&d))
            })
            .collect()
    }
}

/// 012 FR-002 (research R1): the keys of the records by which at least one occurrence of `e`
/// is dismissed (the record applies and the occurrence is `dismissed`); replaces 006's keys of
/// the dismissed occurrences.
fn used_in(index: &MentionIndex<'_>, e: &Everything) -> BTreeSet<crate::notlinks::OwnedKey> {
    let mut used = BTreeSet::new();
    index.used_by_occurrences(
        e.mentions.iter().map(|(m, di)| (m, *di)),
        e.undefined.iter().map(|(u, di)| (u, *di)),
        e.unresolved_paths.iter(),
        &mut used,
    );
    used
}

impl MentionIndex<'_> {
    /// 012 FR-002: add to `used` the keys of the records applying to the dismissed occurrences
    /// given (mentions and undefined citations with their document index, unresolved paths).
    fn used_by_occurrences<'m>(
        &self,
        mentions: impl Iterator<Item = (&'m Mention, usize)>,
        undefined: impl Iterator<Item = (&'m UndefinedCitation, usize)>,
        paths: impl Iterator<Item = &'m PathHit>,
        used: &mut BTreeSet<crate::notlinks::OwnedKey>,
    ) {
        if self.records.is_empty() {
            return;
        }
        for (m, di) in mentions.filter(|(m, _)| m.status == MentionStatus::Dismissed) {
            let target = RecordTarget::Node(&m.target);
            used.extend(
                self.applying(di, &m.source, target, &m.text)
                    .map(|r| r.key.clone()),
            );
        }
        for (u, di) in undefined.filter(|(u, _)| u.status == CitationStatus::Dismissed) {
            let to = format!("{}:{}", u.numbering, u.key);
            let target = RecordTarget::Literal(&to);
            used.extend(
                self.applying(di, &u.source, target, &u.text)
                    .map(|r| r.key.clone()),
            );
        }
        for u in paths.filter(|u| self.path_status(u) == CitationStatus::Dismissed) {
            let target = RecordTarget::Literal(crate::notlinks::PATH_TARGET);
            used.extend(
                self.applying(u.doc, &u.source, target, &u.text)
                    .map(|r| r.key.clone()),
            );
        }
    }
}

/// 006 data-model.md suggestion key of an undefined citation: (source, `<numbering>:<key>`,
/// text).
pub fn citation_key(u: &UndefinedCitation) -> crate::notlinks::OwnedKey {
    (
        u.source.as_str().to_string(),
        format!("{}:{}", u.numbering, u.key),
        u.text.clone(),
    )
}

/// 008 FR-013: the not-a-link key of an unresolved path: (source, `path:`, text).
pub fn path_key(u: &UnresolvedPath) -> crate::notlinks::OwnedKey {
    (
        u.source.as_str().to_string(),
        crate::notlinks::PATH_TARGET.to_string(),
        u.text.clone(),
    )
}

/// Validation's strict checks (006 FR-034, 008 FR-014, FR-025): what `citation.undefined`,
/// `citation.ambiguous`, `path.unresolved` and `path.ambiguous` report, each sorted.
#[derive(Clone, Debug, Default)]
pub struct StrictFindings {
    /// The undefined citations of numberings with `undefined = "finding"`.
    pub undefined: Vec<UndefinedCitation>,
    /// The ambiguous key occurrences with a candidate of a numbering with `ambiguous =
    /// "finding"`.
    pub ambiguous: Vec<StrictAmbiguous>,
    /// With `unresolved_paths = "finding"`: every unresolved path.
    pub unresolved_paths: Vec<UnresolvedPath>,
    /// With `unresolved_paths = "finding"`: every ambiguous path (self tie).
    pub ambiguous_paths: Vec<AmbiguousPath>,
}

/// Validation's strict checks ([`StrictFindings`]) with one index and one scan per document,
/// of the parts the checks read. The index carries the name sources and terms only when a
/// check reads them: a key check (names compete with keys at a position, 006 FR-033) or strict
/// paths with `code_spans` (a code span matched as a whole is no unresolved path, FR-033).
/// Never reads `plumb.notlinks`. Empty without a strict rule.
pub fn strict_findings(corpus: &Corpus, parsed: &Parsed) -> StrictFindings {
    let schema = &corpus.schema;
    let keys = schema
        .numberings
        .values()
        .any(|n| n.undefined == UndefinedRule::Finding || n.ambiguous == AmbiguousRule::Finding);
    let paths = schema.mentions.unresolved_paths == crate::schema::PathRule::Finding;
    if !keys && !paths {
        return StrictFindings::default();
    }
    let mut index = MentionIndex::build(corpus, parsed, keys || schema.mentions.code_spans);
    index.records = RecordIndex::default();
    index.strict_findings()
}

/// 012 FR-002: the keys of the records of `plumb.notlinks` by which a current occurrence is
/// dismissed (`unused_notlinks` lists the others; `notlink --prune` keeps exactly these).
pub fn used_records(corpus: &Corpus, parsed: &Parsed) -> BTreeSet<crate::notlinks::OwnedKey> {
    let index = MentionIndex::new(corpus, parsed);
    used_in(&index, &index.everything())
}

/// 012 FR-003: the state of an occurrence a record `(from, to, text)` would apply to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Covered {
    /// An undefined citation of a numbering with `undefined = "finding"` (006 FR-035): never
    /// dismissed.
    Strict,
    /// An unlinked mention, an open undefined citation or an open unresolved path.
    Open,
    Dismissed,
    /// A linked or marked mention.
    Settled,
}

/// 012 FR-003 (research R1): the states of every current occurrence the record with key
/// `(from, to, text)` would apply to (FR-001: `from` contains the mentioning item, `to` contains
/// the mentioned item or equals the `<numbering>:<key>` or `path:` target, the text is equal).
/// Scans only the document of `from`, the only one that can hold such occurrences.
pub fn covered_statuses(
    corpus: &Corpus,
    parsed: &Parsed,
    key: &crate::notlinks::OwnedKey,
) -> Vec<Covered> {
    let index = MentionIndex::new(corpus, parsed);
    let record = Record::new(key.clone());
    let Some(di) = record.from.as_ref().and_then(|f| index.doc_of(f)) else {
        return Vec::new();
    };
    let scan = index.scan_doc(di);
    let mut out = Vec::new();
    let (statuses, _) = index.statuses_doc(di, &scan.hits);
    for (h, status) in scan.hits.iter().zip(statuses) {
        if index.record_applies(
            &record,
            di,
            &h.source,
            RecordTarget::Node(&h.target),
            &h.text,
        ) {
            out.push(match status {
                MentionStatus::Unlinked => Covered::Open,
                MentionStatus::Dismissed => Covered::Dismissed,
                MentionStatus::Linked | MentionStatus::Marked => Covered::Settled,
            });
        }
    }
    for u in &scan.undefined {
        let n = index.numberings[u.numbering].numbering;
        let to = format!("{}:{}", n.name, u.text);
        if index.record_applies(&record, di, &u.source, RecordTarget::Literal(&to), &u.text) {
            out.push(if n.undefined == UndefinedRule::Finding {
                Covered::Strict
            } else {
                match index.undefined_status(u, &to) {
                    CitationStatus::Open => Covered::Open,
                    CitationStatus::Dismissed => Covered::Dismissed,
                }
            });
        }
    }
    for u in &scan.unresolved {
        let target = RecordTarget::Literal(crate::notlinks::PATH_TARGET);
        if index.record_applies(&record, di, &u.source, target, &u.text) {
            out.push(match index.path_status(u) {
                CitationStatus::Open => Covered::Open,
                CitationStatus::Dismissed => Covered::Dismissed,
            });
        }
    }
    out.sort();
    out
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

/// `s` with every run of whitespace read as one space (the spaces of a folded name value,
/// [`fold_name`], match whitespace runs: [`match_folded`]).
fn fold_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !ws {
                out.push(' ');
            }
            ws = true;
        } else {
            out.push(c);
            ws = false;
        }
    }
    out
}

/// 008 US1: [`crate::path_resolution::resolve_path`] (moved there; the nearest-ranked candidate).
pub use crate::path_resolution::resolve_path;

/// The 1-based line and column (in Unicode scalar values) of source offset `at` in `content`.
fn position(lines: &mut Option<LineIndex>, content: &str, at: usize) -> (u32, u32) {
    let line = lines
        .get_or_insert_with(|| LineIndex::new(content))
        .line(at);
    let line_start = content[..at].rfind('\n').map_or(0, |i| i + 1);
    (line, content[line_start..at].chars().count() as u32 + 1)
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

/// Every mention of the corpus with its status and every undefined citation, each sorted (one
/// scan; the review's suggestion states, 006 FR-043).
pub fn all_with_undefined(
    corpus: &Corpus,
    parsed: &Parsed,
) -> (Vec<Mention>, Vec<UndefinedCitation>) {
    let e = MentionIndex::new(corpus, parsed).everything();
    (
        e.mentions.into_iter().map(|(m, _)| m).collect(),
        e.undefined.into_iter().map(|(u, _)| u).collect(),
    )
}

/// [`all_with_undefined`] plus every unresolved path (one scan; the review's suggestion states,
/// 006 FR-043, 008 FR-013).
pub fn all_suggestions(
    corpus: &Corpus,
    parsed: &Parsed,
) -> (Vec<Mention>, Vec<UndefinedCitation>, Vec<UnresolvedPath>) {
    let index = MentionIndex::new(corpus, parsed);
    let e = index.everything();
    (
        e.mentions.into_iter().map(|(m, _)| m).collect(),
        e.undefined.into_iter().map(|(u, _)| u).collect(),
        index.unresolved_listing(e.unresolved_paths.iter()),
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
            quiet_terms: config.quiet_terms.clone(),
            quiet_names: config.quiet_names.clone(),
        },
        graph_findings: crate::impact::dropped_declarations(corpus, &parsed),
        refused: None,
        unused_notlinks: Vec::new(),
        notlinks_problems: crate::notlinks::corpus_problems(corpus),
        undefined: Vec::new(),
        ambiguous_keys: Vec::new(),
        ambiguous_paths: Vec::new(),
        unresolved_paths: Vec::new(),
        common_terms: Vec::new(),
        common_names: Vec::new(),
        local_keys: Vec::new(),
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
        crate::notlinks::unused(corpus, &used_in(&index, &everything))
    } else {
        Vec::new()
    };
    // 011 FR-020, FR-023 (research R4): per term (normalized, declaring document), the documents
    // holding an open mention of it and the number of those mentions, over the whole corpus;
    // and the terms with an open mention in the scope.
    let mut term_counts: BTreeMap<(String, usize), (BTreeSet<usize>, usize)> = BTreeMap::new();
    let mut terms_in_scope: BTreeSet<(String, usize)> = BTreeSet::new();
    // 012 FR-011 (research R4): the same per (mentioned item, carried value, name source).
    let mut name_counts: NameCounts = BTreeMap::new();
    let mut names_in_scope: BTreeSet<(Address, String, usize)> = BTreeSet::new();
    for (m, di) in everything.mentions {
        let scoped = in_scope(di, &m.source);
        if m.kind == MentionKind::Name
            && m.status == MentionStatus::Unlinked
            && let Some((value, si)) = index.carried_of(&m)
        {
            let key = (m.target.clone(), value, si);
            let (docs, count) = name_counts.entry(key.clone()).or_default();
            docs.insert(di);
            *count += 1;
            if scoped {
                names_in_scope.insert(key);
            }
        }
        if m.kind == MentionKind::Term
            && m.status == MentionStatus::Unlinked
            && let Some(td) = index.doc_of(&m.target)
        {
            let key = (normalize_term(&m.text), td);
            let (docs, count) = term_counts.entry(key.clone()).or_default();
            docs.insert(di);
            *count += 1;
            if scoped {
                terms_in_scope.insert(key);
            }
        }
        if !scoped {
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
    // 006 FR-036: undefined citations in the scope, counted independently of `all`.
    for (u, di) in everything.undefined {
        if !in_scope(di, &u.source) {
            continue;
        }
        match u.status {
            CitationStatus::Open => result.counts.undefined += 1,
            CitationStatus::Dismissed => result.counts.undefined_dismissed += 1,
        }
        if req.all || u.status == CitationStatus::Open {
            result.undefined.push(u);
        }
    }
    result.ambiguous_keys = everything.ambiguous;
    // 008 FR-005: ambiguous paths in the scope (by mentioning item), in every listing mode.
    for (a, di) in everything.ambiguous_paths {
        if in_scope(di, &a.source) {
            result.counts.ambiguous_paths += 1;
            result.ambiguous_paths.push(a);
        }
    }
    // 008 FR-012: unresolved paths in the scope (by mentioning item), counted independently of
    // `all`; the dismissed ones listed only with `all`.
    let mut listed = Vec::new();
    for u in &everything.unresolved_paths {
        if !in_scope(u.doc, &u.source) {
            continue;
        }
        let status = index.path_status(u);
        match status {
            CitationStatus::Open => result.counts.unresolved_paths += 1,
            CitationStatus::Dismissed => result.counts.unresolved_dismissed += 1,
        }
        if req.all || status == CitationStatus::Open {
            listed.push(u);
        }
    }
    result.unresolved_paths = index.unresolved_listing(listed.into_iter());
    // 012 FR-023: local keys narrowed by document (a narrowing target's document), every mode.
    for (k, di) in everything.local_keys {
        let doc = &parsed.documents[di];
        let keep = touched.as_ref().is_none_or(|t| t.contains(&doc.path))
            && (narrow.is_empty() || narrow.iter().any(|n| index.doc_of(n) == Some(di)));
        if keep {
            result.local_keys.push(k);
        }
    }
    result.common_terms = common_terms(&parsed, index.ids.len(), term_counts, &terms_in_scope);
    result.common_names = common_names(&index, name_counts, &names_in_scope);
    // 003 FR-009: unused markers with `all`; 012 FR-033: `not-a-candidate` ones in every mode.
    let listed_unused: Vec<(UnusedMarker, usize)> = everything
        .unused
        .into_iter()
        .filter(|(u, _)| req.all || u.reason == UnusedReason::NotACandidate)
        .collect();
    if !listed_unused.is_empty() {
        let by_path: BTreeMap<&RelPath, usize> = parsed
            .documents
            .iter()
            .enumerate()
            .map(|(i, d)| (&d.path, i))
            .collect();
        for (u, at) in listed_unused {
            crate::work::lookup(by_path.len());
            let Some(&di) = by_path.get(&u.path) else {
                continue;
            };
            let doc = &parsed.documents[di];
            let Some(item) = index.mentioning_item(doc, at, innermost(doc, at)) else {
                continue;
            };
            if in_scope(di, &item) {
                result.unused_markers.push(u);
            }
        }
    }
    if req.all {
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

/// 011 FR-020, FR-021 (research R4): the common terms among `counts` (per (normalized term,
/// declaring document): the documents with an open mention and the mention count, whole corpus):
/// D² > N with N = `scanned`, listed when in `in_scope`, sorted by (D descending, term).
fn common_terms(
    parsed: &Parsed,
    scanned: usize,
    counts: BTreeMap<(String, usize), (BTreeSet<usize>, usize)>,
    in_scope: &BTreeSet<(String, usize)>,
) -> Vec<CommonTerm> {
    let common: Vec<_> = counts
        .into_iter()
        .filter(|(key, (docs, _))| docs.len() * docs.len() > scanned && in_scope.contains(key))
        .collect();
    if common.is_empty() {
        return Vec::new();
    }
    let spellings = crate::validate::terms::declared_spellings(&parsed.documents);
    let mut out: Vec<CommonTerm> = common
        .into_iter()
        .filter_map(|((term, doc), (docs, mentions))| {
            Some(CommonTerm {
                term: spellings.get(&term).cloned().unwrap_or(term),
                defined_in: parsed.documents[doc].id.as_ref()?.as_str().to_string(),
                documents: docs.len(),
                scanned,
                mentions,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.documents
            .cmp(&a.documents)
            .then_with(|| a.term.cmp(&b.term))
    });
    out
}

/// Per (mentioned item, carried value, name source): the documents with an open name mention
/// and the mention count (012 FR-011).
type NameCounts = BTreeMap<(Address, String, usize), (BTreeSet<usize>, usize)>;

/// 012 FR-011 (research R4): the common names among `counts` (whole corpus): D² > N with N the
/// scanned documents, listed when in `in_scope`, sorted by (D descending, name, mentioned item).
fn common_names(
    index: &MentionIndex<'_>,
    counts: NameCounts,
    in_scope: &BTreeSet<(Address, String, usize)>,
) -> Vec<CommonName> {
    let scanned = index.scanned();
    let mut out: Vec<CommonName> = counts
        .into_iter()
        .filter(|(key, (docs, _))| docs.len() * docs.len() > scanned && in_scope.contains(key))
        .map(|((names, name, si), (docs, mentions))| CommonName {
            name,
            field: index.source_field(si),
            names,
            documents: docs.len(),
            scanned,
            mentions,
        })
        .collect();
    out.sort_by(|a, b| {
        b.documents
            .cmp(&a.documents)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.names.cmp(&b.names))
    });
    out
}

/// 012 FR-012 (research R4): every value a name source carries (field values of the documents
/// with a usable, unambiguous ID, and the titles FR-010 lets carry a name), as written, each
/// with whether its source compares it folded (case `ignore`).
pub fn carried_values(corpus: &Corpus, parsed: &Parsed) -> Vec<(String, bool)> {
    let index = MentionIndex::new(corpus, parsed);
    let mut out: Vec<(String, bool)> = index
        .names
        .values()
        .chain(index.punct_names.values())
        .flatten()
        .map(|c| (c.value.to_string(), false))
        .chain(
            index
                .folded_first
                .values()
                .flatten()
                .map(|c| (c.shown().to_string(), true)),
        )
        .collect();
    out.sort();
    out.dedup();
    out
}

/// 012 FR-012: whether a `quiet_names` entry equals a carried value (as [`carried_values`] gives
/// them) under that value's case rule.
pub fn quiet_entry_known(entry: &str, carried: &[(String, bool)]) -> bool {
    let folded = fold_name(entry);
    carried.iter().any(|(v, ignore)| {
        if *ignore {
            fold_name(v) == folded
        } else {
            v == entry
        }
    })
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
    let p = post_edit_block(corpus, parsed, path, items);
    (p.outbound, p.inbound)
}

/// The post-edit hook's mention block with 006's undefined citations.
#[derive(Clone, Debug, Default)]
pub struct PostEditMentions {
    /// The unlinked mentions in the edited file, sorted.
    pub outbound: Vec<Mention>,
    /// The unlinked mentions, in other documents, of the changed items, sorted.
    pub inbound: Vec<Mention>,
    /// 006 FR-036: the open undefined citations in the edited file itself (never inbound
    /// ones), sorted.
    pub undefined: Vec<UndefinedCitation>,
    /// 008 FR-005: the ambiguous paths in the edited file itself, sorted.
    pub ambiguous_paths: Vec<AmbiguousPath>,
    /// 008 FR-012: the open unresolved paths in the edited file itself, sorted.
    pub unresolved_paths: Vec<UnresolvedPath>,
    /// 012 FR-033: the `not-a-candidate` markers of the edited file itself, sorted.
    pub not_a_candidate: Vec<UnusedMarker>,
}

/// [`post_edit`] plus the open undefined citations of the edited file (FR-036).
pub fn post_edit_block(
    corpus: &Corpus,
    parsed: &Parsed,
    path: &RelPath,
    items: &BTreeSet<Address>,
) -> PostEditMentions {
    let index = MentionIndex::new(corpus, parsed);
    let mut not_a_candidate: Vec<UnusedMarker> = Vec::new();
    let (outbound, mut undefined, mut ambiguous_paths, mut unresolved_paths) =
        match parsed.documents.iter().position(|d| &d.path == path) {
            Some(di) => {
                let mut scan = index.scan_doc(di);
                // 012 FR-033: the edited file's `not-a-candidate` markers (the statuses decide
                // which markers cover a mention).
                if !scan.block_paths.is_empty() {
                    let (_, mut used) = index.statuses_doc(di, &scan.hits);
                    for &(bi, j) in &scan.self_selected {
                        used[index.marker_index(di, bi, j)] = Some(true);
                    }
                    not_a_candidate = index
                        .unused(di, &used, &scan.block_paths)
                        .into_iter()
                        .map(|(u, _)| u)
                        .filter(|u| u.reason == UnusedReason::NotACandidate)
                        .collect();
                    not_a_candidate.sort();
                }
                let ambiguous_paths = std::mem::take(&mut scan.ambiguous_paths);
                let undefined: Vec<UndefinedCitation> = scan
                    .undefined
                    .iter()
                    .map(|u| index.undefined_citation(u))
                    .filter(|u| u.status == CitationStatus::Open)
                    .collect();
                let unresolved: Vec<UnresolvedPath> = scan
                    .unresolved
                    .iter()
                    .map(|u| index.unresolved_path(u))
                    .filter(|u| u.status == CitationStatus::Open)
                    .collect();
                (
                    index.unlinked(scan.hits),
                    undefined,
                    ambiguous_paths,
                    unresolved,
                )
            }
            None => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
        };
    undefined.sort_by(|a, b| undefined_key(a).cmp(&undefined_key(b)));
    ambiguous_paths.sort();
    unresolved_paths.sort();
    let mut inbound = if items.is_empty() {
        Vec::new()
    } else {
        index.unlinked(index.inbound_hits(items))
    };
    inbound.retain(|m| !outbound.contains(m));
    PostEditMentions {
        outbound,
        inbound,
        undefined,
        ambiguous_paths,
        unresolved_paths,
        not_a_candidate,
    }
}

/// FR-012: the number of unlinked mentions in touched files and in the whole corpus.
pub fn unlinked_counts(corpus: &Corpus, parsed: &Parsed) -> (usize, usize) {
    let c = status_counts(corpus, parsed);
    (c.unlinked_touched, c.unlinked_corpus)
}

/// `plumb status`'s advisory counts (003 FR-012, 006 FR-036).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatusCounts {
    pub unlinked_touched: usize,
    pub unlinked_corpus: usize,
    /// Open undefined citations in touched files and in the corpus.
    pub undefined_touched: usize,
    pub undefined_corpus: usize,
    /// 008 FR-005: ambiguous paths in touched files and in the corpus.
    pub ambiguous_paths_touched: usize,
    pub ambiguous_paths_corpus: usize,
    /// 008 FR-012: open unresolved paths in touched files and in the corpus.
    pub unresolved_paths_touched: usize,
    pub unresolved_paths_corpus: usize,
}

/// The unlinked mentions and open undefined citations in touched files and in the corpus.
pub fn status_counts(corpus: &Corpus, parsed: &Parsed) -> StatusCounts {
    let index = MentionIndex::new(corpus, parsed);
    let untouched = crate::completion::untouched_files(corpus, parsed);
    let touched = |p: &RelPath| {
        crate::work::lookup(untouched.len());
        !untouched.get(p).copied().unwrap_or(false)
    };
    let mut c = StatusCounts::default();
    // Counted per document without rendering the mentions (the same scan and statuses as
    // `everything`).
    for (di, doc) in parsed.documents.iter().enumerate() {
        let scan = index.scan_doc(di);
        let path = &doc.path;
        let (statuses, _) = index.statuses_doc(di, &scan.hits);
        let unlinked = statuses
            .iter()
            .filter(|s| **s == MentionStatus::Unlinked)
            .count();
        let open = scan
            .undefined
            .iter()
            .filter(|u| {
                let n = index.numberings[u.numbering].numbering;
                index.undefined_status(u, &format!("{}:{}", n.name, u.text)) == CitationStatus::Open
            })
            .count();
        let ambiguous = scan.ambiguous_paths.len();
        let unresolved = scan
            .unresolved
            .iter()
            .filter(|u| index.path_status(u) == CitationStatus::Open)
            .count();
        if unlinked + open + ambiguous + unresolved == 0 {
            continue;
        }
        let t = usize::from(touched(path));
        c.unresolved_paths_corpus += unresolved;
        c.unresolved_paths_touched += t * unresolved;
        c.ambiguous_paths_corpus += ambiguous;
        c.ambiguous_paths_touched += t * ambiguous;
        c.unlinked_corpus += unlinked;
        c.unlinked_touched += t * unlinked;
        c.undefined_corpus += open;
        c.undefined_touched += t * open;
    }
    c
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
        if a.is_entry() {
            // 006 US6: an entry's containers (owner section, its ancestors, the file).
            crate::work::lookup(docs.len());
            if let Some(doc) = docs.get(a.doc_id()) {
                outer.extend(doc.containers(a));
            }
            continue;
        }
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

/// 010 research R3 (US3, US4): one range of a text block that the mention scan consumes as an
/// address, key or path occurrence ([`matched_ranges`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchedRange {
    /// The file of the text block.
    pub path: RelPath,
    /// Index of the block in the document's `text_blocks`.
    pub block: usize,
    /// Byte range in the block's text. A code span is one `\u{0}` boundary of the block text
    /// (003 `TextBlock`), so a code span consumed as a whole (008 `code_spans`) or as a path is
    /// the range of that boundary.
    pub range: std::ops::Range<u32>,
    pub kind: MentionKind,
}

/// 010 research R3: every range of every text block that the mention scan consumes as an
/// address, key or path occurrence, in every status: reported mentions of any status, the
/// mentioning document's own items (FR-004), ambiguous and undefined key citations, keys
/// defined only in documents without a usable ID, ambiguous and unresolved paths, after all of
/// 008's rules (the same matcher, leftmost-longest, so a name or term that wins a position
/// keeps it and is not listed). Names and terms are not listed: they stay readable words.
/// Path occurrences are code spans or link destinations; a destination is not part of any
/// block text, so only code spans are listed. Documents without a usable ID are not scanned
/// (they have no mentioning item). Sorted by (path, block, range start). Read-only: no other
/// output reads it.
pub fn matched_ranges(corpus: &Corpus, parsed: &Parsed) -> Vec<MatchedRange> {
    use rayon::prelude::*;
    let index = MentionIndex::new(corpus, parsed);
    // Each document on its own (read-only walks of the shared index), in parallel; the sort
    // below fixes the order whatever the thread count.
    let mut out: Vec<MatchedRange> = (0..parsed.documents.len())
        .into_par_iter()
        .flat_map_iter(|di| {
            let mut v = Vec::new();
            let usable = parsed.documents[di]
                .file_address()
                .is_some_and(|a| parsed.graph.node(&a).is_some());
            if usable {
                index.matched_text(di, &mut v);
                index.matched_spans(di, &mut v);
            }
            v
        })
        .collect();
    out.sort_by(|a, b| {
        (&a.path, a.block, a.range.start, a.range.end).cmp(&(
            &b.path,
            b.block,
            b.range.start,
            b.range.end,
        ))
    });
    out
}

impl MentionIndex<'_> {
    /// [`matched_ranges`] in the text blocks of document `di`: the walk of
    /// [`Self::scan_text`], recording each winning address or key range whatever it names.
    fn matched_text(&self, di: usize, out: &mut Vec<MatchedRange>) {
        let doc = &self.parsed.documents[di];
        let mut word = String::new();
        let mut matched: Vec<(usize, &NameCand<'_>)> = Vec::new();
        let has_punct = !self.punct_names.is_empty();
        let has_folded = !self.folded_first.is_empty();
        // The numberings considered in this document (the same for every block).
        let numberings = self.applying_numberings(di);
        for (bi, block) in doc.text_blocks.iter().enumerate() {
            let text = block.text.as_str();
            let key_cands = if numberings.is_empty() {
                Vec::new()
            } else {
                self.key_candidates_of(&numberings, text)
            };
            let has_keys = !key_cands.is_empty();
            let mut next_key = 0;
            let mut here: Vec<(usize, usize)> = Vec::new();
            // Whether the previous character is a token character, and alphanumeric (each
            // character is tested once, as in the scan).
            let (mut prev_token, mut prev_alnum) = (false, false);
            let mut skip_to = 0;
            let mut has_item: Option<bool> = None;
            for (p, c) in text.char_indices() {
                let c_token = is_token_char(c);
                let c_alnum = c.is_alphanumeric();
                let (after_token, after_alnum) = (prev_token, prev_alnum);
                (prev_token, prev_alnum) = (c_token, c_alnum);
                if p < skip_to {
                    continue;
                }
                if has_keys {
                    here.clear();
                    while next_key < key_cands.len() && key_cands[next_key].0 <= p {
                        let (start, end, k) = key_cands[next_key];
                        if start == p {
                            here.push((k, end));
                        }
                        next_key += 1;
                    }
                }
                let token_start = c_token && !after_token;
                let word_start = c_alnum && !after_alnum;
                let punct = has_punct && !c_token && self.punct_keys.contains(c);
                let folded = has_folded && {
                    let keys = if after_token {
                        &self.folded_inner_keys
                    } else {
                        &self.folded_first_keys
                    };
                    if c.is_ascii() {
                        keys.contains(c.to_ascii_lowercase())
                    } else {
                        c.to_lowercase()
                            .next()
                            .is_some_and(|l| keys.contains(final_sigma(l)))
                    }
                };
                if !token_start && !word_start && !punct && !folded && here.is_empty() {
                    continue;
                }
                let Some((end, kind, cited)) = self.best_at(
                    di,
                    block,
                    p,
                    (token_start, word_start, punct, after_token),
                    &here,
                    (&mut word, &mut matched),
                ) else {
                    continue;
                };
                skip_to = end;
                // As the scan: a block without a mentioning item stops at its first match.
                if !*has_item.get_or_insert_with(|| {
                    self.mentioning_item(doc, block.start(), block.owner)
                        .is_some()
                }) {
                    break;
                }
                // 012 FR-024: a local label is consumed but stays readable prose (no range).
                if matches!(kind, MentionKind::Address | MentionKind::Key)
                    && !matches!(cited, Cited::Local(_))
                {
                    out.push(MatchedRange {
                        path: doc.path.clone(),
                        block: bi,
                        range: p as u32..end as u32,
                        kind,
                    });
                }
            }
        }
    }

    /// [`matched_ranges`] for the code spans of document `di`: a span consumed as a path
    /// occurrence ([`Self::scan_paths`]: a candidate file, or an unresolved path not matched
    /// as a whole) or, with `code_spans`, matched as a whole as an address or key
    /// ([`Self::scan_code_spans`]).
    fn matched_spans(&self, di: usize, out: &mut Vec<MatchedRange>) {
        let doc = &self.parsed.documents[di];
        let code_spans = self.corpus.schema.mentions.code_spans;
        for span in &doc.code_spans {
            // 012 FR-024: a local label matched as a whole is consumed (never a path) but has
            // no range.
            let whole = if code_spans {
                self.span_match(di, span)
                    .map(|(kind, cited)| (!matches!(cited, Cited::Local(_))).then_some(kind))
            } else {
                None
            };
            // As the scan: a span naming a corpus file (with or without a usable ID, a self
            // mention included) is a path ([`Self::span_is_path`]); an unresolved one is, unless
            // matched as a whole.
            let path =
                crate::path_resolution::readings(&self.path_roots, doc.path.as_str(), &span.text)
                    .is_some_and(|r| {
                        self.names_corpus_file(&r) || (self.is_unresolved(&r) && whole.is_none())
                    });
            let kind = match (path, whole) {
                (true, _) => MentionKind::Path,
                (false, Some(Some(k @ (MentionKind::Address | MentionKind::Key)))) => k,
                _ => continue,
            };
            // As the scan: a span without a mentioning item reports nothing.
            if self.mentioning_item(doc, span.at, span.owner).is_none() {
                continue;
            }
            let Some(block) = doc.text_blocks.get(span.block) else {
                continue;
            };
            // The span's boundary: the last `\u{0}` of the block at or before the span's
            // content (a code span's boundary maps to its opening backtick).
            let Some(at) = block
                .text
                .char_indices()
                .rev()
                .find(|&(p, c)| c == '\u{0}' && block.source_offset(p) <= span.at)
                .map(|(p, _)| p)
            else {
                continue;
            };
            out.push(MatchedRange {
                path: doc.path.clone(),
                block: span.block,
                range: at as u32..at as u32 + 1,
                kind,
            });
        }
    }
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

    /// 010 research R3: the corpus of the `matched_ranges` tests: `register-checks` defines
    /// `CHK-1`; `policy-tape` and `proc-cold` cite each other, the key, code spans and
    /// themselves.
    fn ranges_corpus() -> (Corpus, crate::Parsed) {
        let schema = "schema_version = 1\n[corpus]\ninclude = [\"**/*.md\"]\n\
            [doc_types.note]\ndescription = \"Notes.\"\nid_prefix = \"note\"\ndir = \"notes\"\n\
            [doc_types.policy]\ndescription = \"Policies.\"\nid_prefix = \"policy\"\ndir = \"policies\"\n\
            [doc_types.proc]\ndescription = \"Procedures.\"\nid_prefix = \"proc\"\ndir = \"procedures\"\n\
            [doc_types.register]\ndescription = \"Registers.\"\nid_prefix = \"register\"\ndir = \"registers\"\n\
            [ref_types.cites]\ndescription = \"Cites.\"\nclass = \"soft\"\n\
            [mentions]\ncode_spans = true\n\
            [numberings.chk]\ndescription = \"Checks, for example CHK-1.\"\npattern = \"CHK-[0-9]+\"\n\
            registers = [\"register-checks\"]\n";
        let mut c = Corpus::new(crate::schema::parse_schema(schema).unwrap());
        let files = [
            (
                "registers/checks.md",
                "---\nid: register-checks\ntype: register\n---\n# Checks\n\n| Key | Check |\n|-----|-------|\n| CHK-1 | Tape count |\n",
            ),
            (
                "policies/tape.md",
                "---\nid: policy-tape\ntype: policy\n---\n# Tape\n\nSee proc-cold and CHK-1 for cold storage.\n\nThis is policy-tape itself; also `proc-cold` and `policies/tape.md`.\n",
            ),
            (
                "procedures/cold.md",
                "---\nid: proc-cold\ntype: proc\n---\n# Cold\n\nCold storage per policy-tape.\n",
            ),
        ];
        for (p, t) in files {
            c.insert_file(RelPath::new(p).unwrap(), t);
        }
        let parsed = c.parse();
        (c, parsed)
    }

    /// The consumed texts of `path`: (block text of the range, kind).
    fn consumed(c: &Corpus, parsed: &crate::Parsed, path: &str) -> Vec<(String, &'static str)> {
        let doc = parsed
            .documents
            .iter()
            .find(|d| d.path.as_str() == path)
            .unwrap();
        super::matched_ranges(c, parsed)
            .into_iter()
            .filter(|r| r.path.as_str() == path)
            .map(|r| {
                let t = &doc.text_blocks[r.block].text;
                (
                    t[r.range.start as usize..r.range.end as usize].to_string(),
                    r.kind.as_str(),
                )
            })
            .collect()
    }

    /// 010 T004: an address of another document is consumed.
    #[test]
    fn matched_ranges_address() {
        let (c, p) = ranges_corpus();
        let got = consumed(&c, &p, "procedures/cold.md");
        assert_eq!(got, vec![("policy-tape".to_string(), "address")]);
    }

    /// 010 T004: a key citation is consumed (its words never reach prose).
    #[test]
    fn matched_ranges_key() {
        let (c, p) = ranges_corpus();
        let got = consumed(&c, &p, "policies/tape.md");
        assert!(got.contains(&("CHK-1".to_string(), "key")), "{got:?}");
        // The register's own definition is consumed too (unreported by `mentions`).
        let reg = consumed(&c, &p, "registers/checks.md");
        assert_eq!(reg, vec![("CHK-1".to_string(), "key")]);
    }

    /// 010 T004: a code span holding an ID (008 `code_spans`) and a code span holding a path
    /// are consumed as their `\u{0}` boundary.
    #[test]
    fn matched_ranges_code_span_id() {
        let (c, p) = ranges_corpus();
        let doc = p
            .documents
            .iter()
            .find(|d| d.path.as_str() == "policies/tape.md")
            .unwrap();
        let ranges: Vec<_> = super::matched_ranges(&c, &p)
            .into_iter()
            .filter(|r| r.path.as_str() == "policies/tape.md")
            .collect();
        let spans: Vec<(&str, &str)> = ranges
            .iter()
            .filter(|r| r.range.len() == 1)
            .map(|r| {
                let t = &doc.text_blocks[r.block].text;
                (
                    &t[r.range.start as usize..r.range.end as usize],
                    r.kind.as_str(),
                )
            })
            .collect();
        assert_eq!(spans, vec![("\u{0}", "address"), ("\u{0}", "path")]);
        // Distinct boundaries, in order.
        let starts: Vec<u32> = ranges
            .iter()
            .filter(|r| r.range.len() == 1)
            .map(|r| r.range.start)
            .collect();
        assert!(starts[0] < starts[1], "{starts:?}");
    }

    /// 010 T004: a mention of the mentioning document itself (FR-004: consumed, unreported) is
    /// listed, and every text-block range of the document is in order.
    #[test]
    fn matched_ranges_self_mention() {
        let (c, p) = ranges_corpus();
        let got = consumed(&c, &p, "policies/tape.md");
        assert_eq!(
            got,
            vec![
                ("proc-cold".to_string(), "address"),
                ("CHK-1".to_string(), "key"),
                ("policy-tape".to_string(), "address"),
                ("\u{0}".to_string(), "address"),
                ("\u{0}".to_string(), "path"),
            ]
        );
        // `mentions` reports no self mention.
        let (all, _) = super::all(&c, &p);
        assert!(all.iter().all(
            |m| !(m.path.as_str() == "policies/tape.md" && m.target.as_str() == "policy-tape")
        ));
    }

    /// Principle VI, FR-044 (final review of 008): the strict path check
    /// (`unresolved_paths = "finding"`, without `code_spans`) reads paths only: with many names
    /// (field values and case-`ignore` heading titles, named all over the text) its counted work
    /// equals the work without any name source, and its findings are the same. Checked to fail
    /// with the index built with names and every document's text scanned (the work then grows
    /// several times).
    #[test]
    fn strict_path_work_excludes_the_name_scan() {
        let corpus = |names: &str| {
            let schema = format!(
                "schema_version = 1\n[corpus]\ninclude = [\"**/*.md\"]\n\
                [doc_types.note]\ndescription = \"Notes.\"\nid_prefix = \"note\"\ndir = \"notes\"\n\
                [doc_types.note.fields.title]\ndescription = \"Title.\"\nrequired = true\nkind = \"string\"\n\
                [doc_types.note.fields.label]\ndescription = \"Label.\"\nkind = \"string\"\n\
                [ref_types.see-also]\ndescription = \"Related.\"\nclass = \"soft\"\n\
                [mentions]\naddresses = \"see-also\"\n{names}unresolved_paths = \"finding\"\n"
            );
            let mut c = Corpus::new(crate::schema::parse_schema(&schema).unwrap());
            for i in 0..60 {
                let mut t = format!(
                    "---\nid: note-n{i}\ntype: note\ntitle: Note {i}\nlabel: Label number {i}\n---\n# Note {i}\n"
                );
                for j in 0..10 {
                    t.push_str(&format!(
                        "\n## Topic {j} of note {i}\n<!-- plumb:anchor t{j} -->\n\n\
                        Label number {k}, topic {j} of note {k} and topic {j} of note {i}; \
                        see `notes/n{k}.md` and `notes/missing-{i}-{j}.md`.\n",
                        k = (i + 1) % 60
                    ));
                }
                c.insert_file(RelPath::new(&format!("notes/n{i}.md")).unwrap(), &t);
            }
            c
        };
        let measure = |names: &str| {
            let c = corpus(names);
            let parsed = c.parse();
            crate::work::take();
            let s = super::strict_findings(&c, &parsed);
            let work = crate::work::take();
            let found: Vec<(String, u32, String)> = s
                .unresolved_paths
                .iter()
                .map(|u| (u.path.to_string(), u.line, u.text.clone()))
                .collect();
            assert!(s.ambiguous_paths.is_empty() && s.undefined.is_empty());
            (found, work)
        };
        let (none, w_none) = measure("");
        let (many, w_many) =
            measure("names = [\"label\", { headings = true, case = \"ignore\" }]\n");
        assert_eq!(none.len(), 600);
        assert_eq!(many, none);
        assert_eq!(w_many, w_none, "with names {w_many}, without {w_none}");
    }

    /// The inbound prefilter (`unlinked_of`, used by impact and requirements) keeps every
    /// document a case-`ignore` heading title of a target is written in: across a whitespace
    /// run with a tab, with a Kelvin sign, `İ` or a final sigma; a document writing only a
    /// common title (carried by every note) or only a title's first word names no target. The
    /// results equal the full scan restricted to the targets. Checked to fail with the whole
    /// value looked up without reading whitespace runs as one space.
    #[test]
    fn inbound_prefilter_keeps_folded_titles() {
        let schema = "schema_version = 1\n[corpus]\ninclude = [\"**/*.md\"]\n\
            [doc_types.note]\ndescription = \"Notes.\"\nid_prefix = \"note\"\ndir = \"notes\"\n\
            [doc_types.note.fields.title]\ndescription = \"Title.\"\nrequired = true\nkind = \"string\"\n\
            [ref_types.see-also]\ndescription = \"Related.\"\nclass = \"soft\"\n\
            [mentions]\naddresses = \"see-also\"\nnames = [{ headings = true, case = \"ignore\" }]\n";
        let mut c = Corpus::new(crate::schema::parse_schema(schema).unwrap());
        let mut target =
            String::from("---\nid: note-target\ntype: note\ntitle: Target\n---\n# Target\n");
        for (a, t) in [
            ("vc", "Vendor change"),
            ("kt", "Kelvin test"),
            ("is", "İstanbul office"),
            ("os", "Odysseuς plan"),
            ("sc", "Scope"),
        ] {
            target.push_str(&format!("\n## {t}\n<!-- plumb:anchor {a} -->\n\nText.\n"));
        }
        c.insert_file(RelPath::new("notes/target.md").unwrap(), &target);
        let texts = [
            "See the VENDOR \t  change rules.",
            "The \u{212A}ELVIN TEST applies.",
            "The İSTANBUL OFFICE decides.",
            "ODYSSEUΣ PLAN first.",
            "A vendor without the title, and the scope.",
        ];
        for (i, t) in texts.iter().enumerate() {
            c.insert_file(
                RelPath::new(&format!("notes/o{i}.md")).unwrap(),
                &format!("---\nid: note-o{i}\ntype: note\ntitle: Other {i}\n---\n# Other {i}\n\n## Scope\n<!-- plumb:anchor scope -->\n\n{t}\n"),
            );
        }
        let parsed = c.parse();
        let targets: BTreeSet<crate::model::Address> = [
            "note-target",
            "note-target#vc",
            "note-target#kt",
            "note-target#is",
            "note-target#os",
            "note-target#sc",
        ]
        .iter()
        .map(|a| crate::model::Address::parse(a).unwrap())
        .collect();
        let got: Vec<(String, String)> = super::unlinked_of(&c, &parsed, &targets)
            .iter()
            .map(|m| (m.source.to_string(), m.target.to_string()))
            .collect();
        let (all, _) = super::all(&c, &parsed);
        let want: Vec<(String, String)> = all
            .iter()
            .filter(|m| targets.contains(&m.target))
            .map(|m| (m.source.to_string(), m.target.to_string()))
            .collect();
        assert_eq!(got, want);
        assert_eq!(
            got,
            [
                ("note-o0#scope".to_string(), "note-target#vc".to_string()),
                ("note-o1#scope".to_string(), "note-target#kt".to_string()),
                ("note-o2#scope".to_string(), "note-target#is".to_string()),
                ("note-o3#scope".to_string(), "note-target#os".to_string()),
            ]
        );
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
        // A final sigma: `Νόμος` matches `ΝΌΜΟΣ` and `νόμος` (001's `str::to_lowercase` reads
        // both as `νόμος`).
        assert_eq!(match_folded("ΝΌΜΟΣ x", &fold_name("Νόμος")), Some(10));
        assert_eq!(match_folded("νόμος", &fold_name("ΝΌΜΟΣ")), Some(10));
    }

    /// 008 FR-044 (Principle VI): case-`ignore` names are tried where they can start, not at
    /// every character. Fifty heading titles `S1 notes` … `S50 notes` (case `ignore`) share the
    /// first character `s`; the same 400 words written short (`sa`) and long (`sasss…`, 30
    /// characters, 29 of them `s`) cost about the same counted work, because a value starting
    /// with a token character needs a token boundary before it and is only tried where its
    /// leading token starts the text's folded token. Checked to fail when every character whose
    /// lowercase starts a value tries the whole bucket (short 70,570 → long 641,770; now
    /// 9,206 → 11,606).
    #[test]
    fn folded_name_work_follows_word_starts() {
        let corpus = |word: &str| {
            let schema = "schema_version = 1\n[corpus]\ninclude = [\"**/*.md\"]\n\
                [doc_types.note]\ndescription = \"Notes.\"\nid_prefix = \"note\"\ndir = \"notes\"\n\
                [doc_types.note.fields.title]\ndescription = \"Title.\"\nrequired = true\nkind = \"string\"\n\
                [ref_types.see-also]\ndescription = \"Related.\"\nclass = \"soft\"\n\
                [mentions]\naddresses = \"see-also\"\nnames = [{ headings = true, case = \"ignore\" }]\n";
            let mut c = Corpus::new(crate::schema::parse_schema(schema).unwrap());
            let mut titles =
                String::from("---\nid: note-titles\ntype: note\ntitle: Titles\n---\n# Titles\n");
            for i in 1..=50 {
                titles.push_str(&format!(
                    "\n## S{i} notes\n<!-- plumb:anchor s{i} -->\n\nText.\n"
                ));
            }
            c.insert_file(RelPath::new("notes/titles.md").unwrap(), &titles);
            let words = vec![word; 40].join(" ");
            let mut t = String::from(
                "---\nid: note-text\ntype: note\ntitle: Text\n---\n# Text\n\nSee s7 notes.\n",
            );
            for _ in 0..10 {
                t.push_str(&format!("\n{words}.\n"));
            }
            c.insert_file(RelPath::new("notes/text.md").unwrap(), &t);
            c
        };
        let measure = |word: &str| {
            let c = corpus(word);
            let parsed = c.parse();
            crate::work::take();
            let (all, _) = super::all(&c, &parsed);
            let work = crate::work::take();
            assert_eq!(
                all.iter()
                    .map(|m| (m.text.as_str(), m.target.to_string()))
                    .collect::<Vec<_>>(),
                [("s7 notes", "note-titles#s7".to_string())],
                "{word}"
            );
            work
        };
        let long = format!("sa{}", "s".repeat(28));
        let (short, long) = (measure("sa"), measure(&long));
        assert!(short > 0 && long < short * 2, "short {short} → long {long}");
    }

    /// 008 US4 (Principle VI, FR-044): with `{ headings = true }` and ten common section titles
    /// in every document (each title carried by every document, named in text by documents
    /// with and without such sections), building the index, the full scan and the counts stay
    /// linear: 4× the files cost less than 6× the counted work. Checked to fail with the
    /// candidate set recomputed per mentioning document and occurrence (quadratic and worse).
    #[test]
    fn heading_title_work_is_linear() {
        const TITLES: [&str; 10] = [
            "Overview",
            "Scope",
            "Background",
            "Purpose",
            "Details",
            "Summary",
            "Notes",
            "Risks",
            "Status",
            "History",
        ];
        // `scoped`: three name sources over different directories (the code field in
        // `notes/a`, the label field in `notes/b` and `notes/c`, the headings in `notes/a` and
        // `notes/c`), every seventh document's code and every eleventh document's label equal
        // to a heading title: the work grows with values × scope groups, never with values ×
        // documents.
        let corpus = |n: usize, scoped: bool| {
            let names = if scoped {
                "[{ field = \"code\", scope = [\"notes/a/**\"] }, \
                 { field = \"label\", scope = [\"notes/b/**\", \"notes/c/**\"] }, \
                 { headings = true, case = \"ignore\", scope = [\"notes/a/**\", \"notes/c/**\"] }]"
            } else {
                "[{ headings = true, case = \"ignore\" }]"
            };
            let schema = format!(
                "schema_version = 1\n[corpus]\ninclude = [\"**/*.md\"]\n\
                [doc_types.note]\ndescription = \"Notes.\"\nid_prefix = \"note\"\ndir = \"notes\"\n\
                [doc_types.note.fields.title]\ndescription = \"Title.\"\nrequired = true\nkind = \"string\"\n\
                [doc_types.note.fields.code]\ndescription = \"Code.\"\nrequired = false\nkind = \"string\"\n\
                [doc_types.note.fields.label]\ndescription = \"Label.\"\nrequired = false\nkind = \"string\"\n\
                [ref_types.see-also]\ndescription = \"Related.\"\nclass = \"soft\"\n\
                [mentions]\naddresses = \"see-also\"\nnames = {names}\n"
            );
            let mut c = Corpus::new(crate::schema::parse_schema(&schema).unwrap());
            for i in 0..n {
                let code = match i {
                    _ if !scoped => "",
                    _ if i % 7 == 0 => "code: Scope\n",
                    _ if i % 11 == 0 => "label: Risks\n",
                    _ => "",
                };
                let mut t = format!(
                    "---\nid: note-{i}\ntype: note\ntitle: Note {i}\n{code}---\n# Note {i}\n\n\
                     See the overview, the scope and the risks of note-{}.\n",
                    (i + 1) % n
                );
                // Every tenth document has no sections: its titles are ambiguous.
                if i % 10 != 0 {
                    for title in TITLES {
                        t.push_str(&format!(
                            "\n## {title}\n<!-- plumb:anchor {} -->\n\nThe {} text names the details and the status.\n",
                            title.to_lowercase(),
                            title.to_lowercase()
                        ));
                    }
                }
                let dir = if scoped { ["a", "b", "c"][i % 3] } else { "." };
                c.insert_file(
                    RelPath::new(&format!("notes/{dir}/n{i}.md").replace("/./", "/")).unwrap(),
                    &t,
                );
            }
            c
        };
        let measure = |n: usize, scoped: bool| {
            let c = corpus(n, scoped);
            let parsed = c.parse();
            crate::work::take();
            let (all, _) = super::all(&c, &parsed);
            let full = crate::work::take();
            let _ = super::unlinked_counts(&c, &parsed);
            let counts = crate::work::take();
            assert!(all.len() >= n, "{} mentions", all.len());
            (full, counts)
        };
        for scoped in [false, true] {
            let (small, large) = (measure(500, scoped), measure(2000, scoped));
            for (s, l, what) in [
                (small.0, large.0, "full scan"),
                (small.1, large.1, "counts"),
            ] {
                assert!(s > 0 && l < s * 6, "{what} (scoped {scoped}): {s} → {l}");
            }
        }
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
