//! Text output: a rendering of the same result as JSON, one line per item. Never a source of
//! information the JSON lacks (Principle IV).

use plumb_core::edit::Refusal;
use plumb_core::impact::{Impact, ImpactEntry, ImpactResult};
use plumb_core::lockfile::LockResult;
use plumb_core::output::OutputError;
use plumb_core::stale::{StaleEntry, Staleness};
use plumb_core::validate::Validation;
use plumb_core::validate::finding::Finding;

/// Escape control characters so every rendered item stays on one line: `\n`, `\r`, `\t`
/// and other controls as `\u{..}`; backslashes are kept as they are.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// `<n> <one>` or `<n> <many>`: every count in text output agrees with its noun.
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `error: <path>:<line>: <message>` (path and line omitted when unknown).
pub fn error_line(e: &OutputError) -> String {
    let mut loc = String::new();
    if let Some(p) = &e.path {
        loc.push_str(&esc(p));
        if let Some(l) = e.line {
            loc.push_str(&format!(":{l}"));
        }
        loc.push_str(": ");
    }
    if let Some(k) = &e.key {
        loc.push_str(&format!("[{}] ", esc(k)));
    }
    let mut line = format!("error ({}): {loc}{}", e.kind, esc(&e.message));
    // 002 FR-030: a path error names the working directory and the resolved path (a `no-corpus`
    // message already does).
    if let (Some(cwd), Some(resolved)) = (&e.cwd, &e.resolved)
        && !e.message.contains(resolved.as_str())
    {
        line.push_str(&format!(
            " (working directory `{}`, resolved to `{}`)",
            esc(cwd),
            esc(resolved)
        ));
    }
    line
}

/// `<path>:<line>: <rule>: <message> [<value>] — fix: <fix>` plus suggestion and related.
pub fn finding_line(f: &Finding) -> String {
    let mut s = format!(
        "{}:{}: {}: {}",
        esc(f.path.as_str()),
        f.line,
        f.rule.as_str(),
        esc(&f.message)
    );
    if !f.value.is_empty() {
        s.push_str(&format!(" [{}]", esc(&f.value)));
    }
    s.push_str(&format!(" — fix: {}", esc(&f.fix)));
    if let Some(sug) = &f.suggestion {
        s.push_str(&format!(" (did you mean `{}`?)", esc(sug)));
    }
    if !f.related.is_empty() {
        let related: Vec<String> = f
            .related
            .iter()
            .map(|r| format!("{}:{}", esc(r.path.as_str()), r.line))
            .collect();
        s.push_str(&format!("; see {}", related.join(", ")));
    }
    if let Some(q) = &f.escalation_question {
        s.push_str(&format!(" — escalated, question: {}", esc(q)));
    }
    s
}

/// The last line of `validate` text output.
pub fn validate_summary(v: &Validation) -> String {
    let r = &v.result;
    let mut s = match r.findings.len() {
        0 => format!(
            "plumb validate: no findings in {}",
            plural(r.files, "file", "files")
        ),
        n => format!(
            "plumb validate: {} in {}",
            plural(n, "finding", "findings"),
            plural(r.files, "file", "files")
        ),
    };
    if !v.complete {
        s.push_str(" (incomplete: some input could not be processed)");
    }
    s
}

pub fn entry_line(list: &str, e: &ImpactEntry) -> String {
    let via: Vec<String> = e
        .via
        .iter()
        .map(|l| format!("{}:{}", esc(l.path.as_str()), l.line))
        .collect();
    format!(
        "{list} {} {} ({}) via {}",
        e.distance,
        e.address,
        e.class,
        via.join(", ")
    )
}

/// The `impact` result, one line per item: the refusal, or the changed items, the direct,
/// transitive and soft entries (already sorted), and each traversed cycle component.
pub fn impact_lines(r: &ImpactResult) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(e) = &r.refused {
        let mut s = format!(
            "error: {}: {} [{}] — fix: {}",
            e.rule.as_str(),
            esc(&e.message),
            esc(&e.value),
            esc(&e.fix)
        );
        if let Some(sug) = &e.suggestion {
            s.push_str(&format!(" (did you mean `{}`?)", esc(sug)));
        }
        lines.push(s);
        return lines;
    }
    for c in &r.changed {
        lines.push(format!("changed {c}"));
    }
    for e in &r.direct {
        lines.push(entry_line("direct", e));
    }
    for e in &r.transitive {
        lines.push(entry_line("transitive", e));
    }
    for e in &r.soft {
        lines.push(entry_line("soft", e));
    }
    for c in &r.cycles {
        let mut chain = c
            .example
            .first()
            .map(|s| s.from.to_string())
            .unwrap_or_default();
        for s in &c.example {
            chain.push_str(if s.kind == "contains" {
                " =contains=> "
            } else {
                " -> "
            });
            chain.push_str(s.to.as_str());
        }
        let members: Vec<&str> = c.members.iter().map(|m| m.as_str()).collect();
        lines.push(format!(
            "cycle {} ({}): {chain}{}",
            members.len(),
            members.join(", "),
            if c.allowed { " (allowed)" } else { "" }
        ));
    }
    lines
}

/// The last line of `impact` text output.
pub fn impact_summary(i: &Impact) -> String {
    let r = &i.result;
    let mut s = if r.refused.is_some() {
        format!("plumb impact: target `{}` refused", esc(&r.target))
    } else if let Some(against) = r.changed_against
        && r.changed.is_empty()
    {
        // `--changed` on a file whose fingerprints match the baseline.
        let baseline = match against {
            "none" => "no lock: nothing to compare with".to_string(),
            b => format!("{b} lock"),
        };
        format!(
            "plumb impact: `{}` has no content change since the baseline ({baseline}); no dependents are affected",
            esc(&r.target)
        )
    } else {
        format!(
            "plumb impact: {}, {} of `{}`",
            plural(r.direct.len(), "direct dependent", "direct dependents"),
            plural(
                r.transitive.len(),
                "transitive dependent",
                "transitive dependents"
            ),
            esc(&r.target)
        )
    };
    if r.soft_requested && r.refused.is_none() {
        s.push_str(&format!(
            ", {}",
            plural(r.soft.len(), "soft referrer", "soft referrers")
        ));
    }
    if r.validation_findings > 0 {
        s.push_str(&format!(
            "; the corpus has {}, dependents may be missing: run `plumb validate`",
            plural(
                r.validation_findings,
                "validation finding",
                "validation findings"
            )
        ));
    }
    if !i.complete {
        s.push_str(" (incomplete: some input could not be processed)");
    }
    s
}

/// `<status>: <dependent> depends on <dependency> (<why>)`, see [`stale_why`], plus
/// ` — question: <q>` for an escalated pair (002 FR-008).
pub fn stale_line(e: &StaleEntry) -> String {
    let mut s = format!(
        "{}: {} depends on {} ({})",
        e.status.as_str(),
        e.dependent,
        e.dependency,
        stale_why(e)
    );
    if let Some(q) = &e.question {
        s.push_str(&format!(" — question: {}", esc(q)));
    }
    s
}

/// Why a pair is stale: its dependency changed or was deleted since the baseline, or, for a
/// passed-on pair (002 FR-020), "reviewed because its dependency <origin> changed".
pub fn stale_why(e: &StaleEntry) -> String {
    match &e.passed_on {
        Some(p) if p.reviewed == e.dependency => {
            format!("reviewed because its dependency {} changed", p.origin)
        }
        Some(p) => format!(
            "{} was reviewed because its dependency {} changed",
            p.reviewed, p.origin
        ),
        None if e.current_fp == plumb_core::stale::DELETED => "deleted since the baseline".into(),
        None => "changed since the baseline".into(),
    }
}

/// The `ack` command for a stale pair; a passed-on pair names its origin (002 FR-022).
pub fn ack_command(e: &StaleEntry) -> String {
    match &e.passed_on {
        Some(p) => format!(
            "plumb ack {} --on {} --origin {} --reason \"…\"",
            e.dependent, e.dependency, p.origin
        ),
        None => format!(
            "plumb ack {} --on {} --reason \"…\"",
            e.dependent, e.dependency
        ),
    }
}

/// The old → new text of a passed-on pair's origin (002 FR-020, FR-016), indented under its
/// line. Without a snapshot (US2) the old text is unavailable.
pub fn passed_on_text_lines(e: &StaleEntry) -> Vec<String> {
    match (&e.passed_on, &e.change) {
        (Some(p), None) => vec![format!(
            "  old text of {}: unavailable (no snapshot)",
            p.origin
        )],
        _ => Vec::new(),
    }
}

/// The last line of `stale` text output.
pub fn stale_summary(s: &Staleness) -> String {
    let r = &s.result;
    let mut line = match r.baseline {
        None => "plumb stale: no baseline (no plumb.lock and no --baseline); run `plumb lock` to create one".to_string(),
        Some(b) => format!(
            "plumb stale: {} unresolved, {} escalated, {} updated, {} acknowledged (baseline: {b} lock)",
            r.counts.unresolved, r.counts.escalated, r.counts.updated, r.counts.acknowledged
        ),
    };
    if !s.complete {
        line.push_str(" (incomplete: some input could not be processed)");
    }
    line
}

/// The `lock` result: what refused it, then the untouched findings that are only listed.
pub fn lock_lines(r: &LockResult) -> Vec<String> {
    let mut lines = Vec::new();
    for e in &r.refused_by.unresolved {
        lines.push(format!("refused by {}", stale_line(e)));
    }
    for f in &r.refused_by.findings {
        lines.push(format!(
            "refused by finding in a touched file: {}",
            finding_line(f)
        ));
    }
    for e in &r.refused_by.escalated {
        lines.push(format!("refused by {}", stale_line(e)));
    }
    for f in &r.refused_by.escalated_findings {
        lines.push(format!(
            "refused by escalated finding in a touched file: {}",
            finding_line(f)
        ));
    }
    for f in &r.untouched {
        lines.push(format!("untouched (not blocking): {}", finding_line(f)));
    }
    lines
}

/// The last line of `lock` text output.
pub fn lock_summary(r: &LockResult, errors: bool) -> String {
    match r.check {
        Some(c) => format!("plumb lock --check: {c}"),
        None if r.written => format!(
            "plumb lock: written ({} in untouched files listed, not blocking)",
            plural(r.untouched_findings, "finding", "findings")
        ),
        None if errors => "plumb lock: not written (input errors above)".to_string(),
        None => {
            let mut s = format!(
                "plumb lock: refused ({}, {} in touched files",
                plural(
                    r.refused_by.unresolved.len(),
                    "unresolved stale dependent",
                    "unresolved stale dependents"
                ),
                plural(r.refused_by.findings.len(), "finding", "findings")
            );
            let waiting = r.refused_by.escalated.len() + r.refused_by.escalated_findings.len();
            if waiting > 0 {
                s.push_str(&format!(
                    "; {} waiting on the user",
                    plural(waiting, "escalated item", "escalated items")
                ));
            }
            s.push(')');
            s
        }
    }
}

/// A refusal of `new`, `link` or `rename-id`, like a finding line; without a location when the
/// problem is in an argument.
pub fn refusal_line(r: &Refusal) -> String {
    let mut s = match (&r.path, r.line) {
        (Some(p), Some(l)) => format!("{}:{l}: ", esc(p.as_str())),
        _ => String::new(),
    };
    s.push_str(&format!("{}: {}", r.rule.as_str(), esc(&r.message)));
    if !r.value.is_empty() {
        s.push_str(&format!(" [{}]", esc(&r.value)));
    }
    s.push_str(&format!(" — fix: {}", esc(&r.fix)));
    if let Some(sug) = &r.suggestion {
        s.push_str(&format!(" (did you mean `{}`?)", esc(sug)));
    }
    s
}

/// `ack` text output: one line per added or pruned entry, the refusal, and a summary line.
pub fn ack_lines(r: &plumb_core::acks::AckResult) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(x) = &r.refused {
        lines.push(format!(
            "plumb ack: refused ({}): {}",
            x.code,
            esc(&x.message)
        ));
        return lines;
    }
    // A passed-on entry also names its origin and the origin's fingerprint (002 FR-022).
    let origin = |a: &plumb_core::acks::Ack| match (&a.origin, &a.origin_fp) {
        (Some(o), Some(ofp)) => format!(" (passed on from {o} at {ofp})"),
        _ => String::new(),
    };
    for a in &r.added {
        lines.push(format!(
            "acknowledged: {} on {} at {}{} — {}",
            a.dependent,
            a.dependency,
            a.fp,
            origin(a),
            esc(&a.reason)
        ));
    }
    for e in &r.removed_escalations {
        lines.push(format!("escalation removed: {}", escalation_line(e)));
    }
    for a in &r.pruned {
        lines.push(format!(
            "pruned: {} on {} at {}{} — {}",
            a.dependent,
            a.dependency,
            a.fp,
            origin(a),
            esc(&a.reason)
        ));
    }
    lines.push(format!(
        "plumb ack: {} added, {} pruned{}",
        r.added.len(),
        r.pruned.len(),
        if r.normalized {
            ", plumb.acks normalized"
        } else {
            ""
        }
    ));
    lines
}

/// One escalation as a line: `<dependent> on <dependency> at <fp>[ (origin <o> at <fp>)]` or
/// `finding <path> <rule> [<value>]`, then ` — question: <q>`.
pub fn escalation_line(e: &plumb_core::escalations::Escalation) -> String {
    use plumb_core::escalations::Escalation;
    match e {
        Escalation::Pair(p) => {
            let mut s = format!("{} on {} at {}", p.dependent, p.dependency, p.fp);
            if let (Some(o), Some(ofp)) = (&p.origin, &p.origin_fp) {
                s.push_str(&format!(" (origin {o} at {ofp})"));
            }
            format!("{s} — question: {}", esc(&p.question))
        }
        Escalation::Finding(f) => format!(
            "finding {} {} [{}] — question: {}",
            esc(f.finding.path.as_str()),
            esc(&f.finding.rule),
            esc(&f.finding.value),
            esc(&f.question)
        ),
    }
}

/// `escalate` text output: one line per added or pruned entry, the refusal, and a summary line.
pub fn escalate_lines(r: &plumb_core::edit::escalate::EscalateResult) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(x) = &r.refused {
        lines.push(format!(
            "plumb escalate: refused ({}): {}",
            x.code,
            esc(&x.message)
        ));
        return lines;
    }
    for e in &r.added {
        lines.push(format!("escalated: {}", escalation_line(e)));
    }
    for e in &r.pruned {
        lines.push(format!("pruned: {}", escalation_line(e)));
    }
    lines.push(format!(
        "plumb escalate: {} added, {} pruned{}",
        r.added.len(),
        r.pruned.len(),
        if r.normalized {
            ", plumb.escalations normalized"
        } else {
            ""
        }
    ));
    lines
}

/// The last line of `plumb check` (002 FR-034): the outcome in plain words (`None`: input
/// errors, no outcome).
pub fn check_summary(c: Option<&plumb_core::completion::Completion>) -> String {
    use plumb_core::completion::Outcome;
    let Some(c) = c else {
        return "plumb check: could not check completion (input errors above); fix them and run plumb check again".into();
    };
    let waiting = c.escalated_pairs.len() + c.escalated_findings.len();
    match c.outcome {
        Outcome::Complete => "plumb check: complete — nothing is open".into(),
        Outcome::WaitingOnUser => format!(
            "plumb check: waiting on the user — {} the user must decide, nothing else is open",
            plural(waiting, "escalated item", "escalated items")
        ),
        Outcome::Blocked => {
            let mut s = format!(
                "plumb check: blocked — {}, {} in files changed since the last lock",
                plural(
                    c.unresolved.len(),
                    "unresolved dependent",
                    "unresolved dependents"
                ),
                plural(
                    c.findings.len(),
                    "validation finding",
                    "validation findings"
                )
            );
            if waiting > 0 {
                s.push_str(&format!(
                    "; {} waiting on the user",
                    plural(waiting, "escalated item", "escalated items")
                ));
            }
            s
        }
    }
}

/// `plumb status` text (002 FR-035): the overview lines, then (after any error lines, printed
/// by the command) the next-step lines. Short and in plain words: addresses, questions,
/// caveats, counts, the next step and the commands that show details; never section texts.
pub fn status_lines(r: &plumb_core::status::StatusReport) -> (Vec<String>, Vec<String>) {
    use plumb_core::escalations::Escalation;
    let mut lines = Vec::new();
    let has_lock = r.baseline.is_some();
    if has_lock {
        lines.push("Last lock: plumb.lock (everything below is compared with it).".to_string());
        if r.changed.is_empty() {
            lines.push("Changed since the last lock: nothing.".into());
        } else {
            lines.push(format!(
                "Changed since the last lock ({}):",
                r.changed.len()
            ));
            for c in &r.changed {
                let deleted = if c.deleted { " (deleted)" } else { "" };
                lines.push(format!("  {}{deleted}", c.address));
            }
        }
    } else {
        lines.push(
            "No lock yet: there is no plumb.lock, so there is nothing to compare changes with."
                .into(),
        );
    }
    if r.review.is_empty() {
        lines.push("Needs review: nothing.".into());
    } else {
        lines.push(format!(
            "Needs review ({}), because something they depend on changed:",
            r.review.len()
        ));
        for e in &r.review {
            let why = match &e.passed_on {
                Some(p) => format!(
                    "; passed on: {} was acknowledged after {} changed",
                    p.reviewed, p.origin
                ),
                None if e.current_fp == plumb_core::stale::DELETED => ", which was deleted".into(),
                None => ", which changed".into(),
            };
            lines.push(format!(
                "  {} depends on {}{why}",
                e.dependent, e.dependency
            ));
        }
    }
    let waiting = r.escalated_pairs.len() + r.escalated_findings.len();
    if waiting == 0 {
        lines.push("Waiting on the user: nothing.".into());
    } else {
        lines.push(format!("Waiting on the user ({waiting}):"));
        for e in &r.escalated_pairs {
            lines.push(format!(
                "  {} depends on {}: {}",
                e.dependent,
                e.dependency,
                esc(e.question.as_deref().unwrap_or_default())
            ));
        }
        for f in &r.escalated_findings {
            lines.push(format!(
                "  {}:{} {} [{}]: {}",
                esc(f.path.as_str()),
                f.line,
                f.rule.as_str(),
                esc(&f.value),
                esc(f.escalation_question.as_deref().unwrap_or_default())
            ));
        }
    }
    if !r.caveats.is_empty() {
        lines.push(format!(
            "Caveats noted when acknowledging ({}), shown until plumb ack --prune removes them:",
            r.caveats.len()
        ));
        for a in &r.caveats {
            lines.push(format!(
                "  {} on {}: {}",
                a.dependent,
                a.dependency,
                esc(a.caveat.as_deref().unwrap_or_default())
            ));
        }
    }
    if !r.touched_findings.is_empty() {
        let place = if has_lock {
            " in files changed since the last lock"
        } else {
            ""
        };
        lines.push(format!(
            "Validation findings{place}: {}. List them: plumb validate",
            r.touched_findings.len()
        ));
    }
    if !r.inert_escalations.is_empty() {
        lines.push(format!(
            "Escalations that no longer apply ({}); remove them with plumb escalate --prune:",
            r.inert_escalations.len()
        ));
        for e in &r.inert_escalations {
            lines.push(match e {
                Escalation::Pair(p) => format!("  {} on {}", p.dependent, p.dependency),
                Escalation::Finding(f) => format!(
                    "  {} {} [{}]",
                    esc(f.finding.path.as_str()),
                    esc(&f.finding.rule),
                    esc(&f.finding.value)
                ),
            });
        }
    }
    if !r.review.is_empty() || !r.escalated_pairs.is_empty() {
        lines.push("Old and new text of what changed: plumb stale".into());
    }
    let mut next = vec![format!("Next step: {}", esc(&r.next_step.message))];
    if let Some(c) = &r.next_step.command {
        next.push(format!("Run: {c}"));
    }
    (lines, next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use plumb_core::model::RelPath;
    use plumb_core::validate::finding::{Issue, RuleCode};

    /// Every count agrees with its noun (review note 3).
    #[test]
    fn counts_agree_with_their_nouns() {
        use plumb_core::lockfile::{LockResult, RefusedBy};
        assert_eq!(plural(1, "file", "files"), "1 file");
        assert_eq!(plural(0, "file", "files"), "0 files");
        let one =
            Issue::new(RuleCode::RefSelf, 1, "x", "m", "f").at(&RelPath::new("a.md").unwrap());
        let v = |findings: Vec<_>, files| plumb_core::validate::Validation {
            result: plumb_core::validate::ValidateResult {
                findings,
                cycles: vec![],
                counts: Default::default(),
                files,
            },
            complete: true,
            errors: vec![],
        };
        assert_eq!(
            validate_summary(&v(vec![one.clone()], 1)),
            "plumb validate: 1 finding in 1 file"
        );
        assert_eq!(
            validate_summary(&v(vec![], 1)),
            "plumb validate: no findings in 1 file"
        );
        let refused = LockResult {
            refused_by: RefusedBy {
                findings: vec![one],
                unresolved: vec![],
                escalated: vec![],
                escalated_findings: vec![],
            },
            ..LockResult::default()
        };
        assert_eq!(
            lock_summary(&refused, false),
            "plumb lock: refused (0 unresolved stale dependents, 1 finding in touched files)"
        );
        let written = LockResult {
            written: true,
            untouched_findings: 1,
            ..LockResult::default()
        };
        assert_eq!(
            lock_summary(&written, false),
            "plumb lock: written (1 finding in untouched files listed, not blocking)"
        );
    }

    #[test]
    fn renders_finding_and_error() {
        let mut f = Issue::new(
            RuleCode::RefUnknownTarget,
            7,
            "rule-paymnet-terms",
            "unknown target",
            "fix the ID",
        )
        .at(&RelPath::new("p/a.md").unwrap());
        f.suggestion = Some("rule-payment-terms".into());
        assert_eq!(
            finding_line(&f),
            "p/a.md:7: ref.unknown-target: unknown target [rule-paymnet-terms] — fix: fix the ID (did you mean `rule-payment-terms`?)"
        );
        let e = OutputError {
            kind: "schema".into(),
            path: Some("plumb.toml".into()),
            line: None,
            key: Some("doc_types".into()),
            code: None,
            message: "m".into(),
            cwd: None,
            resolved: None,
        };
        assert_eq!(error_line(&e), "error (schema): plumb.toml: [doc_types] m");
    }

    #[test]
    fn control_characters_are_escaped() {
        let f = Issue::new(
            RuleCode::MarkerMalformed,
            2,
            "<!--\nplumb:x\t-->\r",
            "m\nn",
            "f",
        )
        .at(&RelPath::new("a.md").unwrap());
        let line = finding_line(&f);
        assert!(
            !line.contains('\n') && !line.contains('\r') && !line.contains('\t'),
            "{line}"
        );
        assert!(line.contains("[<!--\\nplumb:x\\t-->\\r]"), "{line}");
        assert_eq!(esc("a\u{7}b"), "a\\u{7}b");
    }

    #[test]
    fn related_locations_stay_on_the_same_line() {
        let p = RelPath::new("a.md").unwrap();
        let mut f = Issue::new(RuleCode::IdDuplicate, 2, "rule-a", "dup", "rename").at(&p);
        f.related = vec![
            plumb_core::model::Location {
                path: RelPath::new("b.md").unwrap(),
                line: 2,
            },
            plumb_core::model::Location {
                path: RelPath::new("c\td.md").unwrap(),
                line: 3,
            },
        ];
        let line = finding_line(&f);
        assert!(!line.contains('\n'), "{line}");
        assert!(line.ends_with("; see b.md:2, c\\td.md:3"), "{line}");
    }
}
