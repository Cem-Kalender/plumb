//! `plumb status` (002 FR-035, FR-036, FR-039, FR-013; data-model.md `StatusReport`): a
//! plain-language overview of the knowledge base against its committed lock, and the one next
//! step chosen by a fixed rule from plumb's own states.
//!
//! Every list comes from the completion check ([`crate::completion`]), so status, `check`, the
//! stop hook and `lock` never disagree about what is open. Status adds what changed since the
//! lock, every caveat in `plumb.acks` (until `ack --prune` removes its acknowledgement), the
//! escalations that no longer apply (the ones `escalate --prune` removes), whether the lock is
//! out of date, and the next step.
//!
//! The next step (FR-036), the first that applies:
//! 1. `fix-error`: some input could not be read (a schema error has no overview at all; the CLI
//!    exits 3 before one exists);
//! 2. `decide-schema` (009 FR-015): open `draft` entries of `plumb.toml` (`schema.draft`
//!    findings that are not escalated; `plumb.toml` always counts as touched);
//! 3. `adopt` (009 FR-015): touched files without an ID (`frontmatter.missing`, `id.missing`, or
//!    an empty `id`), with their folders;
//! 4. `fix-findings`: findings in files changed since the lock that are not escalated;
//! 5. `review`: unresolved stale pairs;
//! 6. `wait-on-user`: escalated pairs or findings, repeating the questions;
//! 7. `link-mentions` (003 FR-012): nothing above, a lock exists, and unlinked mentions in
//!    touched files (advisory: only status's next step; `check`, the stop hook and `lock`
//!    ignore mentions);
//! 8. `lock`: nothing open, but `plumb.lock` or `plumb.snapshot` is missing or differs from what
//!    `plumb lock` would write (what `plumb lock --check` compares);
//! 9. `none`.

use serde::Serialize;

use crate::acks::Ack;
use crate::completion::Completion;
use crate::escalations::{Applying, Escalation};
use crate::model::Address;
use crate::stale::StaleEntry;
use crate::validate::finding::Finding;
use crate::{Corpus, InputError, Parsed};

/// An address that changed since the lock (data-model.md `StatusReport.changed`): its
/// fingerprint differs from the lock's, or the lock lacks it (new), or the lock has it and the
/// corpus no longer does (`deleted`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ChangedAddress {
    pub address: Address,
    pub deleted: bool,
}

/// Every `NextStep.command` [`next_step`] can return (009 FR-030 checks each against the CLI).
pub const NEXT_STEP_COMMANDS: [&str; 4] = [
    "plumb validate",
    "plumb stale",
    "plumb mentions --touched",
    "plumb lock",
];

/// data-model.md `NextStep.kind`, in the order of the rule (FR-036).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum NextStepKind {
    FixError,
    // 009 (FR-015): decide the open `draft` entries of plumb.toml.
    DecideSchema,
    // 009 (FR-015): give the files without an ID their frontmatter (`plumb adopt`).
    Adopt,
    FixFindings,
    Review,
    WaitOnUser,
    // 003 (FR-012): link or mark the unlinked mentions in touched files.
    LinkMentions,
    Lock,
    None,
}

/// 003 data-model.md `StatusReport.mentions`: unlinked mentions in touched files and in the
/// whole corpus (advisory).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct StatusMentions {
    pub touched: usize,
    pub corpus: usize,
    /// 006 FR-036: open undefined citations in touched files and in the corpus (advisory;
    /// never selects the next step).
    pub undefined: StatusUndefined,
    /// 008 FR-005: ambiguous paths in touched files and in the corpus (advisory; never selects
    /// the next step); omitted when both are zero.
    #[serde(default, skip_serializing_if = "StatusPathCounts::is_zero")]
    pub ambiguous_paths: StatusPathCounts,
    /// 008 FR-012: open unresolved paths in touched files and in the corpus (advisory; never
    /// selects the next step); omitted when both are zero.
    #[serde(default, skip_serializing_if = "StatusPathCounts::is_zero")]
    pub unresolved_paths: StatusPathCounts,
}

/// 008 contracts/cli.md `status.mentions.ambiguous_paths` and `.unresolved_paths`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct StatusPathCounts {
    pub touched: usize,
    pub corpus: usize,
}

impl StatusPathCounts {
    pub fn is_zero(&self) -> bool {
        self.touched + self.corpus == 0
    }
}

/// 006 contracts/cli.md `status.mentions.undefined`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct StatusUndefined {
    pub touched: usize,
    pub corpus: usize,
}

/// data-model.md `NextStep`: what to do next, in plain words, and the command that does it or
/// shows the details (`null` when there is none: the user decides, or nothing is to do).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct NextStep {
    pub kind: NextStepKind,
    pub message: String,
    pub command: Option<String>,
}

/// data-model.md `StatusReport` (the `result` of `plumb status`; contracts/output-json.md).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct StatusReport {
    /// `committed` when `plumb.lock` exists, `null` when there is no lock yet.
    pub baseline: Option<&'static str>,
    /// Addresses changed since the lock, sorted by address; empty without a lock.
    pub changed: Vec<ChangedAddress>,
    /// Unresolved stale pairs (passed-on pairs have `passed_on` set), with full texts.
    pub review: Vec<StaleEntry>,
    /// Escalated stale pairs, with their questions.
    pub escalated_pairs: Vec<StaleEntry>,
    /// Escalated findings in files changed since the lock, with their questions.
    pub escalated_findings: Vec<Finding>,
    /// Every acknowledgement in `plumb.acks` with a caveat, until `ack --prune` removes it
    /// (FR-039).
    pub caveats: Vec<Ack>,
    /// Escalations that no longer apply (FR-013); `escalate --prune` removes exactly these.
    /// Empty without a lock (prune needs one).
    pub inert_escalations: Vec<Escalation>,
    /// Findings in files changed since the lock that are not escalated (they block).
    pub touched_findings: Vec<Finding>,
    pub next_step: NextStep,
    /// 003 (additive, FR-012): unlinked mentions in touched files and in the corpus.
    pub mentions: StatusMentions,
    /// 006 (additive, FR-025 (a)): the problems of `plumb.notlinks` (absent when none); a
    /// malformed line is also the input error `notlinks`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notlinks_problems: Vec<crate::notlinks::NotlinksProblem>,
}

/// A status run.
#[derive(Clone, Debug)]
pub struct StatusRun {
    pub result: StatusReport,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// The status of the corpus against its committed lock.
pub fn status(corpus: &Corpus) -> StatusRun {
    let parsed = corpus.parse();
    let c = crate::completion::completion_parsed(corpus, &parsed);
    let changed = changed(corpus, &parsed);
    // What `plumb lock --check` compares: the lock and (002 US2) the snapshot.
    let lock_current = corpus.lock.is_some()
        && corpus.lock_text.as_deref() == Some(crate::lockfile::render_parsed(&parsed).as_str())
        && corpus.snapshot.as_deref()
            == Some(crate::snapshot::render_corpus(corpus, &parsed).as_str());
    let inert_escalations = inert(corpus, &c);
    let mut caveats: Vec<Ack> = crate::acks::entries(corpus)
        .into_iter()
        .filter(|a| a.caveat.is_some())
        .collect();
    caveats.sort();
    caveats.dedup();
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    // 003: advisory counts, after the completion check is final (Principle V).
    let counts = crate::mentions::status_counts(corpus, &parsed);
    let mentions = StatusMentions {
        touched: counts.unlinked_touched,
        corpus: counts.unlinked_corpus,
        undefined: StatusUndefined {
            touched: counts.undefined_touched,
            corpus: counts.undefined_corpus,
        },
        ambiguous_paths: StatusPathCounts {
            touched: counts.ambiguous_paths_touched,
            corpus: counts.ambiguous_paths_corpus,
        },
        unresolved_paths: StatusPathCounts {
            touched: counts.unresolved_paths_touched,
            corpus: counts.unresolved_paths_corpus,
        },
    };
    let next_step = next_step(
        &c,
        corpus.lock.is_some(),
        lock_current,
        !errors.is_empty(),
        mentions.touched,
    );
    StatusRun {
        result: StatusReport {
            baseline: corpus.lock.as_ref().map(|_| "committed"),
            changed,
            review: c.unresolved,
            escalated_pairs: c.escalated_pairs,
            escalated_findings: c.escalated_findings,
            caveats,
            inert_escalations,
            touched_findings: c.findings,
            next_step,
            mentions,
            notlinks_problems: crate::notlinks::corpus_problems(corpus),
        },
        complete: corpus.input_errors.is_empty() && parsed.documents.iter().all(|d| d.complete),
        errors,
    }
}

/// Merge of the lock's nodes and the current fingerprints, both sorted by address: linear.
fn changed(corpus: &Corpus, parsed: &Parsed) -> Vec<ChangedAddress> {
    let Some(lock) = &corpus.lock else {
        return Vec::new();
    };
    let current = crate::stale::current_fingerprints(parsed);
    let mut out = Vec::new();
    let (mut old, mut new) = (lock.nodes.iter().peekable(), current.iter().peekable());
    loop {
        crate::work::step(1);
        let (in_lock, in_corpus) = (
            old.peek().map(|(a, n)| (*a, n.fp.as_str())),
            new.peek().map(|(a, fp)| (*a, **fp)),
        );
        match (in_lock, in_corpus) {
            (None, None) => break,
            (Some((a, _)), b) if b.is_none_or(|(b, _)| a < b) => {
                out.push(ChangedAddress {
                    address: a.clone(),
                    deleted: true,
                });
                old.next();
            }
            (a, Some((b, _))) if a.is_none_or(|(a, _)| b < a) => {
                out.push(ChangedAddress {
                    address: b.clone(),
                    deleted: false,
                });
                new.next();
            }
            (Some((a, fp_then)), Some((_, fp_now))) => {
                if fp_then != fp_now {
                    out.push(ChangedAddress {
                        address: a.clone(),
                        deleted: false,
                    });
                }
                old.next();
                new.next();
            }
            // Unreachable: equal addresses are the arm above.
            _ => break,
        }
    }
    out
}

/// The escalations in `plumb.escalations` that no longer apply ([`Applying`]), sorted; empty
/// without a lock.
pub fn inert(corpus: &Corpus, c: &Completion) -> Vec<Escalation> {
    if corpus.lock.is_none() {
        return Vec::new();
    }
    let applying = Applying::new(
        &c.escalated_pairs,
        c.findings
            .iter()
            .chain(&c.escalated_findings)
            .chain(&c.untouched),
    );
    let mut out: Vec<Escalation> = crate::escalations::entries(corpus)
        .into_iter()
        .filter(|e| !applying.applies(e))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// 009 FR-015: the `adopt` step, when a touched file has no ID (`frontmatter.missing`,
/// `id.missing`, or an empty-string `id`, reported as `id.format` with an empty value); the
/// files' parent directories (`.` for the root) with counts, at most 10.
fn adopt_step(c: &Completion) -> Option<NextStep> {
    use crate::validate::finding::RuleCode;
    let files: std::collections::BTreeSet<&str> = c
        .findings
        .iter()
        .filter(|f| match f.rule {
            RuleCode::FrontmatterMissing | RuleCode::IdMissing => true,
            RuleCode::IdFormat => f.value.is_empty(),
            _ => false,
        })
        .map(|f| f.path.as_str())
        .collect();
    if files.is_empty() {
        return None;
    }
    let mut folders: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for p in &files {
        *folders
            .entry(p.rsplit_once('/').map_or(".", |(d, _)| d))
            .or_default() += 1;
    }
    let mut listed: Vec<String> = folders
        .iter()
        .take(10)
        .map(|(d, n)| format!("{d} ({n})"))
        .collect();
    if folders.len() > 10 {
        listed.push(format!("and {} more", folders.len() - 10));
    }
    let n = files.len();
    Some(NextStep {
        kind: NextStepKind::Adopt,
        message: format!(
            "Give the {} without an ID {} frontmatter: run one `plumb adopt <type> <pattern>` per document type, instruction files first. A pattern is relative to the corpus root and selects files of that type only, for example `plumb adopt <type> 'docs/new.md'` for one file or `plumb adopt <type> 'docs/*.md'` for a folder. Folders: {}.",
            plural(n, "file", "files"),
            if n == 1 { "its" } else { "their" },
            listed.join(", ")
        ),
        command: Some("plumb validate".to_string()),
    })
}

/// The next step (FR-036; 003 FR-012), from plumb's states only. `mentions` is the number of
/// unlinked mentions in touched files.
pub fn next_step(
    c: &Completion,
    has_lock: bool,
    lock_current: bool,
    errors: bool,
    mentions: usize,
) -> NextStep {
    let step = |kind, message: String, command: Option<&str>| NextStep {
        kind,
        message,
        command: command.map(str::to_string),
    };
    if errors {
        return step(
            NextStepKind::FixError,
            "Fix the input errors listed with this overview: plumb could not read part of the knowledge base, so the overview may be incomplete.".into(),
            None,
        );
    }
    let drafts = c
        .findings
        .iter()
        .filter(|f| f.rule == crate::validate::finding::RuleCode::SchemaDraft)
        .count();
    if drafts > 0 {
        return step(
            NextStepKind::DecideSchema,
            format!(
                "Decide the {} in plumb.toml (schema.draft): {}answer its question, edit the table, then delete the draft line.",
                plural(drafts, "draft entry", "draft entries"),
                if drafts == 1 { "" } else { "for each one, " }
            ),
            Some("plumb validate"),
        );
    }
    if let Some(s) = adopt_step(c) {
        return s;
    }
    if !c.findings.is_empty() {
        let n = c.findings.len();
        let them = if n == 1 { "it" } else { "one" };
        let place = if has_lock {
            "in files changed since the last lock"
        } else {
            "(there is no lock yet, so every file counts as changed)"
        };
        return step(
            NextStepKind::FixFindings,
            format!(
                "Fix the {} {place}, or escalate {them} to the user if only the user can decide.",
                plural(n, "validation finding", "validation findings")
            ),
            Some("plumb validate"),
        );
    }
    if !c.unresolved.is_empty() {
        let n = c.unresolved.len();
        return step(
            NextStepKind::Review,
            format!(
                "Review the {}: {}update it, acknowledge it if it still holds, or escalate it to the user if only the user can decide.",
                plural(n, "unresolved dependent", "unresolved dependents"),
                if n == 1 { "" } else { "for each one, " }
            ),
            Some("plumb stale"),
        );
    }
    let questions: Vec<String> = c
        .escalated_pairs
        .iter()
        .map(|e| {
            format!(
                "{} on {}: {}",
                e.dependent,
                e.dependency,
                e.question.as_deref().unwrap_or_default()
            )
        })
        .chain(c.escalated_findings.iter().map(|f| {
            format!(
                "{}: {} (finding {} [{}])",
                f.path,
                f.escalation_question.as_deref().unwrap_or_default(),
                f.rule.as_str(),
                f.value
            )
        }))
        .enumerate()
        .map(|(i, q)| format!("({}) {q}", i + 1))
        .collect();
    if !questions.is_empty() {
        return step(
            NextStepKind::WaitOnUser,
            format!(
                "The knowledge base is waiting on the user's decision on {}: {} Answer {}; the agent then updates, acknowledges or fixes {}.",
                plural(questions.len(), "escalated item", "escalated items"),
                questions.join(" "),
                if questions.len() == 1 {
                    "the question"
                } else {
                    "each question"
                },
                if questions.len() == 1 {
                    "the item"
                } else {
                    "each item"
                }
            ),
            None,
        );
    }
    // Without a lock every file is touched; a corpus before its first lock is not asked to link
    // its mentions (lead decision): counts only, the next step stays the first lock.
    if mentions > 0 && has_lock {
        return step(
            NextStepKind::LinkMentions,
            format!(
                "Link or mark the {} in touched files: declare the reference (plumb link) where the text depends on or refers to the named item, otherwise mark it as a plain mention. Mentions are advisory: they never block.",
                plural(mentions, "unlinked mention", "unlinked mentions")
            ),
            Some("plumb mentions --touched"),
        );
    }
    if !has_lock {
        return step(
            NextStepKind::Lock,
            "Nothing is open, but there is no lock yet. Record the current state, so later changes can be checked against it.".into(),
            Some("plumb lock"),
        );
    }
    if !lock_current {
        return step(
            NextStepKind::Lock,
            "Nothing is open, but the lock (plumb.lock and plumb.snapshot) is out of date. Record the current state.".into(),
            Some("plumb lock"),
        );
    }
    step(
        NextStepKind::None,
        "Nothing to do: nothing is open and the lock matches the knowledge base.".into(),
        None,
    )
}

#[cfg(test)]
mod tests {
    use crate::Corpus;
    use crate::model::RelPath;
    use crate::schema::parse_schema;

    /// Rules `0..n`; rule `i` has the section text `text(i)`, or is absent when it is `None`.
    fn rules(n: usize, text: impl Fn(usize) -> Option<&'static str>) -> Corpus {
        let mut c =
            Corpus::new(parse_schema(include_str!("../../../examples/schema/plumb.toml")).unwrap());
        for i in 0..n {
            let Some(body) = text(i) else { continue };
            c.insert_file(
                RelPath::new(&format!("rules/r{i:06}.md")).unwrap(),
                &format!(
                    "---\nid: rule-r{i:06}\ntype: rule\ntitle: R\n---\n# R\n\n## S\n<!-- plumb:anchor s -->\n\n{body}\n"
                ),
            );
        }
        c
    }

    /// What changed since the lock is one merge of two sorted lists: with every other rule
    /// changed, every third deleted and a quarter more added, 4× the rules cost less than 6×
    /// the counted work.
    #[test]
    fn changed_work_is_linear() {
        let measure = |n: usize| {
            let old = rules(n, |_| Some("Old."));
            let mut now = rules(n + n / 4, |i| match i {
                i if i % 3 == 0 && i < n => None,
                i if i % 2 == 0 => Some("New."),
                _ => Some("Old."),
            });
            let (lock, errors) = crate::lockfile::read_lock(&crate::lockfile::render(&old));
            assert!(errors.is_empty());
            now.lock = Some(lock);
            let parsed = now.parse();
            crate::work::take();
            let changed = super::changed(&now, &parsed);
            let w = crate::work::take();
            assert!(changed.iter().any(|c| c.deleted));
            assert!(changed.len() > n / 2);
            w
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0 && large < small * 6, "{small} → {large}");
    }
}
