//! Passed-on review (002 US3, T045; FR-020–FR-024; data-model.md `PassedOn`). Each test locks a
//! fixture's `base/` (the baseline), applies an overlay, acknowledges or escalates step by step
//! with the core operations, and compares the stale entries with hand-written lists of
//! (dependent, dependency, status, passed_on as (reviewed, origin)). Fingerprints are never
//! written by hand: every entry's `baseline_fp`, `current_fp` and `passed_on.origin_fp` are
//! checked against a lock of the baseline and a lock of the current corpus.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::fixture_dir;
use plumb_core::Corpus;
use plumb_core::acks::{AckRequest, ack, prune, read_acks};
use plumb_core::escalations::{Escalation, PairEscalation, render_escalations};
use plumb_core::lockfile::{self, Lock, read_lock};
use plumb_core::model::{Address, RelPath};
use plumb_core::schema::parse_schema;
use plumb_core::stale::{StaleEntry, stale};

type Files = BTreeMap<String, String>;

fn read_tree(dir: &Path, root: &Path, out: &mut Files) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            read_tree(&p, root, out);
        } else {
            let rel = p.strip_prefix(root).unwrap();
            let rel: Vec<&str> = rel.iter().map(|c| c.to_str().unwrap()).collect();
            out.insert(rel.join("/"), std::fs::read_to_string(&p).unwrap());
        }
    }
}

fn tree(dir: &Path) -> Files {
    let mut out = Files::new();
    read_tree(dir, dir, &mut out);
    out
}

/// A scenario: the baseline files and lock, and the current files with acks and escalations.
struct Case {
    base_lock: Lock,
    files: Files,
    lock_text: String,
    acks: Option<String>,
    escalations: Option<String>,
}

impl Case {
    /// `tests/fixtures/<fixture>/base` (or `base_dir`) locked, then `changes/<change>` applied.
    fn new(base: &Path, overlay: &Path) -> Case {
        let base_files: Files = tree(base)
            .into_iter()
            .filter(|(p, _)| p.ends_with(".md") || p == "plumb.toml")
            .filter(|(p, _)| p != "README.md")
            .collect();
        let lock_text = lockfile::render(&corpus_of(&base_files));
        let mut case = Case {
            base_lock: read_lock(&lock_text).0,
            files: base_files,
            lock_text,
            acks: None,
            escalations: None,
        };
        case.apply(overlay);
        case
    }

    fn fixture(name: &str, change: &str) -> Case {
        let root = fixture_dir(name);
        Case::new(&root.join("base"), &root.join("changes").join(change))
    }

    fn apply(&mut self, overlay: &Path) {
        self.files.extend(tree(&overlay.join("files")));
    }

    fn corpus(&self) -> Corpus {
        let mut c = corpus_of(&self.files);
        let (lock, errors) = read_lock(&self.lock_text);
        assert!(errors.is_empty(), "{errors:?}");
        c.lock = Some(lock);
        c.lock_text = Some(self.lock_text.clone());
        if let Some(a) = &self.acks {
            c.set_acks(a);
        }
        if let Some(e) = &self.escalations {
            c.set_escalations(e);
        }
        assert!(c.input_errors.is_empty(), "{:?}", c.input_errors);
        c
    }

    fn entries(&self) -> Vec<StaleEntry> {
        let s = stale(&self.corpus());
        assert!(s.complete && !s.no_baseline);
        check_fps(&s.result.entries, &self.base_lock, &self.current_lock());
        s.result.entries
    }

    fn current_lock(&self) -> Lock {
        read_lock(&lockfile::render(&self.corpus())).0
    }

    /// `ack` with an origin; returns the refusal code, or `None` when added (and applied).
    fn ack(&mut self, dependent: &str, dependency: &str, origin: Option<&str>) -> Option<String> {
        let run = ack(
            &self.corpus(),
            &AckRequest {
                dependent,
                dependency,
                origin,
                reason: "Its own text still holds.",
                caveat: None,
            },
        );
        if let Some(r) = run.result.refused {
            assert!(run.text.is_none());
            return Some(r.code.to_string());
        }
        assert_eq!(run.result.added.len(), 1);
        self.acks = Some(run.text.expect("an added entry is written"));
        None
    }

    /// Escalate the current pair `entry` (made with the core helper for `escalate`).
    fn escalate(&mut self, entry: &StaleEntry, question: &str) {
        let mut all: Vec<Escalation> = self
            .escalations
            .as_deref()
            .map(|t| {
                plumb_core::escalations::read_escalations(t)
                    .0
                    .into_iter()
                    .map(|(_, e)| e)
                    .collect()
            })
            .unwrap_or_default();
        all.push(Escalation::Pair(PairEscalation::for_entry(entry, question)));
        self.escalations = Some(render_escalations(&all));
    }

    /// Lock the current corpus (it must be allowed: nothing unresolved).
    fn lock(&mut self) {
        let run = lockfile::lock(&self.corpus());
        assert!(run.result.written, "{:?}", run.result.refused_by.unresolved);
        self.lock_text = run.text.unwrap();
        self.base_lock = read_lock(&self.lock_text).0;
    }
}

fn corpus_of(files: &Files) -> Corpus {
    let mut c = Corpus::new(parse_schema(&files["plumb.toml"]).unwrap());
    for (p, text) in files.iter().filter(|(p, _)| p.ends_with(".md")) {
        c.insert_file(RelPath::new(p).unwrap(), text);
    }
    c
}

fn addr(s: &str) -> Address {
    Address::parse(s).unwrap()
}

/// Every fingerprint in the entries is the baseline's or the current one, never hand-written.
fn check_fps(entries: &[StaleEntry], base: &Lock, now: &Lock) {
    for e in entries {
        assert_eq!(e.baseline_fp, base.nodes[&e.dependency].fp, "{e:?}");
        assert_eq!(e.current_fp, now.nodes[&e.dependency].fp, "{e:?}");
        if let Some(p) = &e.passed_on {
            assert_eq!(p.origin_fp, now.nodes[&p.origin].fp, "{e:?}");
            // A passed-on pair's dependency did not change; the origin did.
            assert_eq!(e.baseline_fp, e.current_fp, "{e:?}");
            assert_ne!(base.nodes[&p.origin].fp, p.origin_fp, "{e:?}");
        } else {
            assert_ne!(e.baseline_fp, e.current_fp, "{e:?}");
        }
    }
}

type Exp<'a> = (&'a str, &'a str, &'a str, Option<(&'a str, &'a str)>);

/// (dependent, dependency, status, passed_on as (reviewed, origin)).
type Row = (String, String, String, Option<(String, String)>);

fn simple(entries: &[StaleEntry]) -> Vec<Row> {
    entries
        .iter()
        .map(|e| {
            (
                e.dependent.to_string(),
                e.dependency.to_string(),
                e.status.as_str().to_string(),
                e.passed_on
                    .as_ref()
                    .map(|p| (p.reviewed.to_string(), p.origin.to_string())),
            )
        })
        .collect()
}

fn want(list: &[Exp<'_>]) -> Vec<Row> {
    list.iter()
        .map(|(a, b, s, p)| {
            (
                a.to_string(),
                b.to_string(),
                s.to_string(),
                p.map(|(r, o)| (r.to_string(), o.to_string())),
            )
        })
        .collect()
}

const A: &str = "rule-a#term";
const B: &str = "rule-b#reminder";
const C: &str = "rule-c#escalate";
const D: &str = "rule-d#collect";

/// The spec's independent test and scenarios 1, 4 and 6 on the chain A ← B ← C ← D; FR-024
/// (`ack --prune` compares `origin_fp`).
#[test]
fn chain_passes_review_on_and_expires() {
    let mut c = Case::fixture("passed-on-chain", "v2");
    // Only B is directly stale; nothing is passed on while it is unresolved.
    assert_eq!(simple(&c.entries()), want(&[(B, A, "unresolved", None)]));
    // Acknowledge B on A: C becomes stale on B, passed on from A.
    assert_eq!(c.ack(B, A, None), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            (B, A, "acknowledged", None),
            (C, B, "unresolved", Some((B, A))),
        ])
    );
    // Acknowledge C (passed-on; its only origin, so no --origin needed): D on C.
    assert_eq!(c.ack(C, B, None), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            (B, A, "acknowledged", None),
            (C, B, "acknowledged", Some((B, A))),
            (D, C, "unresolved", Some((C, A))),
        ])
    );
    assert_eq!(c.ack(C, B, None).as_deref(), Some("already-acknowledged"));
    // D on C with an explicit origin; an origin it was not passed on from is refused.
    assert_eq!(c.ack(D, C, Some(B)).as_deref(), Some("not-stale"));
    assert_eq!(c.ack(D, C, Some(A)), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            (B, A, "acknowledged", None),
            (C, B, "acknowledged", Some((B, A))),
            (D, C, "acknowledged", Some((C, A))),
        ])
    );
    // FR-022: the passed-on entries record origin and origin_fp; the file is version 2.
    let acks_v2 = c.acks.clone().unwrap();
    assert!(acks_v2.starts_with("{\"plumb_acks\":2}\n"), "{acks_v2}");
    let (entries, malformed) = read_acks(&acks_v2);
    assert!(malformed.is_empty());
    let origins: Vec<(String, Option<String>, bool)> = entries
        .iter()
        .map(|(_, a)| {
            (
                a.dependent.to_string(),
                a.origin.as_ref().map(ToString::to_string),
                a.origin_fp.is_some(),
            )
        })
        .collect();
    assert_eq!(
        origins,
        [
            (B.to_string(), None, false),
            (C.to_string(), Some(A.to_string()), true),
            (D.to_string(), Some(A.to_string()), true),
        ]
    );
    let a_v2_fp = c.current_lock().nodes[&addr(A)].fp.clone();
    for (_, a) in &entries {
        if a.origin.is_some() {
            assert_eq!(a.origin_fp.as_deref(), Some(a_v2_fp.as_str()));
        }
    }

    // Scenario 6: after a successful lock no passed-on pair (and nothing else) remains.
    c.lock();
    assert_eq!(simple(&c.entries()), want(&[]));

    // Scenario 4: the origin changes again. B is stale again; once B is acknowledged again,
    // C's passed-on acknowledgement (made for the previous version of A) no longer applies.
    c.apply(&fixture_dir("passed-on-chain/changes/v3"));
    assert_eq!(simple(&c.entries()), want(&[(B, A, "unresolved", None)]));
    assert_eq!(c.ack(B, A, None), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            (B, A, "acknowledged", None),
            (C, B, "unresolved", Some((B, A))),
        ])
    );
    assert_eq!(c.ack(C, B, None), None);
    assert_eq!(c.ack(D, C, None), None);
    c.lock();

    // FR-024: prune removes the old entries: B's (fp of A at v2) and C's and D's, whose `fp`
    // (of B and C, unchanged) is still in the lock but whose `origin_fp` (A at v2) is not.
    let run = prune(&c.corpus());
    assert_eq!(run.result.refused, None);
    let pruned: Vec<(String, bool)> = run
        .result
        .pruned
        .iter()
        .map(|a| (a.dependent.to_string(), a.origin.is_some()))
        .collect();
    assert_eq!(
        pruned,
        [
            (B.to_string(), false),
            (C.to_string(), true),
            (D.to_string(), true),
        ]
    );
    for a in &run.result.pruned {
        if a.origin.is_some() {
            assert_eq!(a.origin_fp.as_deref(), Some(a_v2_fp.as_str()));
        }
    }
    let kept = read_acks(&run.text.unwrap()).0;
    assert_eq!(kept.len(), 3);
    let a_v3_fp = c.current_lock().nodes[&addr(A)].fp.clone();
    assert!(
        kept.iter()
            .all(|(_, a)| a.origin_fp.is_none() || a.origin_fp.as_deref() == Some(&*a_v3_fp))
    );
}

/// Scenario 2: an updated intermediate passes nothing on; its dependents are stale on it by
/// 001's rule. C was reached as a passed-on pair but its own text changed: (C, B) is `updated`,
/// and D is directly stale on C, so no passed-on pair (D, C) exists (FR-023).
#[test]
fn updated_intermediate_passes_nothing_on() {
    let mut c = Case::fixture("passed-on-chain", "c-updated");
    assert_eq!(
        simple(&c.entries()),
        want(&[(B, A, "unresolved", None), (D, C, "unresolved", None)])
    );
    assert_eq!(c.ack(B, A, None), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            (B, A, "acknowledged", None),
            (C, B, "updated", Some((B, A))),
            (D, C, "unresolved", None),
        ])
    );
    // An updated passed-on pair cannot be acknowledged.
    assert_eq!(c.ack(C, B, None).as_deref(), Some("not-stale"));
}

/// Scenario 3: an escalated passed-on pair passes nothing on; an escalation without the origin,
/// or for a previous version of the origin, does not apply to it (FR-022).
#[test]
fn escalated_intermediate_passes_nothing_on() {
    let mut c = Case::fixture("passed-on-chain", "v2");
    assert_eq!(c.ack(B, A, None), None);
    let entries = c.entries();
    let cb = entries.iter().find(|e| e.dependent == addr(C)).unwrap();
    // A direct-style escalation (no origin) of the same pair does not apply.
    let mut direct = PairEscalation::for_entry(cb, "Direct?");
    direct.origin = None;
    direct.origin_fp = None;
    c.escalations = Some(render_escalations(&[Escalation::Pair(direct)]));
    assert_eq!(
        simple(&c.entries()),
        want(&[
            (B, A, "acknowledged", None),
            (C, B, "unresolved", Some((B, A))),
        ])
    );
    // Recorded for another origin fingerprint: does not apply either.
    let mut old = PairEscalation::for_entry(cb, "Old?");
    old.origin_fp = Some(c.base_lock.nodes[&addr(A)].fp.clone());
    c.escalations = Some(render_escalations(&[Escalation::Pair(old)]));
    assert_eq!(c.entries()[1].status.as_str(), "unresolved");
    // The real escalation: C is escalated with its question, and D gets nothing.
    c.escalations = None;
    c.escalate(cb, "Does the escalation period depend on the payment term?");
    let entries = c.entries();
    assert_eq!(
        simple(&entries),
        want(&[
            (B, A, "acknowledged", None),
            (C, B, "escalated", Some((B, A))),
        ])
    );
    assert_eq!(
        entries[1].question.as_deref(),
        Some("Does the escalation period depend on the payment term?")
    );
    let line = c.escalations.as_deref().unwrap().lines().nth(1).unwrap();
    assert!(
        line.contains("\"origin\":\"rule-a#term\",\"origin_fp\":"),
        "{line}"
    );
    // Acknowledging it (the user decided) passes review on to D.
    assert_eq!(c.ack(C, B, None), None);
    assert_eq!(c.entries()[2].dependent, addr(D));
}

/// FR-020 scope (001/FR-015): dependents of the intermediate, of its enclosing section and of
/// its file; not of a sibling or a subsection, not soft ones.
#[test]
fn scope_is_intermediate_enclosing_sections_and_file() {
    const I: &str = "rule-i#inner";
    const O: &str = "rule-o#s";
    let mut c = Case::fixture("passed-on-scope", "v2");
    assert_eq!(simple(&c.entries()), want(&[(I, O, "unresolved", None)]));
    assert_eq!(c.ack(I, O, None), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            ("proc-x#a", I, "unresolved", Some((I, O))),
            ("proc-x#b", "rule-i#outer", "unresolved", Some((I, O))),
            ("proc-x#c", "rule-i", "unresolved", Some((I, O))),
            (I, O, "acknowledged", None),
        ])
    );
    // The acknowledgement names the address the dependent declares.
    assert_eq!(c.ack("proc-x#c", "rule-i", None), None);
    assert_eq!(c.ack("proc-x#c", I, None).as_deref(), Some("not-stale"));
}

/// FR-023: no passed-on pair for a (dependent, dependency) that is directly stale.
#[test]
fn directly_stale_pair_is_not_passed_on() {
    const I: &str = "rule-i#inner";
    const O: &str = "rule-o#s";
    let mut c = Case::fixture("passed-on-scope", "file-also-changed");
    assert_eq!(c.ack(I, O, None), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            ("proc-x#a", I, "unresolved", Some((I, O))),
            ("proc-x#b", "rule-i#outer", "unresolved", Some((I, O))),
            ("proc-x#c", "rule-i", "unresolved", None),
            ("proc-x#d", "rule-i#sibling", "unresolved", None),
            (I, O, "acknowledged", None),
        ])
    );
}

/// Scenario 5: around an allowed cycle every passed-on pair is reported once and the
/// computation ends.
#[test]
fn cycle_reports_each_pair_once() {
    const A: &str = "rule-a#term";
    const B: &str = "rule-b#reminder";
    const C: &str = "rule-c#interest";
    const D: &str = "rule-d#statement";
    let mut c = Case::fixture("passed-on-cycle", "v2");
    assert_eq!(c.ack(B, A, None), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            (B, A, "acknowledged", None),
            (C, B, "unresolved", Some((B, A))),
        ])
    );
    assert_eq!(c.ack(C, B, None), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            (B, A, "acknowledged", None),
            (B, C, "unresolved", Some((C, A))),
            (C, B, "acknowledged", Some((B, A))),
            (D, C, "unresolved", Some((C, A))),
        ])
    );
    // Back around the cycle: (B, origin A) was already reached, nothing new.
    assert_eq!(c.ack(B, C, None), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            (B, A, "acknowledged", None),
            (B, C, "acknowledged", Some((C, A))),
            (C, B, "acknowledged", Some((B, A))),
            (D, C, "unresolved", Some((C, A))),
        ])
    );
}

/// One pair per origin; `--origin` selects; `ambiguous-origin` without it (FR-022, FR-023).
#[test]
fn one_pair_per_origin() {
    const I: &str = "rule-i#s";
    const O1: &str = "rule-o1#s";
    const O2: &str = "rule-o2#s";
    const X: &str = "proc-x#step-1";
    let mut c = Case::fixture("passed-on-origins", "v2");
    assert_eq!(c.ack(I, O1, None), None);
    assert_eq!(c.ack(I, O2, None), None);
    let entries = c.entries();
    assert_eq!(
        simple(&entries),
        want(&[
            (X, I, "unresolved", Some((I, O1))),
            (X, I, "unresolved", Some((I, O2))),
            (I, O1, "acknowledged", None),
            (I, O2, "acknowledged", None),
        ])
    );
    assert_eq!(c.ack(X, I, None).as_deref(), Some("ambiguous-origin"));
    assert_eq!(c.ack(X, I, Some("rule-o3#s")).as_deref(), Some("not-stale"));
    assert_eq!(
        c.ack(X, I, Some("not an address")).as_deref(),
        Some("address")
    );
    // An origin given for a direct pair selects nothing.
    assert_eq!(c.ack(I, O1, Some(O1)).as_deref(), Some("not-stale"));
    assert_eq!(c.ack(X, I, Some(O1)), None);
    let o2 = entries[1].clone();
    c.escalate(&o2, "Does the reminder state the new interest rate?");
    assert_eq!(
        simple(&c.entries()),
        want(&[
            (X, I, "acknowledged", Some((I, O1))),
            (X, I, "escalated", Some((I, O2))),
            (I, O1, "acknowledged", None),
            (I, O2, "acknowledged", None),
        ])
    );
}

/// Scenario 1 (eval S1) on the invoicing corpus.
#[test]
fn s1_flags_dunning_step_1() {
    const ST: &str = "rule-payment-terms#standard-term";
    const FR: &str = "rule-reminders#first-reminder";
    let mut c = Case::new(
        &fixture_dir("invoicing"),
        &fixture_dir("passed-on-s1/changes/standard-term-45"),
    );
    // The fixture's committed lock is the baseline we derived.
    assert_eq!(
        c.lock_text,
        std::fs::read_to_string(fixture_dir("invoicing/plumb.lock")).unwrap()
    );
    assert_eq!(c.ack(FR, ST, None), None);
    assert_eq!(
        simple(&c.entries()),
        want(&[
            ("proc-customer-onboarding#terms", ST, "unresolved", None),
            ("proc-dunning#step-1", FR, "unresolved", Some((FR, ST))),
            ("proc-invoice-approval#step-1", ST, "unresolved", None),
            ("proc-invoice-approval#step-2", ST, "unresolved", None),
            (FR, ST, "acknowledged", None),
        ])
    );
}

/// 002 FR-039: a passed-on acknowledgement's caveat is shown on its pair, like a direct one's.
#[test]
fn passed_on_acknowledgement_shows_its_caveat() {
    let mut c = Case::fixture("passed-on-chain", "v2");
    assert_eq!(c.ack(B, A, None), None);
    let run = ack(
        &c.corpus(),
        &AckRequest {
            dependent: C,
            dependency: B,
            origin: None,
            reason: "Its own text still holds.",
            caveat: Some("Worth a second look by finance."),
        },
    );
    assert!(run.result.refused.is_none(), "{:?}", run.result.refused);
    assert_eq!(
        run.result.added[0].origin.as_ref().map(ToString::to_string),
        Some(A.to_string())
    );
    c.acks = Some(run.text.unwrap());
    let caveats: Vec<(String, String, &str, Option<String>)> = c
        .entries()
        .into_iter()
        .map(|e| {
            (
                e.dependent.to_string(),
                e.dependency.to_string(),
                e.status.as_str(),
                e.caveat,
            )
        })
        .collect();
    assert_eq!(
        caveats,
        [
            (B.to_string(), A.to_string(), "acknowledged", None),
            (
                C.to_string(),
                B.to_string(),
                "acknowledged",
                Some("Worth a second look by finance.".to_string())
            ),
            (D.to_string(), C.to_string(), "unresolved", None),
        ]
    );
}
