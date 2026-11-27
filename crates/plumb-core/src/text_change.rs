//! Old and new text of stale pairs (002 FR-016–FR-018, data-model.md `TextChange`).
//!
//! Every stale entry gets a [`TextChange`] for its changed address (the dependency, or the
//! origin of a passed-on pair). The old text comes from the snapshot belonging to the baseline
//! and is shown only when the snapshot entry's fingerprint equals the baseline lock's
//! fingerprint for that address; otherwise it is `Unavailable` with the reason and the fix. The
//! new text is the current text, or `Deleted`. Filling in texts never changes a status, an
//! entry or an exit code (FR-018).

use std::collections::BTreeMap;

use serde::Serialize;

use crate::lockfile::Lock;
use crate::model::Address;
use crate::output::{NewText, OldText, TextChange, Unavailable};
use crate::snapshot::{Index, Texts};
use crate::stale::StaleEntry;
use crate::{Corpus, InputError, InputErrorKind, Parsed};

/// Which snapshot the old texts come from (`stale` JSON `result.snapshot`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum SnapshotSource {
    /// `plumb.snapshot` at the corpus root (belongs to the committed lock).
    Committed,
    /// Supplied with an explicit baseline (`--baseline-snapshot`, or next to `--baseline`).
    Explicit,
    /// No snapshot: every old text is unavailable (`no-snapshot`).
    None,
}

/// A snapshot supplied with an explicit baseline (FR-017): the path as shown in errors and the
/// normalized text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuppliedSnapshot {
    pub shown: String,
    pub text: String,
}

/// The fix for an unavailable old text. `explicit` is true when the baseline is an explicit
/// lock (CI), where the snapshot must come with that lock.
pub fn fix(reason: Unavailable, explicit: bool) -> String {
    let relock = "run `plumb lock` once the current changes are resolved (it writes plumb.snapshot with plumb.lock)";
    match (reason, explicit) {
        (Unavailable::NoSnapshot, false) => format!("no plumb.snapshot exists; {relock}"),
        (Unavailable::NoSnapshot, true) => "no snapshot was supplied with the baseline lock; put the baseline's plumb.snapshot next to the baseline lock or pass --baseline-snapshot <file>".to_string(),
        (Unavailable::NoEntry, _) => format!(
            "the snapshot has no entry for this address (it had no hard dependents when the snapshot was written); {relock}"
        ),
        (Unavailable::FingerprintMismatch, false) => format!(
            "the snapshot entry does not belong to the baseline lock (its fingerprint differs); {relock}"
        ),
        (Unavailable::FingerprintMismatch, true) => "the snapshot entry does not belong to the baseline lock (its fingerprint differs); supply the plumb.snapshot written together with the baseline lock (in CI: the target branch's)".to_string(),
        (Unavailable::Malformed, false) => format!(
            "plumb.snapshot is malformed (`plumb stale` reports where); after a merge conflict take either side, then {relock}"
        ),
        (Unavailable::Malformed, true) => "the baseline's snapshot is malformed (`plumb stale` reports where); supply the plumb.snapshot written together with the baseline lock".to_string(),
    }
}

/// The old-text source for a staleness run against `baseline`.
pub struct OldTexts<'a> {
    index: Result<Option<Index<'a>>, ()>,
    explicit: bool,
    pub source: SnapshotSource,
    /// Structural errors of the snapshot used (input errors, exit 5 for `stale`).
    pub errors: Vec<InputError>,
}

impl<'a> OldTexts<'a> {
    /// The snapshot belonging to the baseline: the supplied one with an explicit baseline, else
    /// the committed `plumb.snapshot` (FR-017; contracts/cli.md `stale`).
    pub fn new(corpus: &'a Corpus, explicit_baseline: bool) -> OldTexts<'a> {
        let (text, shown, source) = match (&corpus.baseline_snapshot, &corpus.snapshot) {
            (Some(s), _) if explicit_baseline => (
                Some(s.text.as_str()),
                s.shown.clone(),
                SnapshotSource::Explicit,
            ),
            (_, Some(t)) => (
                Some(t.as_str()),
                crate::SNAPSHOT_FILE.to_string(),
                SnapshotSource::Committed,
            ),
            _ => (None, String::new(), SnapshotSource::None),
        };
        let mut errors = Vec::new();
        let index = match text.map(Index::new) {
            None => Ok(None),
            Some(Ok(i)) => Ok(Some(i)),
            Some(Err(es)) => {
                errors.extend(es.into_iter().map(|e| InputError {
                    path: shown.clone(),
                    kind: InputErrorKind::Snapshot,
                    line: Some(e.line),
                    message: format!(
                        "{}; old texts are unavailable until plumb lock rewrites the snapshot",
                        e.message
                    ),
                }));
                Err(())
            }
        };
        OldTexts {
            index,
            explicit: explicit_baseline,
            source,
            errors,
        }
    }

    fn unavailable(&self, reason: Unavailable) -> OldText {
        OldText::Unavailable {
            unavailable: reason,
            fix: fix(reason, self.explicit),
        }
    }

    /// The old text of `address`: shown only when the snapshot entry's fingerprint equals the
    /// baseline's fingerprint for it (FR-018).
    pub fn old(&self, address: &Address, baseline: &Lock) -> OldText {
        let index = match &self.index {
            Err(()) => return self.unavailable(Unavailable::Malformed),
            Ok(None) => return self.unavailable(Unavailable::NoSnapshot),
            Ok(Some(i)) => i,
        };
        let Some(entry) = index.get(address) else {
            return self.unavailable(Unavailable::NoEntry);
        };
        match baseline.nodes.get(address) {
            Some(n) if n.fp == entry.fp => OldText::Text { text: entry.text },
            _ => self.unavailable(Unavailable::FingerprintMismatch),
        }
    }
}

/// The address whose texts a stale entry shows: the origin of a passed-on pair, otherwise the
/// dependency.
pub fn changed_address(e: &StaleEntry) -> &Address {
    e.passed_on.as_ref().map_or(&e.dependency, |p| &p.origin)
}

/// Fill `change` of every entry (FR-016). Each distinct address is looked up once.
pub fn fill(
    entries: &mut [StaleEntry],
    corpus: &Corpus,
    parsed: &Parsed,
    baseline: &Lock,
    old: &OldTexts<'_>,
) {
    let texts = Texts::new(corpus, parsed);
    let mut done: BTreeMap<Address, TextChange> = BTreeMap::new();
    for e in entries.iter_mut() {
        let address = changed_address(e).clone();
        crate::work::lookup(done.len());
        let change = done
            .entry(address.clone())
            .or_insert_with(|| TextChange {
                old: old.old(&address, baseline),
                new: match texts.get(&address) {
                    Some(text) => NewText::Text { text },
                    None => NewText::Deleted { deleted: true },
                },
                address,
            })
            .clone();
        e.change = change;
    }
}

/// The text changes of the file at `path` that stale pairs report against the committed lock
/// (the post-edit hook, FR-016): one per changed address of that file that is the dependency
/// of a direct stale pair, sorted by address, with old texts from the committed snapshot.
/// Empty without a lock or when the file has no usable ID.
pub fn changes_in_file(
    corpus: &Corpus,
    parsed: &Parsed,
    path: &crate::model::RelPath,
) -> Vec<TextChange> {
    let Some(lock) = &corpus.lock else {
        return Vec::new();
    };
    let Some(id) = parsed
        .documents
        .iter()
        .find(|d| &d.path == path)
        .and_then(|d| d.id.as_ref())
    else {
        return Vec::new();
    };
    let mut entries: Vec<StaleEntry> = crate::stale::stale_against(
        parsed,
        &corpus.schema,
        lock,
        &crate::acks::entries(corpus),
        &crate::escalations::entries(corpus),
    )
    .into_iter()
    .filter(|e| e.passed_on.is_none() && e.dependency.doc_id() == id.as_str())
    .collect();
    let old = OldTexts::new(corpus, false);
    fill(&mut entries, corpus, parsed, lock, &old);
    let mut out: BTreeMap<Address, TextChange> = BTreeMap::new();
    for e in entries {
        out.entry(e.change.address.clone()).or_insert(e.change);
    }
    out.into_values().collect()
}
