//! 006 `plumb.notlinks` (FR-020–FR-026, contracts/files.md): not-a-link records, built on
//! [`crate::record_file`]. Its problems are reported by the readers of spec FR-025 in
//! `notlinks_problems`, never as validation findings.
//!
//! The file is read only by the readers of FR-025, which set [`Corpus::notlinks`] through
//! [`Corpus::set_notlinks`]; every other command leaves it `None`, so no other result can depend
//! on it. The mention-state readers (FR-025 (a)) set it `strict`: a malformed line is then an
//! input error of kind `Notlinks` (exit 5, `complete: false`). The advisory readers (FR-025 (b):
//! `impact`, `requirements`, the post-edit hook) read it without input errors and report the
//! malformed lines in `notlinks_problems` with `complete: false` ([`advisory_state`]).

use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::model::Address;
use crate::record_file::{self, Record};
use crate::{Corpus, InputError, InputErrorKind};

/// The not-a-link records file name (relative to the corpus root).
pub const NOTLINKS_FILE: &str = "plumb.notlinks";

/// contracts/files.md: the problem codes of `plumb.notlinks` (not validate rules).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProblemCode {
    /// Lines out of order or exact duplicates.
    NotCanonical,
    /// Two lines with one key and different `reason`.
    Conflict,
    /// A line that is not a record or the header.
    Malformed,
}

impl ProblemCode {
    pub const ALL: [ProblemCode; 3] = [
        ProblemCode::NotCanonical,
        ProblemCode::Conflict,
        ProblemCode::Malformed,
    ];

    /// The code as written in output, e.g. `notlinks.conflict`.
    pub fn as_str(self) -> &'static str {
        match self {
            ProblemCode::NotCanonical => "notlinks.not-canonical",
            ProblemCode::Conflict => "notlinks.conflict",
            ProblemCode::Malformed => "notlinks.malformed",
        }
    }
}

/// data-model.md `Notlink`: one not-a-link record. Field order is the key order of the file
/// and of JSON output; the derived order is the canonical sort (key first, then reason, then
/// kind).
///
/// 010 D2 (research R9): a `related` record (`kind: "related"`) records that two items are not
/// related (`plumb related` never lists the pair); it has no `text` (empty here, never written)
/// and its key is (from, to, kind). A mention record's `text` is never empty, so the two kinds
/// never share a key, and every mention-record reader skips related records.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Notlink {
    /// The mentioning item's address (a `related` record: one item of the pair).
    pub from: String,
    /// The mentioned item's address, `<numbering>:<key>` for an undefined citation, or `path:`
    /// for an unresolved path (008 FR-013); a `related` record: the other item of the pair.
    pub to: String,
    /// The matched text as written (the `text` of the mention); absent in a `related` record.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Why the text is not a link (a `related` record: why the pair is not related); non-empty.
    pub reason: String,
    /// 010 D2: `related` for a record of `plumb notlink --related`; absent for a mention record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<NotlinkKind>,
}

/// 010 D2: the kind of a record that is not a mention record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum NotlinkKind {
    /// `plumb notlink <a> <b> --related`: `a` and `b` are not related.
    Related,
}

/// 008 FR-013: the `to` of a record for an unresolved path (its `text` is the path as written).
pub const PATH_TARGET: &str = "path:";

/// The key of a record: (from, to, text).
pub type NotlinkKey<'a> = (&'a str, &'a str, &'a str);

/// An owned record key: (from, to, text).
pub type OwnedKey = (String, String, String);

impl Notlink {
    /// 010 D2: a `related` record (not a mention record).
    pub fn is_related(&self) -> bool {
        self.kind == Some(NotlinkKind::Related)
    }

    pub fn key(&self) -> NotlinkKey<'_> {
        (&self.from, &self.to, &self.text)
    }

    fn owned_key(&self) -> OwnedKey {
        (self.from.clone(), self.to.clone(), self.text.clone())
    }
}

/// `<numbering>:<key>` (contracts/files.md): a numbering name `[a-z0-9]+(-[a-z0-9]+)*` and a
/// non-empty key without whitespace or `:`.
pub(crate) fn is_citation_target(s: &str) -> bool {
    let Some((n, k)) = s.split_once(':') else {
        return false;
    };
    let name_ok = !n.is_empty()
        && n.split('-').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        });
    name_ok && !k.is_empty() && !k.contains(char::is_whitespace) && !k.contains(':')
}

impl Record for Notlink {
    type Key<'a> = NotlinkKey<'a>;
    const HEADER_KEY: &'static str = "plumb_notlinks";

    fn key(&self) -> NotlinkKey<'_> {
        Notlink::key(self)
    }

    fn line(&self) -> String {
        let s = |v: &str| serde_json::to_string(v).expect("strings serialize");
        if self.is_related() {
            return format!(
                "{{\"from\":{},\"to\":{},\"kind\":\"related\",\"reason\":{}}}",
                s(&self.from),
                s(&self.to),
                s(&self.reason)
            );
        }
        format!(
            "{{\"from\":{},\"to\":{},\"text\":{},\"reason\":{}}}",
            s(&self.from),
            s(&self.to),
            s(&self.text),
            s(&self.reason)
        )
    }

    fn parse(obj: &Map<String, Value>) -> Result<Notlink, String> {
        const KEYS: [&str; 4] = ["from", "to", "text", "reason"];
        let field = |k: &str| {
            obj.get(k)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or(format!("`{k}` must be a string"))
        };
        // 010 D2: `{"from","to","kind":"related","reason"}`, both items addresses.
        if obj.contains_key("kind") {
            const RELATED: [&str; 4] = ["from", "to", "kind", "reason"];
            if let Some(k) = obj.keys().find(|k| !RELATED.contains(&k.as_str())) {
                return Err(format!("unknown key `{k}` in a `related` record"));
            }
            if obj.get("kind").and_then(Value::as_str) != Some("related") {
                return Err("`kind` must be \"related\"".into());
            }
            let (from, to, reason) = (field("from")?, field("to")?, field("reason")?);
            for (k, v) in [("from", &from), ("to", &to)] {
                if Address::parse(v).is_none_or(|a| a.is_entry()) {
                    return Err(format!("`{k}` is not a document or section address: `{v}`"));
                }
            }
            if reason.trim().is_empty() {
                return Err("`reason` must be non-empty text".into());
            }
            return Ok(Notlink {
                from,
                to,
                text: String::new(),
                reason,
                kind: Some(NotlinkKind::Related),
            });
        }
        if let Some(k) = obj.keys().find(|k| !KEYS.contains(&k.as_str())) {
            return Err(format!("unknown key `{k}`"));
        }
        let (from, to, text, reason) = (
            field("from")?,
            field("to")?,
            field("text")?,
            field("reason")?,
        );
        if Address::parse(&from).is_none() {
            return Err(format!("`from` is not an address: `{from}`"));
        }
        if Address::parse(&to).is_none() && !is_citation_target(&to) && to != PATH_TARGET {
            return Err(format!(
                "`to` is neither an address nor `<numbering>:<key>` nor `path:`: `{to}`"
            ));
        }
        if text.is_empty() {
            return Err("`text` must not be empty".into());
        }
        if reason.trim().is_empty() {
            return Err("`reason` must be non-empty text".into());
        }
        Ok(Notlink {
            from,
            to,
            text,
            reason,
            kind: None,
        })
    }
}

/// contracts/cli.md `notlinks_problems`: one problem of `plumb.notlinks`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct NotlinksProblem {
    /// `notlinks.not-canonical`, `notlinks.conflict` or `notlinks.malformed`.
    pub code: &'static str,
    /// The 1-based line (the first line of a conflict); absent only when the file could not be
    /// read at all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// A conflict's lines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<u32>>,
    pub message: String,
}

impl NotlinksProblem {
    pub fn is_malformed(&self) -> bool {
        self.code == ProblemCode::Malformed.as_str()
    }
}

/// The records of `text` (malformed lines left out), in file order.
pub fn read(text: &str) -> Vec<Notlink> {
    record_file::read::<Notlink>(text)
        .0
        .into_iter()
        .map(|(_, r)| r)
        .collect()
}

/// The canonical text of `records` (header, sorted, exact duplicates removed).
pub fn render<'a>(records: impl IntoIterator<Item = &'a Notlink>) -> String {
    record_file::render(records)
}

/// What the conflicting lines `group` of `text` record: `related pair` for related records,
/// else `mention`.
fn conflict_subject(text: &str, group: &[u32]) -> &'static str {
    let related = group
        .first()
        .and_then(|&l| text.lines().nth(l as usize - 1))
        .is_some_and(|l| {
            serde_json::from_str::<Value>(l)
                .is_ok_and(|v| v.get("kind").and_then(Value::as_str) == Some("related"))
        });
    if related { "related pair" } else { "mention" }
}

/// The problems of `text` (contracts/files.md table), sorted by line.
pub fn problems(text: &str) -> Vec<NotlinksProblem> {
    let c = record_file::check::<Notlink>(text);
    let mut out = Vec::new();
    if let Some(line) = c.not_canonical {
        out.push(NotlinksProblem {
            code: ProblemCode::NotCanonical.as_str(),
            line: Some(line),
            lines: None,
            message: format!(
                "plumb.notlinks is not in canonical form at line {line} (unsorted, duplicate or misplaced header lines, as after a union merge); run plumb notlink --normalize"
            ),
        });
    }
    for group in c.conflicts {
        let shown: Vec<String> = group.iter().map(ToString::to_string).collect();
        out.push(NotlinksProblem {
            code: ProblemCode::Conflict.as_str(),
            line: group.first().copied(),
            message: format!(
                "plumb.notlinks lines {} record the same {} with different reasons; delete one of them by hand, then run plumb notlink --normalize",
                shown.join(", "),
                conflict_subject(text, &group)
            ),
            lines: Some(group),
        });
    }
    for m in c.malformed {
        out.push(NotlinksProblem {
            code: ProblemCode::Malformed.as_str(),
            line: Some(m.line),
            lines: None,
            message: format!(
                "plumb.notlinks line {} is malformed ({}); fix it by hand",
                m.line, m.message
            ),
        });
    }
    out.sort_by(|a, b| (a.line, a.code).cmp(&(b.line, b.code)));
    out
}

/// The input errors of a malformed `plumb.notlinks` for the mention-state readers (FR-025 (a)).
pub fn input_errors(text: &str) -> Vec<InputError> {
    record_file::read::<Notlink>(text)
        .1
        .into_iter()
        .map(|m| InputError {
            path: NOTLINKS_FILE.into(),
            kind: InputErrorKind::Notlinks,
            line: Some(m.line),
            message: m.message,
        })
        .collect()
}

/// The problems of the corpus's `plumb.notlinks` as loaded by a reader (empty when the file is
/// absent or not loaded); a file that cannot be read is one `notlinks.malformed` problem
/// without a line.
pub fn corpus_problems(corpus: &Corpus) -> Vec<NotlinksProblem> {
    if let Some(message) = &corpus.notlinks_unreadable {
        return vec![NotlinksProblem {
            code: ProblemCode::Malformed.as_str(),
            line: None,
            lines: None,
            message: format!("plumb.notlinks cannot be read ({message})"),
        }];
    }
    corpus.notlinks.as_deref().map(problems).unwrap_or_default()
}

/// FR-025 (b): the `notlinks_problems` of an advisory reader and whether its mention list is
/// complete (no malformed line, file readable).
pub fn advisory_state(corpus: &Corpus) -> (Vec<NotlinksProblem>, bool) {
    let problems = corpus_problems(corpus);
    let ok = !problems.iter().any(NotlinksProblem::is_malformed);
    (problems, ok)
}

/// The keys of the valid records of the corpus (conflicting records included: the key still
/// dismisses). Empty when the file is absent or not loaded.
pub fn keys(corpus: &Corpus) -> BTreeSet<OwnedKey> {
    corpus
        .notlinks
        .as_deref()
        .map(read)
        .unwrap_or_default()
        .iter()
        .filter(|r| !r.is_related())
        .map(Notlink::owned_key)
        .collect()
}

/// 010 D2 (research R9): the `related` records of the corpus as (from, to) pairs, in file
/// order (empty when the file is absent or not loaded). Read by `plumb related` only.
pub fn related_pairs(corpus: &Corpus) -> Vec<(String, String)> {
    corpus
        .notlinks
        .as_deref()
        .map(read)
        .unwrap_or_default()
        .into_iter()
        .filter(Notlink::is_related)
        .map(|r| (r.from, r.to))
        .collect()
}

/// contracts/cli.md `unused_notlinks`: a record that applies to no current mention.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct UnusedNotlink {
    pub from: String,
    pub to: String,
    pub text: String,
    pub reason: String,
    /// The record's 1-based line in `plumb.notlinks` (its first line when repeated).
    pub line: u32,
}

/// The records of the corpus whose key is not in `used` (the keys of the dismissed mentions),
/// sorted by (from, to, text, reason), each once.
pub fn unused(corpus: &Corpus, used: &BTreeSet<OwnedKey>) -> Vec<UnusedNotlink> {
    let Some(text) = corpus.notlinks.as_deref() else {
        return Vec::new();
    };
    let mut out: Vec<UnusedNotlink> = record_file::read::<Notlink>(text)
        .0
        .into_iter()
        // 010 FR-060: a `related` record is never an unused mention record.
        .filter(|(_, r)| !r.is_related() && !used.contains(&r.owned_key()))
        .map(|(line, r)| UnusedNotlink {
            from: r.from,
            to: r.to,
            text: r.text,
            reason: r.reason,
            line,
        })
        .collect();
    out.sort();
    out.dedup_by(|a, b| {
        (&a.from, &a.to, &a.text, &a.reason) == (&b.from, &b.to, &b.text, &b.reason)
    });
    out
}

/// Why a `notlink` operation was refused (contracts/cli.md; codes `notlink.*`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct NotlinkRefusal {
    pub code: &'static str,
    pub message: String,
}

/// The `result` of `plumb notlink` (contracts/cli.md, as `ack`'s).
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct NotlinkResult {
    pub added: Vec<Notlink>,
    pub pruned: Vec<Notlink>,
    /// `plumb.notlinks` was rewritten into canonical form (`--normalize`).
    pub normalized: bool,
    pub refused: Option<NotlinkRefusal>,
    /// The problems of `plumb.notlinks` as read (FR-025).
    pub notlinks_problems: Vec<NotlinksProblem>,
}

/// A `notlink` run: the result, the new `plumb.notlinks` text to write (only when it changes)
/// and the input state.
#[derive(Clone, Debug)]
pub struct NotlinkRun {
    pub result: NotlinkResult,
    pub text: Option<String>,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

impl NotlinkRun {
    /// What the run writes: `plumb.notlinks` only.
    pub fn plan(&self) -> crate::edit::EditPlan {
        crate::edit::EditPlan {
            notlinks: self.text.clone(),
            ..crate::edit::EditPlan::default()
        }
    }
}

fn run(corpus: &Corpus, mut result: NotlinkResult, text: Option<String>) -> NotlinkRun {
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    // The problems of the file as it is after the run (as read when nothing is written).
    result.notlinks_problems = match &text {
        Some(t) => problems(t),
        None => corpus_problems(corpus),
    };
    NotlinkRun {
        complete: corpus.input_errors.is_empty(),
        result,
        text,
        errors,
    }
}

fn refuse(corpus: &Corpus, code: &'static str, message: String) -> NotlinkRun {
    run(
        corpus,
        NotlinkResult {
            refused: Some(NotlinkRefusal { code, message }),
            ..NotlinkResult::default()
        },
        None,
    )
}

/// Before any write: no malformed line (the canonical rewrite would drop it) and no conflict.
fn writable(corpus: &Corpus) -> Result<(), Box<NotlinkRun>> {
    if let Some(m) = &corpus.notlinks_unreadable {
        return Err(Box::new(refuse(
            corpus,
            "notlink.malformed",
            format!("plumb.notlinks cannot be read ({m}); nothing was written"),
        )));
    }
    let Some(text) = corpus.notlinks.as_deref() else {
        return Ok(());
    };
    let c = record_file::check::<Notlink>(text);
    if let Some(m) = c.malformed.first() {
        return Err(Box::new(refuse(
            corpus,
            "notlink.malformed",
            format!(
                "plumb.notlinks line {} is malformed ({}); fix it by hand first",
                m.line, m.message
            ),
        )));
    }
    if let Some(group) = c.conflicts.first() {
        let lines: Vec<String> = group.iter().map(ToString::to_string).collect();
        return Err(Box::new(refuse(
            corpus,
            "notlink.conflict",
            format!(
                "plumb.notlinks lines {} record the same {} with different reasons; delete one of them by hand, then run plumb notlink --normalize",
                lines.join(", "),
                conflict_subject(text, group)
            ),
        )));
    }
    Ok(())
}

/// What to record.
pub struct NotlinkRequest<'a> {
    pub from: &'a str,
    pub to: &'a str,
    pub text: &'a str,
    pub reason: &'a str,
}

/// `plumb notlink <from> <to> --text <text> --reason <reason>` (FR-024): refused unless a
/// current unlinked mention with the key exists; otherwise the record is added and the file
/// rewritten canonically. Never touches a knowledge file.
pub fn notlink(corpus: &Corpus, req: &NotlinkRequest<'_>) -> NotlinkRun {
    use crate::mentions::MentionStatus;
    if req.reason.trim().is_empty() {
        return refuse(
            corpus,
            "notlink.reason",
            "a non-empty --reason is required: say why the text is not a link".into(),
        );
    }
    let citation = is_citation_target(req.to);
    let path = req.to == PATH_TARGET;
    if Address::parse(req.from).is_none()
        || (Address::parse(req.to).is_none() && !citation && !path)
    {
        return refuse(
            corpus,
            "notlink.address",
            "the mentioning and the mentioned item must be addresses `<id>[#<anchor>]` (the mentioned item may also be `<numbering>:<key>` for an undefined citation, or `path:` for an unresolved path)".into(),
        );
    }
    // 008 FR-014: under `unresolved_paths = "finding"` no path can be recorded as not a link.
    if path && corpus.schema.mentions.unresolved_paths == crate::schema::PathRule::Finding {
        return refuse(
            corpus,
            "notlink.strict-paths",
            "plumb.toml sets [mentions] unresolved_paths = \"finding\": a path that names no file cannot be recorded as not a link; correct the path or create the file".into(),
        );
    }
    if let Err(r) = writable(corpus) {
        return *r;
    }
    let key: OwnedKey = (
        req.from.to_string(),
        req.to.to_string(),
        req.text.to_string(),
    );
    let parsed = corpus.parse();
    // 006 FR-035: an undefined citation (`to = <numbering>:<key>`).
    let status = if citation {
        use crate::mentions::CitationState;
        match crate::mentions::citation_state(corpus, &parsed, &key) {
            Some(CitationState::Strict) => {
                let numbering = req.to.split_once(':').map_or("", |(n, _)| n);
                return refuse(
                    corpus,
                    "notlink.strict-numbering",
                    format!(
                        "numbering `{numbering}` sets undefined = \"finding\": its undefined citations cannot be recorded as not a link; define the key in a register or correct the citation"
                    ),
                );
            }
            Some(CitationState::Open) => Some(MentionStatus::Unlinked),
            Some(CitationState::Dismissed) => Some(MentionStatus::Dismissed),
            None => None,
        }
    } else if path {
        // 008 FR-013: an unresolved path (`to = path:`, `text` the path as written).
        crate::mentions::unresolved_state(corpus, &parsed, &key).map(|s| match s {
            crate::mentions::CitationStatus::Open => MentionStatus::Unlinked,
            crate::mentions::CitationStatus::Dismissed => MentionStatus::Dismissed,
        })
    } else {
        crate::mentions::status_of(corpus, &parsed, &key)
    };
    match status {
        None => refuse(
            corpus,
            "notlink.no-mention",
            format!(
                "`{}` has no mention of `{}` with the text {}; run plumb mentions to see the current mentions and their exact text",
                req.from,
                req.to,
                serde_json::to_string(req.text).expect("strings serialize")
            ),
        ),
        Some(MentionStatus::Dismissed) => refuse(
            corpus,
            "notlink.already-dismissed",
            format!(
                "the mention of `{}` in `{}` is already recorded as not a link",
                req.to, req.from
            ),
        ),
        Some(MentionStatus::Linked | MentionStatus::Marked) => refuse(
            corpus,
            "notlink.not-unlinked",
            format!(
                "the mention of `{}` in `{}` is already linked or marked; nothing to record",
                req.to, req.from
            ),
        ),
        Some(MentionStatus::Unlinked) => {
            let new = Notlink {
                from: key.0,
                to: key.1,
                text: key.2,
                reason: req.reason.to_string(),
                kind: None,
            };
            let existing = corpus.notlinks.as_deref().map(read).unwrap_or_default();
            let text = render(existing.iter().chain(std::iter::once(&new)));
            run(
                corpus,
                NotlinkResult {
                    added: vec![new],
                    ..NotlinkResult::default()
                },
                Some(text),
            )
        }
    }
}

/// 010 D2 (spec FR-024, research R9): `plumb notlink <a> <b> --related --reason <why>`: record
/// that `a` and `b` are not related, so `plumb related` never lists the pair (in either
/// order). Both must be document or section addresses that resolve (`notlink.unknown`); the
/// pair need not be currently listed. Never touches a knowledge file.
pub fn notlink_related(corpus: &Corpus, from: &str, to: &str, reason: &str) -> NotlinkRun {
    if reason.trim().is_empty() {
        return refuse(
            corpus,
            "notlink.reason",
            "a non-empty --reason is required: say why the two are not related".into(),
        );
    }
    if let Err(r) = writable(corpus) {
        return *r;
    }
    let parsed = corpus.parse();
    for a in [from, to] {
        if !resolves(&parsed, a) {
            return refuse(
                corpus,
                "notlink.unknown",
                format!(
                    "`{a}` names no document or section of the corpus; give two addresses `<id>` or `<id>#<anchor>` that `plumb related` lists"
                ),
            );
        }
    }
    // 010 review 1: a pair `plumb related` never lists (the same item, or one containing the
    // other) is no candidate to reject.
    let (a, b) = (
        Address::parse(from).expect("resolves"),
        Address::parse(to).expect("resolves"),
    );
    let contains = |x: &Address, y: &Address| {
        parsed
            .documents
            .iter()
            .find(|d| d.id.as_ref().is_some_and(|i| i.as_str() == y.doc_id()))
            .is_some_and(|d| d.containers(y).contains(x))
    };
    if a == b || contains(&a, &b) || contains(&b, &a) {
        return refuse(
            corpus,
            "notlink.never-listed",
            format!(
                "`{from}` and `{to}` are the same item or one contains the other; plumb related never lists such a pair, so there is nothing to reject"
            ),
        );
    }
    let existing = corpus.notlinks.as_deref().map(read).unwrap_or_default();
    // 010 review 1: one record per pair, in either order (as `notlink.already-dismissed` for a
    // mention).
    if existing.iter().any(|r| {
        r.is_related() && ((r.from == from && r.to == to) || (r.from == to && r.to == from))
    }) {
        return refuse(
            corpus,
            "notlink.already-dismissed",
            format!("`{from}` and `{to}` are already recorded as not related in plumb.notlinks"),
        );
    }
    let new = Notlink {
        from: from.to_string(),
        to: to.to_string(),
        text: String::new(),
        reason: reason.to_string(),
        kind: Some(NotlinkKind::Related),
    };
    let text = render(existing.iter().chain(std::iter::once(&new)));
    run(
        corpus,
        NotlinkResult {
            added: vec![new],
            ..NotlinkResult::default()
        },
        Some(text),
    )
}

/// 010 research R9: `addr` is a document or section address that names a graph node.
fn resolves(parsed: &crate::Parsed, addr: &str) -> bool {
    Address::parse(addr).is_some_and(|a| !a.is_entry() && parsed.graph.node(&a).is_some())
}

/// `plumb notlink --prune` (FR-023): remove exactly the unused records (no current unlinked or
/// dismissed mention has their key); 010 research R9: a `related` record is removed only when
/// one of its addresses no longer resolves. Refused, as `ack --prune`, on a malformed line (it
/// would be dropped) and on conflicting lines (`notlink.conflict`, exit 1).
pub fn prune(corpus: &Corpus) -> NotlinkRun {
    if let Err(r) = writable(corpus) {
        return *r;
    }
    let Some(text) = corpus.notlinks.as_deref() else {
        return run(corpus, NotlinkResult::default(), None);
    };
    let parsed = corpus.parse();
    let used = crate::mentions::dismissed_keys(corpus, &parsed);
    let (kept, mut pruned): (Vec<Notlink>, Vec<Notlink>) = read(text).into_iter().partition(|r| {
        if r.is_related() {
            resolves(&parsed, &r.from) && resolves(&parsed, &r.to)
        } else {
            used.contains(&r.owned_key())
        }
    });
    pruned.sort();
    pruned.dedup();
    let out = (!pruned.is_empty()).then(|| render(&kept));
    run(
        corpus,
        NotlinkResult {
            pruned,
            ..NotlinkResult::default()
        },
        out,
    )
}

/// `plumb notlink --normalize`: rewrite `plumb.notlinks` canonically. Refused on conflicts or
/// malformed lines; `normalized` is false (nothing written) when canonical or absent.
pub fn normalize(corpus: &Corpus) -> NotlinkRun {
    if let Err(r) = writable(corpus) {
        return *r;
    }
    let Some(text) = corpus.notlinks.as_deref() else {
        return run(corpus, NotlinkResult::default(), None);
    };
    let canonical = render(&read(text));
    let changed = canonical != text;
    run(
        corpus,
        NotlinkResult {
            normalized: changed,
            ..NotlinkResult::default()
        },
        changed.then_some(canonical),
    )
}

/// `rename-id` (FR-025 (c)): `text` with every well-formed record's `from` and `to` that `map`
/// renames rewritten, in canonical form, and the malformed lines kept byte for byte after the
/// records (in their order); `None` when no record changes (the file is then not written).
/// Never refuses. Also returns the malformed lines' problems (for `notlinks_problems`).
pub fn rename(
    text: &str,
    map: &dyn Fn(&Address) -> Option<Address>,
) -> (Option<String>, Vec<NotlinksProblem>) {
    let (records, malformed) = record_file::read::<Notlink>(text);
    let kept: Vec<NotlinksProblem> = problems(text)
        .into_iter()
        .filter(NotlinksProblem::is_malformed)
        .collect();
    let mut changed = false;
    let renamed: Vec<Notlink> = records
        .into_iter()
        .map(|(_, mut r)| {
            for x in [&mut r.from, &mut r.to] {
                if let Some(new) = Address::parse(x).and_then(|a| map(&a)) {
                    *x = new.as_str().to_string();
                    changed = true;
                }
            }
            r
        })
        .collect();
    if !changed {
        return (None, kept);
    }
    let mut out = render(&renamed);
    for m in malformed {
        out.push_str(&m.text);
        out.push('\n');
    }
    (Some(out), kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "{\"plumb_notlinks\":1}";

    #[test]
    fn record_lines_and_malformed_cases() {
        let r = Notlink {
            from: "a#s".into(),
            to: "b".into(),
            text: "B \"x\"".into(),
            reason: "r".into(),
            kind: None,
        };
        assert_eq!(
            r.line(),
            "{\"from\":\"a#s\",\"to\":\"b\",\"text\":\"B \\\"x\\\"\",\"reason\":\"r\"}"
        );
        let text = format!(
            "{H}\n{}\nnot json\n{{\"from\":\"a\",\"to\":\"b\",\"text\":\"t\"}}\n{{\"from\":\"a\",\"to\":\"b\",\"text\":\"t\",\"reason\":\" \"}}\n{{\"from\":\"A B\",\"to\":\"b\",\"text\":\"t\",\"reason\":\"r\"}}\n{{\"from\":\"a\",\"to\":\"Adr:1\",\"text\":\"t\",\"reason\":\"r\"}}\n{{\"from\":\"a\",\"to\":\"adr:ADR-1\",\"text\":\"t\",\"reason\":\"r\",\"x\":1}}\n{{\"from\":\"a\",\"to\":\"adr:ADR-100\",\"text\":\"ADR-100\",\"reason\":\"r\"}}\n",
            r.line()
        );
        let p = problems(&text);
        let malformed: Vec<u32> = p
            .iter()
            .filter(|p| p.is_malformed())
            .filter_map(|p| p.line)
            .collect();
        assert_eq!(malformed, [3, 4, 5, 6, 7, 8]);
        assert_eq!(read(&text).len(), 2);
    }

    #[test]
    fn rename_keeps_malformed_lines() {
        let text = format!(
            "{H}\n{{\"from\":\"old#s\",\"to\":\"b\",\"text\":\"t\",\"reason\":\"r\"}}\n  broken line\n{{\"from\":\"a\",\"to\":\"adr:old\",\"text\":\"old\",\"reason\":\"r\"}}\n"
        );
        let map = |a: &Address| {
            (a.doc_id() == "old")
                .then(|| Address::parse(&a.as_str().replacen("old", "new", 1)).unwrap())
        };
        let (out, kept) = rename(&text, &map);
        assert_eq!(
            out.unwrap(),
            format!(
                "{H}\n{{\"from\":\"a\",\"to\":\"adr:old\",\"text\":\"old\",\"reason\":\"r\"}}\n{{\"from\":\"new#s\",\"to\":\"b\",\"text\":\"t\",\"reason\":\"r\"}}\n  broken line\n"
            )
        );
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].line, Some(3));
        assert_eq!(rename(&text, &|_| None).0, None);
    }

    /// 010 T018 (research R9): the `related` form: exactly from, to, kind `related`, reason;
    /// two non-entry addresses; no `text`. Mention readers skip it; rename-id renames it.
    #[test]
    fn related_records_parse_and_rename() {
        let r = Notlink {
            from: "b".into(),
            to: "a#s".into(),
            text: String::new(),
            reason: "r".into(),
            kind: Some(NotlinkKind::Related),
        };
        assert_eq!(
            r.line(),
            "{\"from\":\"b\",\"to\":\"a#s\",\"kind\":\"related\",\"reason\":\"r\"}"
        );
        let text = format!(
            "{H}\n{}\n{{\"from\":\"a\",\"to\":\"b\",\"kind\":\"other\",\"reason\":\"r\"}}\n{{\"from\":\"a\",\"to\":\"b\",\"kind\":\"related\",\"text\":\"t\",\"reason\":\"r\"}}\n{{\"from\":\"a\",\"to\":\"b\",\"kind\":\"related\",\"reason\":\"\"}}\n{{\"from\":\"a\",\"to\":\"reg@E1\",\"kind\":\"related\",\"reason\":\"r\"}}\n{{\"from\":\"a\",\"to\":\"adr:ADR-1\",\"kind\":\"related\",\"reason\":\"r\"}}\n",
            r.line()
        );
        let p = problems(&text);
        let malformed: Vec<u32> = p
            .iter()
            .filter(|p| p.is_malformed())
            .filter_map(|p| p.line)
            .collect();
        assert_eq!(malformed, [3, 4, 5, 6, 7]);
        let records = read(&text);
        assert_eq!(records.len(), 1);
        assert!(records[0].is_related());
        let map = |a: &Address| {
            (a.doc_id() == "a").then(|| Address::parse(&a.as_str().replacen('a', "z", 1)).unwrap())
        };
        let one = format!("{H}\n{}\n", r.line());
        assert_eq!(
            rename(&one, &map).0.unwrap(),
            format!(
                "{H}\n{{\"from\":\"b\",\"to\":\"z#s\",\"kind\":\"related\",\"reason\":\"r\"}}\n"
            )
        );
    }

    /// 010 review 1: a conflict of two related records names a pair, not a mention.
    #[test]
    fn related_conflict_names_the_pair() {
        let text = format!(
            "{H}\n{{\"from\":\"a\",\"to\":\"b\",\"kind\":\"related\",\"reason\":\"r1\"}}\n{{\"from\":\"a\",\"to\":\"b\",\"kind\":\"related\",\"reason\":\"r2\"}}\n{{\"from\":\"c\",\"to\":\"d\",\"text\":\"t\",\"reason\":\"r1\"}}\n{{\"from\":\"c\",\"to\":\"d\",\"text\":\"t\",\"reason\":\"r2\"}}\n"
        );
        let p: Vec<String> = problems(&text)
            .into_iter()
            .filter(|p| p.code == "notlinks.conflict")
            .map(|p| p.message)
            .collect();
        assert_eq!(p.len(), 2, "{p:?}");
        assert!(
            p[0].contains("lines 2, 3 record the same related pair"),
            "{}",
            p[0]
        );
        assert!(!p[0].contains("mention"), "{}", p[0]);
        assert!(
            p[1].contains("lines 4, 5 record the same mention"),
            "{}",
            p[1]
        );
    }
}
