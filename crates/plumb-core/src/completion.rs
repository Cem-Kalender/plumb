//! The completion check (002 FR-009, FR-010; data-model.md `Completion`; research R7, R8): what
//! the stop hook, `plumb check` and `plumb lock` decide from, against the committed lock.
//!
//! Open items are unresolved pairs, escalated pairs, and findings in touched files (escalated or
//! not). The outcome is `complete` (no open item), `waiting-on-user` (open items, all escalated)
//! or `blocked` (any unresolved pair or any non-escalated finding in a touched file). `lock`
//! writes only on `complete` (FR-009).
//!
//! Touched files (001 FR-024, FR-025d): a file with a usable ID (valid, unambiguous) is matched
//! to the lock by its ID's file node, so a moved file whose `src` is unchanged is untouched; a
//! file without a usable ID is matched by path. A finding whose path is not a parsed corpus file
//! is always touched. Without a lock every file is touched.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::acks::Ack;
use crate::model::{Address, RelPath};
use crate::stale::{StaleEntry, StaleStatus};
use crate::validate::finding::Finding;
use crate::{Corpus, Parsed};

/// data-model.md `Completion.outcome`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Complete,
    WaitingOnUser,
    Blocked,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Complete => "complete",
            Outcome::WaitingOnUser => "waiting-on-user",
            Outcome::Blocked => "blocked",
        }
    }
}

/// data-model.md `Completion` (the `result` of `plumb check`). Escalated findings are findings
/// with `escalation_question` set.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Completion {
    pub outcome: Outcome,
    /// Unresolved stale pairs against the committed lock (block).
    pub unresolved: Vec<StaleEntry>,
    /// Findings in touched files without an escalation (block).
    pub findings: Vec<Finding>,
    /// Escalated stale pairs, with their questions.
    pub escalated_pairs: Vec<StaleEntry>,
    /// Escalated findings in touched files, with their questions.
    pub escalated_findings: Vec<Finding>,
    /// Acknowledgements with a caveat made for changes since the committed lock (research R8):
    /// their `fp` is not the committed lock's fingerprint of their dependency.
    pub new_caveats: Vec<Ack>,
    /// Number of findings in untouched files: listed by `lock`, never blocking.
    pub untouched_findings: usize,
    /// The findings in untouched files (for `lock`'s listing).
    #[serde(skip)]
    pub untouched: Vec<Finding>,
}

impl Completion {
    fn new(
        pairs: Vec<StaleEntry>,
        touched: Vec<Finding>,
        untouched: Vec<Finding>,
        new_caveats: Vec<Ack>,
    ) -> Completion {
        let (mut unresolved, mut escalated_pairs) = (Vec::new(), Vec::new());
        for e in pairs {
            match e.status {
                StaleStatus::Unresolved => unresolved.push(e),
                StaleStatus::Escalated => escalated_pairs.push(e),
                StaleStatus::Updated | StaleStatus::Acknowledged => {}
            }
        }
        let (escalated_findings, findings): (Vec<Finding>, Vec<Finding>) = touched
            .into_iter()
            .partition(|f| f.escalation_question.is_some());
        let outcome = if !unresolved.is_empty() || !findings.is_empty() {
            Outcome::Blocked
        } else if !escalated_pairs.is_empty() || !escalated_findings.is_empty() {
            Outcome::WaitingOnUser
        } else {
            Outcome::Complete
        };
        Completion {
            outcome,
            unresolved,
            findings,
            escalated_pairs,
            escalated_findings,
            new_caveats,
            untouched_findings: untouched.len(),
            untouched,
        }
    }
}

/// The completion check of the corpus against its committed lock.
pub fn completion(corpus: &Corpus) -> Completion {
    completion_parsed(corpus, &corpus.parse())
}

/// [`completion`] for a corpus that is already parsed (`parsed` from `corpus.parse()`).
pub fn completion_parsed(corpus: &Corpus, parsed: &Parsed) -> Completion {
    let validation = crate::validate::validate_parsed(corpus, parsed);
    let pairs = corpus.lock.as_ref().map_or_else(Vec::new, |l| {
        let mut pairs = crate::stale::pairs(corpus, parsed, l);
        // 002 US2: old texts from the committed snapshot; a malformed one only makes them
        // unavailable here (`lock` rewrites it).
        let old = crate::text_change::OldTexts::new(corpus, false);
        crate::text_change::fill(&mut pairs, corpus, parsed, l, &old);
        pairs
    });
    let untouched_files = untouched_files(corpus, parsed);
    let (mut touched, mut untouched) = (Vec::new(), Vec::new());
    for f in validation.result.findings {
        crate::work::lookup(untouched_files.len());
        if untouched_files.get(&f.path).copied().unwrap_or(false) {
            untouched.push(f);
        } else {
            touched.push(f);
        }
    }
    Completion::new(pairs, touched, untouched, new_caveats(corpus))
}

/// Per parsed corpus file: whether it is untouched (its `src` equals the committed lock's;
/// module docs). Without a lock every file is touched.
pub fn untouched_files<'a>(corpus: &Corpus, parsed: &'a Parsed) -> BTreeMap<&'a RelPath, bool> {
    let lock_nodes = corpus.lock.as_ref().map(|l| &l.nodes);
    let by_path: BTreeMap<&RelPath, &str> = lock_nodes
        .into_iter()
        .flat_map(|n| n.values())
        .filter_map(|n| Some((&n.path, n.src.as_deref()?)))
        .collect();
    parsed
        .documents
        .iter()
        .map(|d| {
            crate::work::lookup(by_path.len());
            let file =
                d.id.as_ref()
                    .map(Address::file)
                    .filter(|a| parsed.graph.node(a).is_some());
            let locked = match file {
                Some(a) => lock_nodes
                    .and_then(|n| n.get(&a))
                    .and_then(|n| n.src.as_deref()),
                None => by_path.get(&d.path).copied(),
            };
            (&d.path, locked == Some(d.src.as_str()))
        })
        .collect()
}

/// Acknowledgements with a caveat whose `fp` differs from the committed lock's fingerprint of
/// their dependency (all of them without a lock), sorted (research R8).
pub fn new_caveats(corpus: &Corpus) -> Vec<Ack> {
    let mut out: Vec<Ack> = crate::acks::entries(corpus)
        .into_iter()
        .filter(|a| a.caveat.is_some())
        .filter(|a| {
            crate::work::lookup(corpus.lock.as_ref().map_or(0, |l| l.nodes.len()));
            corpus
                .lock
                .as_ref()
                .and_then(|l| l.nodes.get(&a.dependency))
                .is_none_or(|n| n.fp != a.fp)
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

impl crate::lockfile::LockResult {
    /// The completion outcome a `lock` run decided on (FR-009: `lock` writes exactly on
    /// `complete`). Meaningful only for a run without input errors.
    pub fn outcome(&self) -> Outcome {
        let r = &self.refused_by;
        if self.written {
            Outcome::Complete
        } else if !r.unresolved.is_empty() || !r.findings.is_empty() {
            Outcome::Blocked
        } else {
            Outcome::WaitingOnUser
        }
    }
}
