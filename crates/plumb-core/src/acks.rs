//! `plumb.acks` (US4, FR-026–FR-030; data-model.md `Acknowledgement`, contracts/lock-format.md):
//! reading, canonical writing, and the `ack`, `ack --prune` and `ack --normalize` operations.
//!
//! Canonical form: the header `{"plumb_acks":1}` first and once, then one entry per line with
//! the keys `dependent`, `dependency`, `fp`, `reason` in that order, sorted by (dependent,
//! dependency, fp), exact duplicates removed. Every write produces it. An acknowledgement
//! applies while the dependency's current fingerprint equals its `fp` (FR-027).

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::model::Address;
use crate::stale::{DELETED, StaleStatus, stale_against};
use crate::{Corpus, InputError, InputErrorKind};

/// The acknowledgements file name (relative to the corpus root).
pub const ACKS_FILE: &str = "plumb.acks";
const HEADER: &str = "{\"plumb_acks\":1}";

/// data-model.md `Acknowledgement`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Ack {
    pub dependent: Address,
    pub dependency: Address,
    /// The dependency's fingerprint when acknowledged (32 lowercase hex chars).
    pub fp: String,
    /// Non-empty text.
    pub reason: String,
}

impl Ack {
    /// The entry key: two entries with the same key and different reasons conflict.
    pub fn key(&self) -> (&Address, &Address, &str) {
        (&self.dependent, &self.dependency, &self.fp)
    }

    /// The entry's line, keys in the fixed order, no insignificant whitespace.
    pub fn line(&self) -> String {
        let s = |v: &str| serde_json::to_string(v).expect("strings serialize");
        format!(
            "{{\"dependent\":{},\"dependency\":{},\"fp\":{},\"reason\":{}}}",
            s(self.dependent.as_str()),
            s(self.dependency.as_str()),
            s(&self.fp),
            s(&self.reason)
        )
    }
}

/// A line of `plumb.acks` that is not a valid entry or header (`acks.malformed`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Malformed {
    pub line: u32,
    pub text: String,
    pub message: String,
}

fn is_hash(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// One line: `Ok(None)` for the header, `Ok(Some(ack))` for an entry.
fn parse_line(raw: &str) -> Result<Option<Ack>, String> {
    let obj: Map<String, Value> = match serde_json::from_str(raw) {
        Ok(Value::Object(o)) => o,
        _ => return Err("not a JSON object".into()),
    };
    if obj.contains_key("plumb_acks") {
        return if obj.len() == 1 && obj["plumb_acks"] == 1 {
            Ok(None)
        } else {
            Err("unsupported header; expected {\"plumb_acks\":1}".into())
        };
    }
    let field = |k: &str| obj.get(k).and_then(Value::as_str);
    if obj.len() != 4 {
        return Err("an entry has exactly the keys dependent, dependency, fp, reason".into());
    }
    let dependent = field("dependent").and_then(Address::parse);
    let dependency = field("dependency").and_then(Address::parse);
    let fp = field("fp").filter(|f| is_hash(f));
    let reason = field("reason").filter(|r| !r.trim().is_empty());
    match (dependent, dependency, fp, reason) {
        (Some(dependent), Some(dependency), Some(fp), Some(reason)) => Ok(Some(Ack {
            dependent,
            dependency,
            fp: fp.to_string(),
            reason: reason.to_string(),
        })),
        (None, ..) | (_, None, ..) => Err("`dependent` and `dependency` must be addresses".into()),
        (_, _, None, _) => Err("`fp` must be 32 lowercase hex characters".into()),
        (.., None) => Err("`reason` must be non-empty text".into()),
    }
}

/// Read `plumb.acks`: the valid entries with their 1-based lines (in file order), and the
/// malformed lines. Blank lines are ignored.
pub fn read_acks(text: &str) -> (Vec<(u32, Ack)>, Vec<Malformed>) {
    let mut entries = Vec::new();
    let mut malformed = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = (i + 1) as u32;
        if raw.trim().is_empty() {
            continue;
        }
        match parse_line(raw) {
            Ok(Some(a)) => entries.push((line, a)),
            Ok(None) => {}
            Err(message) => malformed.push(Malformed {
                line,
                text: raw.to_string(),
                message,
            }),
        }
    }
    (entries, malformed)
}

/// The canonical text of `entries`: header, sorted by key (then reason), exact duplicates
/// removed. Entries that conflict (same key, different reason) are all kept, so callers that
/// write must refuse conflicts first.
pub fn render_acks<'a>(entries: impl IntoIterator<Item = &'a Ack>) -> String {
    let mut v: Vec<&Ack> = entries.into_iter().collect();
    v.sort();
    v.dedup();
    let mut out = format!("{HEADER}\n");
    for a in v {
        out.push_str(&a.line());
        out.push('\n');
    }
    out
}

type AckKey<'a> = (&'a Address, &'a Address, &'a str);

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
    let mut canonical = vec![HEADER.to_string()];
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
        .filter(|group| group.iter().any(|(_, a)| a.reason != group[0].1.reason))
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
}

/// An `ack` run: the result, the new `plumb.acks` text to write (only when it changes), and the
/// input state.
#[derive(Clone, Debug)]
pub struct AckRun {
    pub result: AckResult,
    pub text: Option<String>,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

fn run(corpus: &Corpus, result: AckResult, text: Option<String>) -> AckRun {
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    AckRun {
        complete: corpus.input_errors.is_empty(),
        result,
        text,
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
    pub reason: &'a str,
}

/// `plumb ack <dependent> --on <dependency> --reason <text>` (FR-026–FR-028): refuse an empty
/// reason, a pair that is not currently stale (unresolved) against the committed lock, a deleted
/// dependency, or an existing acknowledgement; otherwise add the entry with the dependency's
/// current fingerprint. Never touches a knowledge file.
pub fn ack(corpus: &Corpus, req: &AckRequest<'_>) -> AckRun {
    if req.reason.trim().is_empty() {
        return refuse(
            corpus,
            "reason",
            "a non-empty --reason is required: say why no change is needed".into(),
        );
    }
    let (Some(dependent), Some(dependency)) = (
        Address::parse(req.dependent),
        Address::parse(req.dependency),
    ) else {
        return refuse(
            corpus,
            "address",
            "the dependent and the dependency must be addresses `<id>[#<anchor>]`".into(),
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
    let entry = stale_against(&parsed, &corpus.schema, lock, &existing)
        .into_iter()
        .find(|e| e.dependent == dependent && e.dependency == dependency);
    let Some(entry) = entry else {
        return refuse(
            corpus,
            "not-stale",
            format!(
                "`{dependent}` is not stale against `{dependency}`: either it does not hard-depend on it, or `{dependency}` has not changed since the last lock"
            ),
        );
    };
    match entry.status {
        StaleStatus::Unresolved if entry.current_fp == DELETED => refuse(
            corpus,
            "deleted-dependency",
            format!(
                "`{dependency}` was deleted; update or remove the reference in `{dependent}` instead of acknowledging"
            ),
        ),
        StaleStatus::Unresolved => {
            let new = Ack {
                dependent,
                dependency,
                fp: entry.current_fp,
                reason: req.reason.to_string(),
            };
            let text = render_acks(existing.iter().chain(std::iter::once(&new)));
            run(
                corpus,
                AckResult {
                    added: vec![new],
                    ..AckResult::default()
                },
                Some(text),
            )
        }
        StaleStatus::Acknowledged => refuse(
            corpus,
            "already-acknowledged",
            format!("`{dependent}` is already acknowledged against this version of `{dependency}`"),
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

/// `plumb ack --prune` (FR-030): remove exactly the entries whose `fp` differs from the
/// dependency's fingerprint in the committed lock (including dependencies not in it). Refused
/// without a lock, and when an entry to remove still applies (its `fp` equals the dependency's
/// current fingerprint, i.e. the lock is out of date): removing it would change staleness, which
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
    let (mut kept, mut pruned) = (Vec::new(), Vec::new());
    for a in entries(corpus) {
        crate::work::lookup(lock.nodes.len());
        match lock.nodes.get(&a.dependency) {
            Some(n) if n.fp == a.fp => kept.push(a),
            _ => pruned.push(a),
        }
    }
    if let Some(active) = pruned
        .iter()
        .find(|a| current.get(&a.dependency).copied() == Some(a.fp.as_str()))
    {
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
