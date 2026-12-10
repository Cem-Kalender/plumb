//! 006 US4 (FR-040–FR-047; contracts/files.md "Review file"; research R11): `plumb mentions
//! --review` renders the current suggestions as review lines, and `plumb mentions --apply`
//! applies a reviewed file: every `accept` exactly as `plumb link` would write it, every
//! `reject` exactly as `plumb notlink` would, all or nothing.
//!
//! Apply: parse every line → check every line (contracts/files.md, precedence in
//! [`Code`]'s order) → the accepted links as in-memory text edits in key order (each sees the
//! previous ones, as successive `link` calls would; `edit::link`'s split (a) and (b)) → one
//! validation of the result, every finding the edits introduce attributed to the review lines
//! that caused it (`review.link-refused`) → the rejections as one canonical `plumb.notlinks`.
//! Nothing is planned when any line is refused.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::edit::link::{introduced, source_document, syntax_checks, text_edit};
use crate::edit::{ByteEdit, EditEntry, EditPlan, FileEdit, Refusal};
use crate::impact::TargetError;
use crate::mentions::{CitationStatus, MentionStatus, MentionsRequest};
use crate::model::{Address, RelPath};
use crate::notlinks::{Notlink, NotlinksProblem, OwnedKey};
use crate::schema::{ConstraintKind, Selector, UndefinedRule};
use crate::validate::finding::{Finding, RuleCode};
use crate::validate::validate_parsed;
use crate::{Corpus, InputError, Parsed};

/// The first line of every review file.
pub const REVIEW_HEADER: &str = "{\"plumb_review\":1}";

/// One location of a suggestion (path, line, column of an occurrence).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ReviewLocation {
    pub path: RelPath,
    pub line: u32,
    pub column: u32,
}

/// data-model.md `ReviewLine`: one suggestion key to decide. Field order is the line's key
/// order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ReviewLine {
    /// The mentioning item's address.
    pub from: String,
    /// The mentioned item's address, or `<numbering>:<key>` for an undefined citation.
    pub to: String,
    /// The matched text, as `plumb mentions` shows it.
    pub text: String,
    /// `address`, `name`, `term`, `path`, `key`, `undefined` or (008) `unresolved`.
    pub kind: &'static str,
    /// The suggested reference type (003 FR-006), or `null`. Never applied implicitly: an
    /// accept names its `type`. 012 FR-045: `null` for a mention in a generated file.
    pub suggested_type: Option<String>,
    /// Every occurrence with this key, sorted by (path, line, column).
    pub locations: Vec<ReviewLocation>,
    /// 012 FR-030 (advisory): for a path key, the other files its locations' readings name
    /// (the union of their mentions' `other_candidates`, sorted by `path`, each once); omitted
    /// when empty. A mention marker naming one of them selects it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_candidates: Vec<crate::mentions::OtherCandidate>,
    /// 012 FR-045: `true` when the mentioning item is in a generated file (`[corpus]
    /// generated`): an accept is refused (`review.link-refused`, rule `generated.file`); reject
    /// it, or declare the reference in the file's source. Omitted when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub generated: bool,
    /// Always `null`: the agent fills in `"accept"` (with `type`) or `"reject"` (with `reason`).
    pub decision: (),
}

impl ReviewLine {
    /// The line as written in the review file (one JSON object, no line break).
    pub fn to_line(&self) -> String {
        serde_json::to_string(self).expect("review lines serialize")
    }
}

/// The `result` of `plumb mentions --review` (contracts/cli.md).
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ReviewResult {
    /// The review lines, sorted by key (without the header line).
    pub lines: Vec<ReviewLine>,
    /// A narrowing target that was refused (exit 1); `lines` is then empty.
    pub refused: Option<TargetError>,
    /// The problems of `plumb.notlinks` as read (FR-025).
    pub notlinks_problems: Vec<NotlinksProblem>,
}

/// A `--review` run.
#[derive(Clone, Debug)]
pub struct ReviewRun {
    pub result: ReviewResult,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

impl ReviewRun {
    /// The review file: the header, then one line per suggestion key.
    pub fn file(&self) -> String {
        let mut s = String::from(REVIEW_HEADER);
        s.push('\n');
        for l in &self.result.lines {
            s.push_str(&l.to_line());
            s.push('\n');
        }
        s
    }
}

/// `plumb mentions --review [<target>…] [--touched]` (FR-040): the unlinked mentions of
/// `plumb mentions` (same narrowing) and its open undefined citations of advisory numberings
/// (kind `undefined`, reject-only), one line per key, sorted by key.
pub fn review(corpus: &Corpus, targets: &[String], touched: bool) -> ReviewRun {
    let m = crate::mentions::mentions(
        corpus,
        &MentionsRequest {
            targets,
            touched,
            all: false,
        },
    );
    let mut by_key: BTreeMap<OwnedKey, ReviewLine> = BTreeMap::new();
    for e in &m.result.entries {
        if e.status != MentionStatus::Unlinked {
            continue;
        }
        let key = (
            e.source.as_str().to_string(),
            e.target.as_str().to_string(),
            e.text.clone(),
        );
        let line = by_key.entry(key.clone()).or_insert_with(|| ReviewLine {
            from: key.0.clone(),
            to: key.1.clone(),
            text: key.2.clone(),
            kind: e.kind.as_str(),
            // 012 FR-045: no suggested type for a mention in a generated file (an accept is
            // refused there); a key's locations are all in its mentioning item's file.
            suggested_type: if e.generated {
                None
            } else {
                e.ref_type.clone()
            },
            locations: Vec::new(),
            other_candidates: Vec::new(),
            generated: false,
            decision: (),
        });
        line.locations.push(ReviewLocation {
            path: e.path.clone(),
            line: e.line,
            column: e.column,
        });
        line.other_candidates
            .extend(e.other_candidates.iter().cloned());
        line.generated |= e.generated;
    }
    // 006 FR-035, FR-040: open undefined citations of advisory numberings (reject-only; a strict
    // numbering's have no `notlink_command` and get no line).
    for u in &m.result.undefined {
        if u.status != CitationStatus::Open || u.notlink_command.is_none() {
            continue;
        }
        let key = crate::mentions::citation_key(u);
        let line = by_key.entry(key.clone()).or_insert_with(|| ReviewLine {
            from: key.0.clone(),
            to: key.1.clone(),
            text: key.2.clone(),
            kind: "undefined",
            suggested_type: None,
            locations: Vec::new(),
            other_candidates: Vec::new(),
            generated: false,
            decision: (),
        });
        line.locations.push(ReviewLocation {
            path: u.path.clone(),
            line: u.line,
            column: u.column,
        });
    }
    // 008 FR-013: open unresolved paths (reject-only; under `unresolved_paths = "finding"` they
    // have no `notlink_command` and get no line).
    for u in &m.result.unresolved_paths {
        if u.status != CitationStatus::Open || u.notlink_command.is_none() {
            continue;
        }
        let key = crate::mentions::path_key(u);
        let line = by_key.entry(key.clone()).or_insert_with(|| ReviewLine {
            from: key.0.clone(),
            to: key.1.clone(),
            text: key.2.clone(),
            kind: "unresolved",
            suggested_type: None,
            locations: Vec::new(),
            other_candidates: Vec::new(),
            generated: false,
            decision: (),
        });
        line.locations.push(ReviewLocation {
            path: u.path.clone(),
            line: u.line,
            column: u.column,
        });
    }
    let lines = by_key
        .into_values()
        .map(|mut l| {
            l.locations.sort();
            l.locations.dedup();
            l.other_candidates.sort();
            l.other_candidates.dedup();
            l
        })
        .collect();
    ReviewRun {
        result: ReviewResult {
            lines,
            refused: m.result.refused,
            notlinks_problems: m.result.notlinks_problems,
        },
        complete: m.complete,
        errors: m.errors,
    }
}

/// The refusal codes of contracts/files.md, in precedence order (the first that applies to a
/// line wins).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Code {
    Header,
    Malformed,
    StrictNumbering,
    /// 008 FR-014: a `path:` line under `unresolved_paths = "finding"`.
    StrictPaths,
    UnknownKey,
    Undecided,
    Conflict,
    AcceptUndefined,
    /// 008 FR-013: an accept of an unresolved path.
    AcceptUnresolved,
    MissingType,
    MissingReason,
    LinkRefused,
    /// `plumb.notlinks` has conflicting records, so the rejections cannot be written (as
    /// `plumb notlink` refuses, contracts/files.md table).
    NotlinksConflict,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::Header => "review.header",
            Code::Malformed => "review.malformed",
            Code::StrictNumbering => "review.strict-numbering",
            Code::StrictPaths => "review.strict-paths",
            Code::UnknownKey => "review.unknown-key",
            Code::Undecided => "review.undecided",
            Code::Conflict => "review.conflict",
            Code::AcceptUndefined => "review.accept-undefined",
            Code::AcceptUnresolved => "review.accept-unresolved",
            Code::MissingType => "review.missing-type",
            Code::MissingReason => "review.missing-reason",
            Code::LinkRefused => "review.link-refused",
            Code::NotlinksConflict => "notlinks.conflict",
        }
    }
}

/// data-model.md `LineRefusal`: one bad line of a review file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct LineRefusal {
    /// The 1-based line of the review file.
    pub line: u32,
    /// `review.…` (contracts/files.md), or `notlinks.conflict`.
    pub code: &'static str,
    pub message: String,
    /// `review.link-refused`: the rule of the refusal `plumb link` would give.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<RuleCode>,
    /// `review.link-refused`: the file of that refusal, when it is at a place in a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<RelPath>,
    /// `review.link-refused`: the refused value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// The refused lines of an apply.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ApplyRefused {
    /// Every bad line once, sorted by line.
    pub lines: Vec<LineRefusal>,
}

/// The `result` of `plumb mentions --apply` (contracts/cli.md; data-model.md `ApplyOutcome`).
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ApplyResult {
    /// The written paths, sorted, as `link`'s `edits`; empty when refused or nothing changes.
    pub edits: Vec<EditEntry>,
    /// Suggestion keys accepted and linked by this run.
    pub accepted: usize,
    /// Suggestion keys rejected and recorded in `plumb.notlinks` by this run.
    pub rejected: usize,
    /// Keys of the file that were already linked (nothing written for them).
    pub already_linked: usize,
    /// Keys of the file that were already dismissed: a `plumb.notlinks` record or a mention
    /// marker (nothing written for them).
    pub already_dismissed: usize,
    /// Current suggestions the file does not name (left as they are).
    pub undecided: usize,
    /// Present when any line is bad: nothing was written.
    pub refused: Option<ApplyRefused>,
    /// The problems of `plumb.notlinks` as read (FR-025).
    pub notlinks_problems: Vec<NotlinksProblem>,
}

/// An apply run: the result and what to write (empty when refused or input errors).
#[derive(Clone, Debug, Default)]
pub struct ApplyRun {
    pub result: ApplyResult,
    pub plan: EditPlan,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// The state of a current suggestion key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// An unlinked mention (or an open undefined citation of an advisory numbering).
    Open,
    Linked,
    /// Dismissed by a `plumb.notlinks` record or covered by a mention marker.
    Dismissed,
}

#[derive(Clone, Copy, Debug)]
struct Suggestion {
    state: State,
    /// An undefined citation (`to` is `<numbering>:<key>`): reject only.
    undefined: bool,
    /// 008: an unresolved path (`to` is `path:`): reject only.
    unresolved: bool,
}

/// Every current suggestion key with its state: the mentions of the corpus (any status; the
/// best status per key, unlinked first, as `plumb notlink` decides).
fn suggestions(corpus: &Corpus, parsed: &Parsed) -> BTreeMap<OwnedKey, Suggestion> {
    let rank = |s: MentionStatus| match s {
        MentionStatus::Unlinked => 0,
        MentionStatus::Dismissed => 1,
        MentionStatus::Marked => 2,
        MentionStatus::Linked => 3,
    };
    let mut best: BTreeMap<OwnedKey, MentionStatus> = BTreeMap::new();
    let (mentions, undefined, unresolved) = crate::mentions::all_suggestions(corpus, parsed);
    // 006 FR-035: undefined citations of advisory numberings are suggestions too (open or
    // dismissed); a strict numbering's are not (its lines are `review.strict-numbering`).
    let citations = undefined
        .iter()
        .filter(|u| u.notlink_command.is_some())
        .map(|u| {
            let (k0, k1, k2) = crate::mentions::citation_key(u);
            let status = match u.status {
                CitationStatus::Open => MentionStatus::Unlinked,
                CitationStatus::Dismissed => MentionStatus::Dismissed,
            };
            (k0, k1, k2, status)
        });
    // 008 FR-013: unresolved paths are suggestions too (open or dismissed), advisory only.
    let paths = unresolved
        .iter()
        .filter(|u| u.notlink_command.is_some())
        .map(|u| {
            let (k0, k1, k2) = crate::mentions::path_key(u);
            let status = match u.status {
                CitationStatus::Open => MentionStatus::Unlinked,
                CitationStatus::Dismissed => MentionStatus::Dismissed,
            };
            (k0, k1, k2, status)
        });
    let all = mentions
        .into_iter()
        .map(|m| {
            (
                m.source.as_str().to_string(),
                m.target.as_str().to_string(),
                m.text,
                m.status,
            )
        })
        .chain(citations)
        .chain(paths);
    for (from, to, text, status) in all {
        best.entry((from, to, text))
            .and_modify(|s| {
                if rank(status) < rank(*s) {
                    *s = status;
                }
            })
            .or_insert(status);
    }
    best.into_iter()
        .map(|(k, s)| {
            let state = match s {
                MentionStatus::Unlinked => State::Open,
                MentionStatus::Linked => State::Linked,
                MentionStatus::Marked | MentionStatus::Dismissed => State::Dismissed,
            };
            let unresolved = k.1 == crate::notlinks::PATH_TARGET;
            let undefined = Address::parse(&k.1).is_none() && !unresolved;
            (
                k,
                Suggestion {
                    state,
                    undefined,
                    unresolved,
                },
            )
        })
        .collect()
}

/// A decision as written (contracts/files.md "Lines read by `--apply`").
#[derive(Clone, Debug, PartialEq, Eq)]
enum Choice {
    /// `"decision": null`.
    Null,
    Accept(Option<String>),
    Reject(Option<String>),
}

#[derive(Clone, Debug)]
struct Line {
    line: u32,
    key: OwnedKey,
    choice: Choice,
}

/// A line as an object with the key and a decision, or why it is malformed.
fn parse_line(text: &str) -> Result<(OwnedKey, Choice), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not JSON ({e})"))?;
    let Value::Object(o) = v else {
        return Err("not a JSON object".into());
    };
    let field = |k: &str| match o.get(k) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(format!("`{k}` must be a string")),
        None => Err(format!("`{k}` is missing")),
    };
    let key = (field("from")?, field("to")?, field("text")?);
    let optional = |o: &Map<String, Value>, k: &str| match o.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("`{k}` must be a string")),
    };
    let choice = match o.get("decision") {
        None => return Err("`decision` is missing".into()),
        Some(Value::Null) => Choice::Null,
        Some(Value::String(d)) if d == "accept" => Choice::Accept(optional(&o, "type")?),
        Some(Value::String(d)) if d == "reject" => Choice::Reject(optional(&o, "reason")?),
        Some(_) => return Err("`decision` must be \"accept\" or \"reject\"".into()),
    };
    // `type` and `reason` of the other decision are ignored, but must not be of a wrong type.
    optional(&o, "type")?;
    optional(&o, "reason")?;
    Ok((key, choice))
}

/// The decision a line names, for comparing repeats: an accept's type, a reject's reason.
fn same_decision(a: &Choice, b: &Choice) -> bool {
    a == b
}

fn show(key: &OwnedKey) -> String {
    format!(
        "`{}` → `{}` with the text {}",
        key.0,
        key.1,
        serde_json::to_string(&key.2).expect("strings serialize")
    )
}

fn refusal(line: u32, code: Code, message: String) -> LineRefusal {
    LineRefusal {
        line,
        code: code.as_str(),
        message,
        rule: None,
        path: None,
        value: None,
    }
}

fn link_refusal(line: u32, r: &Refusal) -> LineRefusal {
    LineRefusal {
        line,
        code: Code::LinkRefused.as_str(),
        message: format!("plumb link would refuse: {}; {}", r.message, r.fix),
        rule: Some(r.rule),
        path: r.path.clone(),
        value: Some(r.value.clone()),
    }
}

/// Whether `to` is an undefined citation of a numbering with `undefined = "finding"`.
fn strict_citation(corpus: &Corpus, to: &str) -> bool {
    crate::notlinks::is_citation_target(to)
        && to.split_once(':').is_some_and(|(n, _)| {
            corpus
                .schema
                .numberings
                .get(n)
                .is_some_and(|x| x.undefined == UndefinedRule::Finding)
        })
}

/// An accept applied in memory: its review lines, the source file, and the reference.
struct Applied {
    lines: Vec<u32>,
    path: RelPath,
    source: Address,
    ref_type: String,
    target: String,
}

/// `plumb mentions --apply` (FR-042–FR-045) on the review file `text`.
pub fn apply(corpus: &Corpus, text: &str) -> ApplyRun {
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    if !errors.is_empty() {
        // Input errors make every edit unsafe (as for `link`): nothing is checked or planned.
        return ApplyRun {
            result: ApplyResult {
                notlinks_problems: crate::notlinks::corpus_problems(corpus),
                ..ApplyResult::default()
            },
            complete: false,
            errors,
            ..ApplyRun::default()
        };
    }
    let parsed = corpus.parse();
    let states = suggestions(corpus, &parsed);
    let mut bad: BTreeMap<u32, LineRefusal> = BTreeMap::new();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut raw: Vec<(u32, &str)> = text
        .split('\n')
        .enumerate()
        .map(|(i, l)| ((i + 1) as u32, l.strip_suffix('\r').unwrap_or(l)))
        .collect();
    if raw.last().is_some_and(|(_, l)| l.is_empty()) {
        raw.pop();
    }
    let header_ok = raw.first().is_some_and(|(_, l)| {
        serde_json::from_str::<Value>(l).ok() == Some(serde_json::json!({"plumb_review": 1}))
    });
    if !header_ok {
        bad.insert(
            1,
            refusal(
                1,
                Code::Header,
                format!(
                    "the first line must be {REVIEW_HEADER}, as `plumb mentions --review` writes it"
                ),
            ),
        );
    }
    // Lines with a key and a decision that passed the per-line checks.
    let mut lines: Vec<Line> = Vec::new();
    for &(n, l) in raw.iter().skip(1) {
        if l.trim().is_empty() {
            continue;
        }
        let (key, choice) = match parse_line(l) {
            Ok(x) => x,
            Err(m) => {
                bad.insert(
                    n,
                    refusal(
                        n,
                        Code::Malformed,
                        format!(
                            "{m}; a line needs the strings `from`, `to`, `text` and a `decision`"
                        ),
                    ),
                );
                continue;
            }
        };
        if strict_citation(corpus, &key.1) {
            bad.insert(
                n,
                refusal(
                    n,
                    Code::StrictNumbering,
                    format!(
                        "{} is an undefined citation of a numbering whose undefined citations are findings; it cannot be dismissed: define the key or correct the citation",
                        show(&key)
                    ),
                ),
            );
            continue;
        }
        if key.1 == crate::notlinks::PATH_TARGET
            && corpus.schema.mentions.unresolved_paths == crate::schema::PathRule::Finding
        {
            bad.insert(
                n,
                refusal(
                    n,
                    Code::StrictPaths,
                    format!(
                        "{} is an unresolved path, and plumb.toml sets [mentions] unresolved_paths = \"finding\": it cannot be dismissed; correct the path or create the file",
                        show(&key)
                    ),
                ),
            );
            continue;
        }
        if !states.contains_key(&key) {
            bad.insert(
                n,
                refusal(
                    n,
                    Code::UnknownKey,
                    format!(
                        "no current mention has the key {}; the text changed since the review or never existed: run plumb mentions --review again",
                        show(&key)
                    ),
                ),
            );
            continue;
        }
        if choice == Choice::Null {
            bad.insert(
                n,
                refusal(
                    n,
                    Code::Undecided,
                    "the decision is null: write \"accept\" with a `type`, or \"reject\" with a `reason`, or delete the line to leave the suggestion undecided".into(),
                ),
            );
            continue;
        }
        lines.push(Line {
            line: n,
            key,
            choice,
        });
    }
    // review.conflict: one key, different decisions (exact repeats are allowed).
    let mut by_key: BTreeMap<&OwnedKey, Vec<&Line>> = BTreeMap::new();
    for l in &lines {
        by_key.entry(&l.key).or_default().push(l);
    }
    let mut decided: BTreeMap<OwnedKey, (Choice, Vec<u32>)> = BTreeMap::new();
    for (key, ls) in &by_key {
        if ls.iter().any(|l| !same_decision(&l.choice, &ls[0].choice)) {
            let shown: Vec<String> = ls.iter().map(|l| l.line.to_string()).collect();
            for l in ls {
                bad.insert(
                    l.line,
                    refusal(
                        l.line,
                        Code::Conflict,
                        format!(
                            "lines {} decide {} differently; keep one decision",
                            shown.join(", "),
                            show(key)
                        ),
                    ),
                );
            }
            continue;
        }
        decided.insert(
            (*key).clone(),
            (ls[0].choice.clone(), ls.iter().map(|l| l.line).collect()),
        );
    }
    let mut counts = ApplyResult::default();
    let mut accepts: Vec<(OwnedKey, String, Vec<u32>)> = Vec::new();
    let mut rejects: Vec<(Notlink, Vec<u32>)> = Vec::new();
    for (key, (choice, ls)) in &decided {
        let s = states[key];
        // contracts/files.md precedence: `review.accept-undefined` applies to an accept on an
        // undefined line whatever its state (open or already dismissed).
        if s.undefined && matches!(choice, Choice::Accept(_)) {
            let message = format!(
                "{} is an undefined citation: it can only be rejected (with a reason), or the key defined",
                show(key)
            );
            for &n in ls {
                bad.insert(n, refusal(n, Code::AcceptUndefined, message.clone()));
            }
            continue;
        }
        // 008: `review.accept-unresolved` directly after `review.accept-undefined`.
        if s.unresolved && matches!(choice, Choice::Accept(_)) {
            let message = format!(
                "{} is a path that names no file: it can only be rejected (with a reason), or the path corrected",
                show(key)
            );
            for &n in ls {
                bad.insert(n, refusal(n, Code::AcceptUnresolved, message.clone()));
            }
            continue;
        }
        match s.state {
            State::Linked => {
                counts.already_linked += 1;
                continue;
            }
            State::Dismissed => {
                counts.already_dismissed += 1;
                continue;
            }
            State::Open => {}
        }
        let code = match choice {
            Choice::Accept(None) => Some((
                Code::MissingType,
                "an accept needs a `type`: a reference type of plumb.toml".to_string(),
            )),
            Choice::Accept(Some(t)) if t.is_empty() => Some((
                Code::MissingType,
                "an accept needs a `type`: a reference type of plumb.toml".to_string(),
            )),
            Choice::Reject(r) if r.as_deref().is_none_or(|r| r.trim().is_empty()) => Some((
                Code::MissingReason,
                "a reject needs a non-empty `reason`: say why the text is not a link".to_string(),
            )),
            _ => None,
        };
        if let Some((code, message)) = code {
            for &n in ls {
                bad.insert(n, refusal(n, code, message.clone()));
            }
            continue;
        }
        match choice {
            Choice::Accept(Some(t)) => accepts.push((key.clone(), t.clone(), ls.clone())),
            Choice::Reject(Some(r)) => rejects.push((
                Notlink {
                    from: key.0.clone(),
                    to: key.1.clone(),
                    text: key.2.clone(),
                    reason: r.clone(),
                    kind: None,
                },
                ls.clone(),
            )),
            _ => unreachable!("checked above"),
        }
    }
    // The accepts in key order, each as `link` (a) + (b) on the texts so far.
    let mut texts: BTreeMap<RelPath, String> = BTreeMap::new();
    let mut applied: Vec<Applied> = Vec::new();
    for (key, ty, ls) in &accepts {
        let edit = syntax_checks(corpus, &key.0, ty, &key.1).and_then(|src| {
            let d = source_document(&parsed, &corpus.schema, &src, &key.0)?;
            // 012 FR-042: `link` would refuse a write into a generated file; so does the line.
            if corpus.is_generated(&d.path) {
                return Err(Box::new(crate::edit::generated_file(
                    &d.path,
                    crate::edit::GENERATED_LINK_FIX,
                )));
            }
            let current = texts
                .get(&d.path)
                .cloned()
                .unwrap_or_else(|| corpus.files()[&d.path].clone());
            let reparsed;
            let doc = if texts.contains_key(&d.path) {
                reparsed = crate::parse::parse_document(&d.path, &current, &corpus.schema);
                &reparsed
            } else {
                d
            };
            Ok((
                src.clone(),
                d.path.clone(),
                text_edit(doc, &current, &src, ty, &key.1)?,
            ))
        });
        match edit {
            Err(r) => {
                for &n in ls {
                    bad.insert(n, link_refusal(n, &r));
                }
            }
            Ok((_, _, None)) => {}
            Ok((source, path, Some(f))) => {
                texts.insert(path.clone(), f.after());
                applied.push(Applied {
                    lines: ls.clone(),
                    path,
                    source,
                    ref_type: ty.clone(),
                    target: key.1.clone(),
                });
            }
        }
    }
    // One validation of all edits; every introduced finding refuses the lines it is from.
    if !applied.is_empty() {
        let mut after = corpus.clone();
        for (p, t) in &texts {
            after.insert_file(p.clone(), t);
        }
        let after_parsed = after.parse();
        let before = validate_parsed(corpus, &parsed).result.findings;
        let found = validate_parsed(&after, &after_parsed).result.findings;
        let new = introduced(&before, &found);
        if !new.is_empty() {
            let at = reference_lines(&after_parsed, &applied);
            for f in &new {
                for i in attribute(corpus, &parsed, &applied, &at, f) {
                    for &n in &applied[i].lines {
                        bad.entry(n)
                            .or_insert_with(|| link_refusal(n, &Refusal::from(f)));
                    }
                }
            }
        }
    }
    // The rejections: refused, as by `plumb notlink`, while plumb.notlinks has conflicts.
    if !rejects.is_empty()
        && let Some(t) = corpus.notlinks.as_deref()
        && let Some(group) = crate::record_file::check::<Notlink>(t).conflicts.first()
    {
        let shown: Vec<String> = group.iter().map(ToString::to_string).collect();
        for (_, ls) in &rejects {
            for &n in ls {
                bad.entry(n).or_insert_with(|| {
                    refusal(
                        n,
                        Code::NotlinksConflict,
                        format!(
                            "plumb.notlinks lines {} record the same mention with different reasons, so no rejection can be written; delete one of them by hand, then run plumb notlink --normalize",
                            shown.join(", ")
                        ),
                    )
                });
            }
        }
    }
    let named: BTreeSet<&OwnedKey> = by_key.keys().copied().collect();
    let undecided = states
        .iter()
        .filter(|(k, s)| s.state == State::Open && !named.contains(k))
        .count();
    let notlinks_problems = crate::notlinks::corpus_problems(corpus);
    if !bad.is_empty() {
        return ApplyRun {
            result: ApplyResult {
                undecided,
                refused: Some(ApplyRefused {
                    lines: bad.into_values().collect(),
                }),
                notlinks_problems,
                ..ApplyResult::default()
            },
            complete: true,
            ..ApplyRun::default()
        };
    }
    let mut plan = EditPlan::default();
    for (p, t) in texts {
        let before = corpus.files()[&p].clone();
        if before == t {
            continue;
        }
        plan.files.push(FileEdit {
            path: p,
            kind: "modify",
            edits: vec![ByteEdit {
                start: 0,
                end: before.len(),
                text: t,
            }],
            before,
            raw: false,
        });
    }
    if !rejects.is_empty() {
        let existing = corpus
            .notlinks
            .as_deref()
            .map(crate::notlinks::read)
            .unwrap_or_default();
        let text = crate::notlinks::render(existing.iter().chain(rejects.iter().map(|(r, _)| r)));
        plan.notlinks = Some(text);
    }
    let mut edits = plan.entries();
    if corpus.notlinks.is_none() {
        // A first rejection creates plumb.notlinks.
        for e in &mut edits {
            if e.path.as_str() == crate::notlinks::NOTLINKS_FILE {
                e.kind = "create";
            }
        }
    }
    ApplyRun {
        result: ApplyResult {
            edits,
            accepted: accepts.len(),
            rejected: rejects.len(),
            undecided,
            notlinks_problems: match &plan.notlinks {
                Some(t) => crate::notlinks::problems(t),
                None => notlinks_problems,
            },
            ..counts
        },
        plan,
        complete: true,
        errors: Vec::new(),
    }
}

/// The line of each applied accept's reference in the edited corpus (`None` when it cannot be
/// found, which does not happen for a reference `link` writes).
fn reference_lines(after: &Parsed, applied: &[Applied]) -> Vec<Option<u32>> {
    applied
        .iter()
        .map(|a| {
            let d = after.documents.iter().find(|d| d.path == a.path)?;
            d.references()
                .filter(|r| {
                    r.source == a.source && r.ref_type == a.ref_type && r.target == a.target
                })
                .map(|r| r.loc.line)
                .max()
        })
        .collect()
}

/// research R11: the applied accepts an introduced finding is attributed to. (1) A finding at
/// an inserted reference line → that accept; (2) a `constraint.*` finding → every accept with
/// the constraint's source and a reference type it selects; (3) any other finding → every
/// accept in a file the finding names, else every accept.
fn attribute(
    corpus: &Corpus,
    parsed: &Parsed,
    applied: &[Applied],
    at: &[Option<u32>],
    f: &Finding,
) -> Vec<usize> {
    let all: Vec<usize> = (0..applied.len()).collect();
    let exact: Vec<usize> = all
        .iter()
        .copied()
        .filter(|&i| applied[i].path == f.path && at[i] == Some(f.line))
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    let in_file = |paths: &BTreeSet<&RelPath>| -> Vec<usize> {
        all.iter()
            .copied()
            .filter(|&i| paths.contains(&applied[i].path))
            .collect()
    };
    let constraint = matches!(
        f.rule,
        RuleCode::ConstraintMin | RuleCode::ConstraintMax | RuleCode::ConstraintForbid
    );
    if constraint {
        let doc_type = parsed
            .documents
            .iter()
            .find(|d| d.path == f.path)
            .and_then(|d| d.doc_type.as_deref());
        let selected = |ty: &str| {
            corpus.schema.constraints.iter().any(|c| {
                Some(c.from.as_str()) == doc_type
                    && matches!(
                        (&c.kind, f.rule),
                        (ConstraintKind::Min(_), RuleCode::ConstraintMin)
                            | (ConstraintKind::Max(_), RuleCode::ConstraintMax)
                            | (ConstraintKind::Forbid, RuleCode::ConstraintForbid)
                    )
                    && match &c.selector {
                        Selector::RefType(name) => name == ty,
                        Selector::Class(class) => {
                            corpus.schema.ref_types.get(ty).map(|t| t.class) == Some(*class)
                        }
                    }
            })
        };
        let hit: Vec<usize> = all
            .iter()
            .copied()
            .filter(|&i| applied[i].path == f.path && selected(&applied[i].ref_type))
            .collect();
        if !hit.is_empty() {
            return hit;
        }
    }
    let mut named: BTreeSet<&RelPath> = BTreeSet::new();
    named.insert(&f.path);
    named.extend(f.related.iter().map(|l| &l.path));
    let hit = in_file(&named);
    if hit.is_empty() { all } else { hit }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_parsing() {
        let k = r#""from":"a","to":"b","text":"t""#;
        assert_eq!(
            parse_line(&format!(
                "{{{k},\"decision\":\"accept\",\"type\":\"see-also\"}}"
            ))
            .unwrap()
            .1,
            Choice::Accept(Some("see-also".into()))
        );
        assert_eq!(
            parse_line(&format!("{{{k},\"decision\":null,\"kind\":\"path\"}}"))
                .unwrap()
                .1,
            Choice::Null
        );
        assert_eq!(
            parse_line(&format!("{{{k},\"decision\":\"reject\",\"type\":null}}"))
                .unwrap()
                .1,
            Choice::Reject(None)
        );
        for bad in [
            "[1]".to_string(),
            "not json".to_string(),
            format!("{{{k}}}"),
            format!("{{{k},\"decision\":\"maybe\"}}"),
            format!("{{{k},\"decision\":\"accept\",\"type\":3}}"),
            "{\"from\":\"a\",\"to\":1,\"text\":\"t\",\"decision\":\"reject\"}".to_string(),
        ] {
            assert!(parse_line(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn codes_are_in_contract_precedence() {
        let order = [
            Code::Header,
            Code::Malformed,
            Code::StrictNumbering,
            Code::StrictPaths,
            Code::UnknownKey,
            Code::Undecided,
            Code::Conflict,
            Code::AcceptUndefined,
            Code::AcceptUnresolved,
            Code::MissingType,
            Code::MissingReason,
            Code::LinkRefused,
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]));
    }
}
