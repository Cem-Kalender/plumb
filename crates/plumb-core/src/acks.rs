//! `plumb.acks` (US4, FR-026–FR-030; data-model.md `Acknowledgement`, contracts/lock-format.md;
//! 002: contracts/files.md "`plumb.acks` version 2", research R4): reading, canonical writing,
//! and the `ack`, `ack --prune` and `ack --normalize` operations.
//!
//! Canonical form: the header first and once, then one entry per line with the keys
//! `dependent`, `dependency`, `fp`, `origin`?, `origin_fp`?, `reason`, `caveat`? in that order
//! (absent keys omitted), sorted by (dependent, dependency, fp, origin, origin_fp) with an absent
//! origin first, exact duplicates removed. The header is `{"plumb_acks":2}` exactly when at least
//! one entry has `origin`, `origin_fp` or `caveat`, otherwise `{"plumb_acks":1}` (FR-053). Every
//! write produces it. A direct acknowledgement (no origin) applies while the dependency's current
//! fingerprint equals its `fp` (FR-027); a passed-on one (with origin) applies to passed-on pairs
//! only, while `fp` and `origin_fp` are both current.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::escalations::Escalation;
use crate::model::Address;
use crate::stale::{DELETED, StaleStatus};
use crate::{Corpus, InputError, InputErrorKind};

/// The acknowledgements file name (relative to the corpus root).
pub const ACKS_FILE: &str = "plumb.acks";
const HEADER_V1: &str = "{\"plumb_acks\":1}";
const HEADER_V2: &str = "{\"plumb_acks\":2}";

/// data-model.md `Acknowledgement`. Field order is the key order of the file and of JSON output;
/// the derived order is the canonical sort (key first, then content).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Ack {
    pub dependent: Address,
    pub dependency: Address,
    /// The dependency's fingerprint when acknowledged (32 lowercase hex chars).
    pub fp: String,
    /// Passed-on pairs only: the address whose change started the review chain (002 FR-022).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Address>,
    /// The origin's fingerprint when acknowledged; present exactly when `origin` is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_fp: Option<String>,
    /// Non-empty text.
    pub reason: String,
    /// Shown to the user (002 FR-039); never changes a status. Non-empty when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caveat: Option<String>,
}

/// The key of an acknowledgement: (dependent, dependency, fp, origin, origin_fp).
pub type AckKey<'a> = (
    &'a Address,
    &'a Address,
    &'a str,
    Option<&'a Address>,
    Option<&'a str>,
);

impl Ack {
    /// The entry key: two entries with the same key and different content conflict.
    pub fn key(&self) -> AckKey<'_> {
        (
            &self.dependent,
            &self.dependency,
            &self.fp,
            self.origin.as_ref(),
            self.origin_fp.as_deref(),
        )
    }

    /// True if the entry uses a key of format version 2.
    pub fn is_v2(&self) -> bool {
        self.origin.is_some() || self.origin_fp.is_some() || self.caveat.is_some()
    }

    /// The entry's line, keys in the fixed order, absent keys omitted, no insignificant
    /// whitespace.
    pub fn line(&self) -> String {
        let s = |v: &str| serde_json::to_string(v).expect("strings serialize");
        let mut out = format!(
            "{{\"dependent\":{},\"dependency\":{},\"fp\":{}",
            s(self.dependent.as_str()),
            s(self.dependency.as_str()),
            s(&self.fp)
        );
        if let Some(o) = &self.origin {
            out.push_str(&format!(",\"origin\":{}", s(o.as_str())));
        }
        if let Some(o) = &self.origin_fp {
            out.push_str(&format!(",\"origin_fp\":{}", s(o)));
        }
        out.push_str(&format!(",\"reason\":{}", s(&self.reason)));
        if let Some(c) = &self.caveat {
            out.push_str(&format!(",\"caveat\":{}", s(c)));
        }
        out.push('}');
        out
    }
}

/// A line of `plumb.acks` that is not a valid entry or header (`acks.malformed`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Malformed {
    pub line: u32,
    pub text: String,
    pub message: String,
}

pub(crate) fn is_hash(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

const KEYS: [&str; 7] = [
    "dependent",
    "dependency",
    "fp",
    "origin",
    "origin_fp",
    "reason",
    "caveat",
];

/// One parsed line.
enum Line {
    Header(u64),
    Entry(Ack),
}

/// One line: a header (with its version) or an entry. The header version rule (an entry with a
/// version 2 key under a version 1 header) is checked by [`read_acks`].
fn parse_line(raw: &str) -> Result<Line, String> {
    let obj: Map<String, Value> = match serde_json::from_str(raw) {
        Ok(Value::Object(o)) => o,
        _ => return Err("not a JSON object".into()),
    };
    if obj.contains_key("plumb_acks") {
        return match obj["plumb_acks"].as_u64() {
            Some(v @ (1 | 2)) if obj.len() == 1 => Ok(Line::Header(v)),
            _ => {
                Err("unsupported header; expected {\"plumb_acks\":1} or {\"plumb_acks\":2}".into())
            }
        };
    }
    if let Some(k) = obj.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(format!(
            "unknown key `{k}`; an entry has the keys {}",
            KEYS.join(", ")
        ));
    }
    if ["dependent", "dependency", "fp", "reason"]
        .iter()
        .any(|k| !obj.contains_key(*k))
    {
        return Err(
            "an entry has the keys dependent, dependency, fp, reason (and optionally origin, origin_fp, caveat)"
                .into(),
        );
    }
    let field = |k: &str| obj.get(k).and_then(Value::as_str);
    let (Some(dependent), Some(dependency)) = (
        field("dependent").and_then(Address::parse),
        field("dependency").and_then(Address::parse),
    ) else {
        return Err("`dependent` and `dependency` must be addresses".into());
    };
    let Some(fp) = field("fp").filter(|f| is_hash(f)) else {
        return Err("`fp` must be 32 lowercase hex characters".into());
    };
    let Some(reason) = field("reason").filter(|r| !r.trim().is_empty()) else {
        return Err("`reason` must be non-empty text".into());
    };
    if obj.contains_key("origin") != obj.contains_key("origin_fp") {
        return Err("`origin` and `origin_fp` must both be present or both be absent".into());
    }
    let (origin, origin_fp) = if obj.contains_key("origin") {
        let Some(origin) = field("origin").and_then(Address::parse) else {
            return Err("`origin` must be an address".into());
        };
        let Some(origin_fp) = field("origin_fp").filter(|f| is_hash(f)) else {
            return Err("`origin_fp` must be 32 lowercase hex characters".into());
        };
        (Some(origin), Some(origin_fp.to_string()))
    } else {
        (None, None)
    };
    let caveat = match obj.get("caveat") {
        None => None,
        Some(Value::String(c)) if !c.trim().is_empty() => Some(c.clone()),
        Some(_) => return Err("`caveat` must be non-empty text when present".into()),
    };
    Ok(Line::Entry(Ack {
        dependent,
        dependency,
        fp: fp.to_string(),
        origin,
        origin_fp,
        reason: reason.to_string(),
        caveat,
    }))
}

/// Read `plumb.acks`: the valid entries with their 1-based lines (in file order), and the
/// malformed lines (in line order). Blank lines are ignored. The file's version is that of its
/// first header line; under a version 1 header, entries using `origin`, `origin_fp` or `caveat`
/// are malformed (research R4).
pub fn read_acks(text: &str) -> (Vec<(u32, Ack)>, Vec<Malformed>) {
    let mut entries = Vec::new();
    let mut malformed = Vec::new();
    let mut version = None;
    for (i, raw) in text.lines().enumerate() {
        let line = (i + 1) as u32;
        if raw.trim().is_empty() {
            continue;
        }
        match parse_line(raw) {
            Ok(Line::Entry(a)) => entries.push((line, raw, a)),
            Ok(Line::Header(v)) => {
                version.get_or_insert(v);
            }
            Err(message) => malformed.push(Malformed {
                line,
                text: raw.to_string(),
                message,
            }),
        }
    }
    let mut ok = Vec::new();
    for (line, raw, a) in entries {
        if version == Some(1) && a.is_v2() {
            malformed.push(Malformed {
                line,
                text: raw.to_string(),
                message: format!(
                    "`origin`, `origin_fp` and `caveat` need the header {HEADER_V2}; this file's header is {HEADER_V1}"
                ),
            });
        } else {
            ok.push((line, a));
        }
    }
    malformed.sort_by_key(|m| m.line);
    (ok, malformed)
}

/// The header for `entries`: version 2 exactly when an entry uses a version 2 key.
fn header<'a>(mut entries: impl Iterator<Item = &'a Ack>) -> &'static str {
    if entries.any(Ack::is_v2) {
        HEADER_V2
    } else {
        HEADER_V1
    }
}

/// The canonical text of `entries`: header, sorted by key (then reason), exact duplicates
/// removed. Entries that conflict (same key, different reason) are all kept, so callers that
/// write must refuse conflicts first.
pub fn render_acks<'a>(entries: impl IntoIterator<Item = &'a Ack>) -> String {
    let mut v: Vec<&Ack> = entries.into_iter().collect();
    v.sort();
    v.dedup();
    let mut out = format!("{}\n", header(v.iter().copied()));
    for a in v {
        out.push_str(&a.line());
        out.push('\n');
    }
    out
}

/// Problems that keep `plumb.acks` from its canonical form (validation, normalize).
#[derive(Clone, Debug, Default)]
pub struct AcksCheck {
    /// The first line that differs from the canonical form, if the (valid) lines are not
    /// canonical: unsorted, duplicated, header missing, misplaced or repeated.
    pub not_canonical: Option<u32>,
    /// Groups of lines (≥ 2) whose entries share a key but differ.
    pub conflicts: Vec<Vec<u32>>,
    pub malformed: Vec<Malformed>,
}

/// Check `text` against the canonical form. Malformed lines are reported on their own and
/// left out of the comparison; conflicting entries are compared by key only (file order kept).
pub fn check_acks(text: &str) -> AcksCheck {
    let (entries, malformed) = read_acks(text);
    let malformed_lines: std::collections::BTreeSet<u32> =
        malformed.iter().map(|m| m.line).collect();
    // The valid lines (header and entries) as they are, and as they should be.
    let actual: Vec<(u32, &str)> = text
        .lines()
        .enumerate()
        .map(|(i, l)| ((i + 1) as u32, l))
        .filter(|(n, l)| !l.trim().is_empty() && !malformed_lines.contains(n))
        .collect();
    let mut sorted: Vec<&Ack> = entries.iter().map(|(_, a)| a).collect();
    sorted.sort_by(|a, b| a.key().cmp(&b.key()));
    sorted.dedup();
    let mut canonical = vec![header(sorted.iter().copied()).to_string()];
    canonical.extend(sorted.iter().map(|a| a.line()));
    let not_canonical = actual
        .iter()
        .zip(canonical.iter().map(Some).chain(std::iter::repeat(None)))
        .find(|((_, a), c)| Some(&a.to_string()) != *c)
        .map(|((n, _), _)| *n)
        .or_else(|| {
            // Fewer lines than the canonical form (e.g. no header and nothing else).
            (actual.len() < canonical.len()).then(|| actual.last().map_or(1, |(n, _)| n + 1))
        });
    let mut by_key: BTreeMap<AckKey<'_>, Vec<(u32, &Ack)>> = BTreeMap::new();
    for (line, a) in &entries {
        crate::work::lookup(by_key.len());
        by_key.entry(a.key()).or_default().push((*line, a));
    }
    let conflicts = by_key
        .into_values()
        .filter(|group| {
            group
                .iter()
                .any(|(_, a)| (&a.reason, &a.caveat) != (&group[0].1.reason, &group[0].1.caveat))
        })
        .map(|group| group.into_iter().map(|(l, _)| l).collect())
        .collect();
    AcksCheck {
        not_canonical,
        conflicts,
        malformed,
    }
}

/// The input errors for malformed lines of `plumb.acks` (exit 5, `complete: false`).
pub fn input_errors(text: &str) -> Vec<InputError> {
    read_acks(text)
        .1
        .into_iter()
        .map(|m| InputError {
            path: ACKS_FILE.into(),
            kind: InputErrorKind::Acks,
            line: Some(m.line),
            message: m.message,
        })
        .collect()
}

/// The valid acknowledgements of the corpus (malformed lines are ignored).
pub fn entries(corpus: &Corpus) -> Vec<Ack> {
    corpus
        .acks
        .as_deref()
        .map(|t| read_acks(t).0.into_iter().map(|(_, a)| a).collect())
        .unwrap_or_default()
}

/// Why an `ack` operation was refused. `code` is stable: `reason`, `address`, `not-stale`,
/// `deleted-dependency`, `already-acknowledged`, `no-lock`, `active-entry`, `conflict`,
/// `malformed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AckRefusal {
    pub code: &'static str,
    pub message: String,
}

/// The `result` object of `ack` (contracts/output-json.md); `refused` is additive.
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AckResult {
    pub added: Vec<Ack>,
    pub pruned: Vec<Ack>,
    /// `plumb.acks` was rewritten into canonical form (`--normalize`).
    pub normalized: bool,
    pub refused: Option<AckRefusal>,
    /// 002 (FR-007): escalation entries removed in the same write (the acknowledged pair's).
    pub removed_escalations: Vec<Escalation>,
}

/// An `ack` run: the result, the new `plumb.acks` text to write (only when it changes), and the
/// input state.
#[derive(Clone, Debug)]
pub struct AckRun {
    pub result: AckResult,
    pub text: Option<String>,
    /// 002 (FR-007): the new `plumb.escalations` text, written together with `text`.
    pub escalations: Option<String>,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

impl AckRun {
    /// What the run writes: `plumb.acks` and, when an escalation is removed, `plumb.escalations`
    /// (one plan, applied atomically by the CLI).
    pub fn plan(&self) -> crate::edit::EditPlan {
        crate::edit::EditPlan {
            acks: self.text.clone(),
            escalations: self.escalations.clone(),
            ..crate::edit::EditPlan::default()
        }
    }
}

fn run(corpus: &Corpus, result: AckResult, text: Option<String>) -> AckRun {
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    AckRun {
        complete: corpus.input_errors.is_empty(),
        result,
        text,
        escalations: None,
        errors,
    }
}

fn refuse(corpus: &Corpus, code: &'static str, message: String) -> AckRun {
    run(
        corpus,
        AckResult {
            refused: Some(AckRefusal { code, message }),
            ..AckResult::default()
        },
        None,
    )
}

/// Before any write: the file must be readable as a whole and free of conflicts, since the
/// canonical rewrite would drop malformed lines or keep conflicting ones.
fn writable(corpus: &Corpus) -> Result<(), Box<AckRun>> {
    let Some(text) = corpus.acks.as_deref() else {
        return Ok(());
    };
    let c = check_acks(text);
    if let Some(m) = c.malformed.first() {
        return Err(Box::new(refuse(
            corpus,
            "malformed",
            format!(
                "plumb.acks line {} is malformed ({}); fix it by hand first",
                m.line, m.message
            ),
        )));
    }
    if let Some(group) = c.conflicts.first() {
        let lines: Vec<String> = group.iter().map(ToString::to_string).collect();
        return Err(Box::new(refuse(
            corpus,
            "conflict",
            format!(
                "plumb.acks lines {} acknowledge the same (dependent, dependency, fp) with different reasons; delete one of them by hand, then run plumb ack --normalize",
                lines.join(", ")
            ),
        )));
    }
    Ok(())
}

/// What to acknowledge.
pub struct AckRequest<'a> {
    pub dependent: &'a str,
    pub dependency: &'a str,
    /// `--origin`: selects a passed-on pair by its origin (002 FR-022); needed only when the
    /// dependent has several origins on that dependency.
    pub origin: Option<&'a str>,
    pub reason: &'a str,
    /// 002 FR-039: shown to the user; non-empty when given.
    pub caveat: Option<&'a str>,
}

/// `plumb ack <dependent> --on <dependency> --reason <text>` (FR-026–FR-028): refuse an empty
/// reason, a pair that is not currently stale (unresolved) against the committed lock, a deleted
/// dependency, or an existing acknowledgement; otherwise add the entry with the dependency's
/// current fingerprint. A passed-on pair (002 FR-022) is selected with
/// [`crate::passed_on::select`] (`--origin`, refusal `ambiguous-origin`) and its entry also
/// records the origin and the origin's current fingerprint. 002 FR-039: an optional caveat is
/// stored with the entry; an empty or whitespace-only one is refused (`caveat`). Never touches
/// a knowledge file.
pub fn ack(corpus: &Corpus, req: &AckRequest<'_>) -> AckRun {
    if req.reason.trim().is_empty() {
        return refuse(
            corpus,
            "reason",
            "a non-empty --reason is required: say why no change is needed".into(),
        );
    }
    if req.caveat.is_some_and(|c| c.trim().is_empty()) {
        return refuse(
            corpus,
            "caveat",
            "a --caveat must not be empty: leave it out, or say what the user should know".into(),
        );
    }
    let (Some(dependent), Some(dependency), Ok(origin)) = (
        Address::parse(req.dependent),
        Address::parse(req.dependency),
        req.origin.map(|o| Address::parse(o).ok_or(())).transpose(),
    ) else {
        return refuse(
            corpus,
            "address",
            "the dependent, the dependency and the origin must be addresses `<id>[#<anchor>]`"
                .into(),
        );
    };
    if let Err(r) = writable(corpus) {
        return *r;
    }
    let Some(lock) = &corpus.lock else {
        return refuse(
            corpus,
            "not-stale",
            "there is no plumb.lock, so nothing is stale; nothing to acknowledge".into(),
        );
    };
    let parsed = corpus.parse();
    let existing = entries(corpus);
    let all = crate::stale::pairs(corpus, &parsed, lock);
    let entry = match crate::passed_on::select(&all, &dependent, &dependency, origin.as_ref()) {
        Ok(e) => e.clone(),
        Err((code, message)) => {
            let note = crate::numbering::unknown_entry_note(
                &corpus.schema,
                &parsed,
                &[&dependent, &dependency],
            );
            return refuse(corpus, code, format!("{message}{note}"));
        }
    };
    match entry.status {
        StaleStatus::Unresolved if entry.current_fp == DELETED => refuse(
            corpus,
            "deleted-dependency",
            format!(
                "`{dependency}` was deleted; update or remove the reference in `{dependent}` instead of acknowledging"
            ),
        ),
        // An escalated pair may be acknowledged; the escalation entry for the same pair and
        // version is removed in the same write (002 FR-007).
        StaleStatus::Unresolved | StaleStatus::Escalated => {
            let key = crate::escalations::pair_key(&entry);
            let (removed, kept): (Vec<Escalation>, Vec<Escalation>) =
                crate::escalations::entries(corpus)
                    .into_iter()
                    .partition(|e| e.key() == key);
            let escalations = if removed.is_empty() {
                None
            } else {
                if let Some(Err(e)) = corpus
                    .escalations
                    .as_deref()
                    .map(crate::escalations::writable)
                {
                    return refuse(corpus, e.code, e.message);
                }
                Some(crate::escalations::render_escalations(&kept))
            };
            let mut removed = removed;
            removed.sort();
            removed.dedup();
            let new = Ack {
                dependent,
                dependency,
                fp: entry.current_fp.clone(),
                origin: entry.passed_on.as_ref().map(|p| p.origin.clone()),
                origin_fp: entry.passed_on.as_ref().map(|p| p.origin_fp.clone()),
                reason: req.reason.to_string(),
                caveat: req.caveat.map(str::to_string),
            };
            let text = render_acks(existing.iter().chain(std::iter::once(&new)));
            let mut r = run(
                corpus,
                AckResult {
                    added: vec![new],
                    removed_escalations: removed,
                    ..AckResult::default()
                },
                Some(text),
            );
            r.escalations = escalations;
            r
        }
        StaleStatus::Acknowledged => refuse(
            corpus,
            "already-acknowledged",
            match &entry.passed_on {
                None => format!(
                    "`{dependent}` is already acknowledged against this version of `{dependency}`"
                ),
                Some(p) => format!(
                    "`{dependent}` is already acknowledged against this version of `{dependency}` for the change of `{}`",
                    p.origin
                ),
            },
        ),
        StaleStatus::Updated => refuse(
            corpus,
            "not-stale",
            format!(
                "`{dependent}` was updated since the last lock, so its change to `{dependency}` is resolved; nothing to acknowledge"
            ),
        ),
    }
}

/// `plumb ack --prune` (FR-030; 002 FR-024): remove exactly the entries whose `fp` differs from
/// the dependency's fingerprint in the committed lock, or whose `origin_fp` differs from the
/// origin's (dependencies and origins not in it included). Refused without a lock, and when an
/// entry to remove still applies (its `fp`, and its `origin_fp` if any, equal the current
/// fingerprints, i.e. the lock is out of date): removing it would change staleness, which
/// pruning must never do. Meant for the main branch after `plumb lock`.
pub fn prune(corpus: &Corpus) -> AckRun {
    if let Err(r) = writable(corpus) {
        return *r;
    }
    let Some(lock) = &corpus.lock else {
        return refuse(
            corpus,
            "no-lock",
            "there is no plumb.lock to compare acknowledgements with; run plumb lock first".into(),
        );
    };
    let parsed = corpus.parse();
    let current = crate::stale::current_fingerprints(&parsed);
    let in_lock = |a: &Address, fp: &str| {
        crate::work::lookup(lock.nodes.len());
        lock.nodes.get(a).is_some_and(|n| n.fp == fp)
    };
    let (mut kept, mut pruned) = (Vec::new(), Vec::new());
    for a in entries(corpus) {
        let origin_ok = match (&a.origin, &a.origin_fp) {
            (Some(o), Some(ofp)) => in_lock(o, ofp),
            _ => true,
        };
        if in_lock(&a.dependency, &a.fp) && origin_ok {
            kept.push(a);
        } else {
            pruned.push(a);
        }
    }
    let is_current = |addr: &Address, fp: &str| current.get(addr).copied() == Some(fp);
    if let Some(active) = pruned.iter().find(|a| {
        is_current(&a.dependency, &a.fp)
            && match (&a.origin, &a.origin_fp) {
                (Some(o), Some(ofp)) => is_current(o, ofp),
                _ => true,
            }
    }) {
        return refuse(
            corpus,
            "active-entry",
            format!(
                "the acknowledgement of `{}` against `{}` still applies but its fingerprint is not in plumb.lock: the lock is out of date; run plumb lock first (prune is meant for the main branch)",
                active.dependent, active.dependency
            ),
        );
    }
    pruned.sort();
    pruned.dedup();
    let text = (!pruned.is_empty()).then(|| render_acks(&kept));
    run(
        corpus,
        AckResult {
            pruned,
            ..AckResult::default()
        },
        text,
    )
}

/// `plumb ack --normalize` (FR-029): rewrite `plumb.acks` canonically. Refused on conflicts or
/// malformed lines; `normalized` is false (and nothing is written) when it is already canonical
/// or absent.
pub fn normalize(corpus: &Corpus) -> AckRun {
    if let Err(r) = writable(corpus) {
        return *r;
    }
    let Some(text) = corpus.acks.as_deref() else {
        return run(corpus, AckResult::default(), None);
    };
    let canonical = render_acks(&entries(corpus));
    let changed = canonical != text;
    run(
        corpus,
        AckResult {
            normalized: changed,
            ..AckResult::default()
        },
        changed.then_some(canonical),
    )
}
