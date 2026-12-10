//! Text output: a rendering of the same result as JSON, one line per item. Never a source of
//! information the JSON lacks (Principle IV).

use plumb_core::edit::Refusal;
use plumb_core::graph::CycleComponent;
use plumb_core::impact::{Impact, ImpactEntry, ImpactResult, TargetError};
use plumb_core::lockfile::LockResult;
use plumb_core::output::{OutputError, RequirementEntry};
use plumb_core::requirements::{Requirements, RequirementsResult};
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
    if r.plumb_owned_files > 0 {
        s.push_str(&format!(
            " ({} with only plumb's block skipped)",
            plural(r.plumb_owned_files, "file", "files")
        ));
    }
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
    let mut s = format!(
        "{list} {} {} ({}) via {}",
        e.distance,
        e.address,
        e.class,
        via.join(", ")
    );
    s.push_str(&superseded_suffix(&e.superseded_by));
    s
}

/// 012 FR-053 (contracts/cli.md "Post-edit hook"): ` (superseded by <addresses>)` at the end of
/// a requirement or dependent line of a superseded item; empty otherwise.
pub fn superseded_suffix(by: &[plumb_core::model::Address]) -> String {
    if by.is_empty() {
        return String::new();
    }
    let names: Vec<&str> = by.iter().map(|a| a.as_str()).collect();
    format!(" (superseded by {})", names.join(", "))
}

/// 012 FR-053: the line naming the status of a superseded queried target of `impact` or
/// `requirements` (`target <target> (superseded by …)`); `None` when it is not superseded.
fn superseded_target_line(target: &str, by: &[plumb_core::model::Address]) -> Option<String> {
    (!by.is_empty()).then(|| format!("target {}{}", esc(target), superseded_suffix(by)))
}

/// The `impact` result, one line per item: the refusal, or the changed items, the direct,
/// transitive and soft entries (already sorted), and each traversed cycle component.
pub fn impact_lines(r: &ImpactResult) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(e) = &r.refused {
        lines.push(target_error_line(e));
        return lines;
    }
    // FR-037: without `--changed` the target and its containers are only queried.
    let label = if r.queried { "queried" } else { "changed" };
    for c in &r.changed {
        lines.push(format!("{label} {c}"));
    }
    lines.extend(superseded_target_line(&r.target, &r.superseded_by));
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
        lines.push(cycle_line(c));
    }
    // 003 FR-011: advisory, after the dependents.
    for m in &r.mentions {
        lines.extend(mention_lines(Some(IMPACT_MENTION), m));
    }
    lines.extend(notlinks_problem_lines(&r.notlinks_problems));
    lines
}

/// 006 FR-025: one line per problem of `plumb.notlinks`.
pub fn notlinks_problem_lines(p: &[plumb_core::notlinks::NotlinksProblem]) -> Vec<String> {
    p.iter()
        .map(|p| format!("plumb.notlinks: {}: {}", p.code, esc(&p.message)))
        .collect()
}

/// 003 FR-026 (contracts/guide.md "Output wording"): the last line of `impact`,
/// `requirements` and `coverage` text, appended to their MCP guidance, and the last line of
/// the post-edit dependents block.
pub const DECLARED_ONLY: &str =
    "Covers declared references only; text that names an item without a reference: plumb mentions.";
/// 003 FR-026: the last line of `stale` text, appended to its MCP guidance.
pub const DECLARED_HARD_ONLY: &str =
    "Covers declared hard references only; soft references never make anything stale.";

/// 003 contracts/cli.md: the label of impact's mention entries (unlinked mentions of the
/// queried items and of every listed dependent).
pub const IMPACT_MENTION: &str = "named without a declared reference:";
/// 003 contracts/cli.md: the label of requirements' mention entries (unlinked mentions in the
/// queried items' own text).
pub const REQUIREMENTS_MENTION: &str = "mention in this text without a declared reference:";

/// One mention as an entry block (contracts/cli.md `mentions` text output), optionally
/// prefixed by `label`: `<path>:<line>:<column>  <source> names <target> (<kind>), no declared
/// reference`, then the two resolutions on continuation lines; a linked or marked mention is
/// one line ending in its status.
pub fn mention_lines(label: Option<&str>, m: &plumb_core::mentions::Mention) -> Vec<String> {
    use plumb_core::mentions::MentionStatus;
    let status = match m.status {
        MentionStatus::Unlinked => "no declared reference",
        other => other.as_str(),
    };
    let mut first = format!(
        "{}:{}:{}  {} names {} ({}), {status}",
        esc(m.path.as_str()),
        m.line,
        m.column,
        m.source,
        m.target,
        m.kind.as_str()
    );
    if let Some(l) = label {
        first = format!("{l} {first}");
    }
    // 012 FR-045 (contracts/cli.md): from `generated`.
    if m.generated {
        first.push_str(
            " (generated file: record it as not a link or declare the reference in its source)",
        );
    }
    let mut lines = vec![first];
    lines.extend(other_candidate_lines(m));
    if m.status == MentionStatus::Unlinked {
        // 012 FR-045: a mention in a generated file has neither (plumb never writes there).
        if let Some(link) = &m.link_command {
            lines.push(format!("  link:  {}", esc(link)));
        }
        if let Some(marker) = &m.marker {
            lines.push(format!("  or mark as a plain mention:  {marker}"));
        }
        lines.push(format!(
            "  or record as not a link:  {}",
            esc(&m.notlink_command)
        ));
    }
    lines
}

/// 012 FR-030 (contracts/cli.md "`plumb mentions`"): one line per other candidate of a path
/// mention, built from its `other_candidates` members: `  another reading names <path>
/// (<address>); if that file is meant: <!-- plumb:mention <address> -->`. None for a mention in
/// a generated file (012 FR-045: the marker would be the finding `generated.marker`).
pub fn other_candidate_lines(m: &plumb_core::mentions::Mention) -> Vec<String> {
    if m.generated {
        return Vec::new();
    }
    m.other_candidates
        .iter()
        .map(|c| {
            format!(
                "  another reading names {} ({}); if that file is meant: <!-- plumb:mention {} -->",
                esc(c.path.as_str()),
                c.address,
                c.address
            )
        })
        .collect()
}

/// 012 FR-033 (contracts/cli.md "`plumb mentions`"): a `not-a-candidate` marker, built from its
/// `UnusedMarker` members: the marker, where it is, and each path of its block with its
/// candidates' paths (`no file` for none), then how to name the meant file.
pub fn not_a_candidate_line(u: &plumb_core::mentions::UnusedMarker) -> String {
    let paths: Vec<String> = u
        .paths
        .iter()
        .map(|p| {
            let cands: Vec<String> = p.candidates.iter().map(|c| esc(c.as_str())).collect();
            format!(
                "`{}`: {}",
                esc(&p.text),
                if cands.is_empty() {
                    "no file".to_string()
                } else {
                    cands.join(", ")
                }
            )
        })
        .collect();
    format!(
        "Marker <!-- plumb:mention {} --> at {}:{} names no file its paths can name ({}); name one, or write the path from the corpus root (/…) or this file's directory (./…).",
        esc(&u.target),
        esc(u.path.as_str()),
        u.line,
        paths.join("; ")
    )
}

/// One ambiguous name of `plumb mentions` (text). 008 FR-031: the heading source's entry is
/// carried by sections; in a set mixing sections and documents each entry also names the items
/// of the other sources, through one source or several.
fn ambiguous_name_line(a: &plumb_core::mentions::AmbiguousName) -> String {
    let docs: Vec<&str> = a
        .documents
        .iter()
        .chain(&a.sections)
        .map(|d| d.as_str())
        .collect();
    let others: Vec<&str> = a.others.iter().map(|d| d.as_str()).collect();
    format!(
        "ambiguous name `{}` (field {}): carried by {}{}; never matched",
        esc(&a.name),
        esc(&a.field),
        docs.join(", "),
        if others.is_empty() {
            String::new()
        } else {
            format!(
                " and, through {}, by {}",
                if a.other_sources > 1 {
                    "other name sources"
                } else {
                    "another name source"
                },
                others.join(", ")
            )
        }
    )
}

/// `plumb mentions` (003 contracts/cli.md): every entry, then the unused markers and the
/// ambiguous names, one line each.
pub fn mentions_lines(r: &plumb_core::mentions::MentionsResult) -> Vec<String> {
    if let Some(e) = &r.refused {
        return vec![target_error_line(e)];
    }
    let mut lines: Vec<String> = r
        .entries
        .iter()
        .flat_map(|m| mention_lines(None, m))
        .collect();
    // 012 FR-033: a `not-a-candidate` marker gets its own line, in the list's place (one line
    // per element, so MCP's entry blocks stay aligned with `unused_markers`).
    for u in &r.unused_markers {
        if u.reason == plumb_core::mentions::UnusedReason::NotACandidate {
            lines.push(not_a_candidate_line(u));
            continue;
        }
        lines.push(format!(
            "unused mention marker {}:{}  {} ({} scope): {}",
            esc(u.path.as_str()),
            u.line,
            esc(&u.target),
            u.scope.as_str(),
            u.reason.as_str()
        ));
    }
    for a in &r.ambiguous_names {
        lines.push(ambiguous_name_line(a));
    }
    // 006 FR-034, FR-036: undefined citations, then keys defined in several registers in scope.
    for u in &r.undefined {
        lines.extend(undefined_lines(u));
    }
    for a in &r.ambiguous_keys {
        let defs: Vec<&str> = a.definitions.iter().map(|d| d.as_str()).collect();
        lines.push(format!(
            "ambiguous key `{}` (numbering {}): defined in {}; never matched",
            esc(&a.key),
            a.numbering,
            defs.join(", ")
        ));
    }
    // 008 FR-005: ambiguous paths (self ties), one line each.
    for a in &r.ambiguous_paths {
        lines.push(format!(
            "Ambiguous path {}:{}:{} {} ({}): {}",
            esc(a.path.as_str()),
            a.line,
            a.column,
            esc(&a.text),
            a.source,
            ambiguous_path_candidates(a)
        ));
    }
    // 008 FR-012: unresolved paths, one line each (a dismissed one, with `--all`, says so).
    // 011 FR-012: with `matches`, one more line follows.
    for u in &r.unresolved_paths {
        lines.push(unresolved_path_line(u));
        lines.extend(matches_line(&u.matches));
    }
    // 006 FR-023: records that dismiss nothing (`--all`).
    for u in &r.unused_notlinks {
        lines.push(format!(
            "unused not-a-link record plumb.notlinks:{}  {} names {} ({}); remove with plumb notlink --prune",
            u.line,
            u.from,
            esc(&u.to),
            esc(&serde_json::to_string(&u.text).expect("strings serialize"))
        ));
    }
    lines.extend(notlinks_problem_lines(&r.notlinks_problems));
    lines
}

/// 008 contracts/cli.md: `Unresolved path <path>:<line>:<column> <text> (<source>)[; closest:
/// <hint>]`, a dismissed one ending in `, not a link` (011: its `matches` are [`matches_line`]).
pub fn unresolved_path_line(u: &plumb_core::mentions::UnresolvedPath) -> String {
    let mut line = format!(
        "Unresolved path {}:{}:{} {} ({})",
        esc(u.path.as_str()),
        u.line,
        u.column,
        esc(&u.text),
        u.source
    );
    if let Some(h) = &u.hint {
        line.push_str("; closest: ");
        line.push_str(&esc(h));
    }
    if u.status == plumb_core::mentions::CitationStatus::Dismissed {
        line.push_str(", not a link");
    }
    line
}

/// 011 contracts/cli.md: `  matches: <path>, <path>[, <path>]`, the `matches` of an unresolved
/// path (FR-010); none when it has none.
pub fn matches_line(matches: &[String]) -> Option<String> {
    (!matches.is_empty()).then(|| {
        format!(
            "  matches: {}",
            matches
                .iter()
                .map(|m| esc(m))
                .collect::<Vec<_>>()
                .join(", ")
        )
    })
}

/// 008 contracts/cli.md: the candidate paths of an ambiguous path, comma-separated.
pub fn ambiguous_path_candidates(a: &plumb_core::mentions::AmbiguousPath) -> String {
    a.candidates
        .iter()
        .map(|c| esc(c.path.as_str()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// One undefined citation (006 FR-034): `<path>:<line>:<column>  <source> cites <key>
/// (numbering <n>), not defined[; nearest defined: <keys>]`, then for an open citation of an
/// advisory numbering the not-a-link command; a dismissed one ends in `, not a link`.
pub fn undefined_lines(u: &plumb_core::mentions::UndefinedCitation) -> Vec<String> {
    use plumb_core::mentions::CitationStatus;
    let mut first = format!(
        "{}:{}:{}  {} cites {} (numbering {}), not defined",
        esc(u.path.as_str()),
        u.line,
        u.column,
        u.source,
        esc(&u.text),
        u.numbering
    );
    if !u.hint.is_empty() {
        let hint: Vec<String> = u.hint.iter().map(|h| esc(h)).collect();
        first.push_str(&format!("; nearest defined: {}", hint.join(", ")));
    }
    if u.status == CitationStatus::Dismissed {
        first.push_str(", not a link");
        return vec![first];
    }
    let mut lines = vec![first];
    match &u.notlink_command {
        Some(c) => lines.push(format!(
            "  define the key, correct the citation, or record it as intentional:  {}",
            esc(c)
        )),
        None => lines.push(
            "  define the key in a register or correct the citation (a validation finding)".into(),
        ),
    }
    lines
}

/// The closing lines of `plumb mentions`: the 002 warning when declarations are missing from
/// the graph, then the counts and the advisory sentence.
/// `strict_paths`: the schema sets `[mentions] unresolved_paths = "finding"` (008 FR-014), so
/// unresolved and ambiguous paths are validation errors and the advisory sentence names them as
/// the exception.
pub fn mentions_summary(m: &plumb_core::mentions::MentionsRun, strict_paths: bool) -> Vec<String> {
    let r = &m.result;
    if r.refused.is_some() {
        return vec![format!(
            "plumb mentions: target `{}` refused",
            esc(&r
                .refused
                .as_ref()
                .map(|e| e.value.clone())
                .unwrap_or_default())
        )];
    }
    let mut lines = Vec::new();
    if r.graph_findings > 0 {
        lines.push(format!(
            "plumb mentions: {} missing from the graph, so mentions of them may be missing: run `plumb validate`",
            plural(
                r.graph_findings,
                "declared document, section or reference is",
                "declared documents, sections or references are"
            )
        ));
    }
    // 006: dismissed mentions are counted only when there are any (the 003 line otherwise).
    let dismissed = if r.counts.dismissed > 0 {
        format!(", {} not a link", r.counts.dismissed)
    } else {
        String::new()
    };
    let mut s = format!(
        "{} ({} linked, {} marked{dismissed}). Mentions are advisory: they never fail validate, check, lock or CI{}",
        plural(r.counts.unlinked, "unlinked mention", "unlinked mentions"),
        r.counts.linked,
        r.counts.marked,
        if strict_paths {
            ", except unresolved and ambiguous paths, which are validation errors under this schema (`unresolved_paths = \"finding\"`: `path.unresolved`, `path.ambiguous`)."
        } else {
            "."
        }
    );
    if !m.complete && r.graph_findings == 0 {
        s.push_str(" (incomplete: some input could not be processed)");
    }
    lines.push(s);
    // 006 FR-036: only when there are undefined citations (the 003 line otherwise).
    if r.counts.undefined + r.counts.undefined_dismissed > 0 {
        let dismissed = if r.counts.undefined_dismissed > 0 {
            format!(
                " ({} recorded as intentional)",
                r.counts.undefined_dismissed
            )
        } else {
            String::new()
        };
        lines.push(format!(
            "{}{dismissed}.",
            plural(
                r.counts.undefined,
                "citation of an undefined key",
                "citations of undefined keys"
            )
        ));
    }
    lines.extend(common_term_lines(r));
    lines.extend(common_name_lines(r));
    lines.extend(local_key_lines(r));
    lines
}

/// 012 FR-023 (contracts/cli.md "`plumb mentions`"): one line per local key, built from its
/// `LocalKey` members only, then the line saying how to cite a register there instead. Nothing
/// without local keys.
fn local_key_lines(r: &plumb_core::mentions::MentionsResult) -> Vec<String> {
    if r.local_keys.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = r
        .local_keys
        .iter()
        .map(|k| {
            let of: Vec<String> = k.numberings.iter().map(|n| esc(n)).collect();
            format!(
                "Local key `{}` in {}:{} ({}'s own label): {} of {}.",
                esc(&k.key),
                esc(k.path.as_str()),
                k.line,
                esc(&k.document),
                if k.occurrences == 1 {
                    "1 occurrence not read as a citation".to_string()
                } else {
                    format!("{} occurrences not read as citations", k.occurrences)
                },
                of.join(", ")
            )
        })
        .collect();
    lines.push(
        "To cite a register's key in such a document, bind the document in the numbering's `binds`."
            .to_string(),
    );
    lines
}

/// 012 FR-011 (contracts/cli.md "`plumb mentions`"): one line per common name, built from its
/// `CommonName` members only, then the line naming `[mentions]` and the setting
/// `quiet_names = [...]` (the entries in force, then every listed common name, each once).
/// Nothing without common names.
fn common_name_lines(r: &plumb_core::mentions::MentionsResult) -> Vec<String> {
    if r.common_names.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = r
        .common_names
        .iter()
        .map(|c| {
            format!(
                "Common name `{}` ({} of {}): open mentions in {} of {} documents ({}); too common to review one by one.",
                esc(&c.name),
                esc(&c.field),
                esc(c.names.as_str()),
                c.documents,
                c.scanned,
                plural(c.mentions, "mention", "mentions")
            )
        })
        .collect();
    lines.extend(quiet_setting_lines(
        &r.config.quiet_names,
        r.common_names.iter().map(|c| c.name.as_str()),
    ));
    lines
}

/// 011 FR-021 (contracts/cli.md "`plumb mentions`: common terms"): one line per common term,
/// built from its `CommonTerm` members only, then the line naming `[mentions]` and the setting
/// `quiet_terms = [...]` as valid TOML: the existing entries (as written, in their order), then
/// every listed common term. Nothing without common terms.
fn common_term_lines(r: &plumb_core::mentions::MentionsResult) -> Vec<String> {
    if r.common_terms.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = r
        .common_terms
        .iter()
        .map(|c| {
            format!(
                "Common term `{}` (defined in {}): open mentions in {} of {} documents ({}); too common to review one by one.",
                esc(&c.term),
                esc(&c.defined_in),
                c.documents,
                c.scanned,
                plural(c.mentions, "mention", "mentions")
            )
        })
        .collect();
    lines.push("To stop reporting their mentions, set in plumb.toml under [mentions]:".to_string());
    let entries: Vec<String> = r
        .config
        .quiet_terms
        .iter()
        .chain(r.common_terms.iter().map(|c| &c.term))
        .map(|t| toml_basic_string(t))
        .collect();
    lines.push(format!("quiet_terms = [{}]", entries.join(", ")));
    lines
}

/// `s` as a TOML basic string: `"` and `\` escaped, every control character (tab included) as
/// `\uXXXX`.
fn toml_basic_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `error: <rule>: <message> [<value>] — fix: <fix>` for a refused target.
pub(crate) fn target_error_line(e: &TargetError) -> String {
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
    s
}

/// `cycle <n> (<members>): <example chain>[ (allowed)]`.
fn cycle_line(c: &CycleComponent) -> String {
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
    format!(
        "cycle {} ({}): {chain}{}",
        members.len(),
        members.join(", "),
        if c.allowed { " (allowed)" } else { "" }
    )
}

/// `<list> <distance> ` followed by [`requirement_body`].
pub fn requirement_line(list: &str, e: &RequirementEntry) -> String {
    format!("{list} {} {}", e.distance, requirement_body(e))
}

/// `<address> (<class>) via <path>:<line> (<from> <type>), …` and, for a direct entry,
/// ` — text: <text>` (escaped onto the line).
pub fn requirement_body(e: &RequirementEntry) -> String {
    let via: Vec<String> = e
        .via
        .iter()
        .map(|v| {
            format!(
                "{}:{} ({} {})",
                esc(v.path.as_str()),
                v.line,
                v.from,
                esc(&v.ref_type)
            )
        })
        .collect();
    let mut s = format!(
        "{} ({}) via {}",
        e.address,
        e.class.as_str(),
        via.join(", ")
    );
    if let Some(t) = &e.text {
        s.push_str(&format!(" — text: {}", esc(t)));
    }
    s.push_str(&superseded_suffix(&e.superseded_by));
    s
}

/// The `requirements` result, one line per item: the refusal, or the items, the direct,
/// transitive and soft entries (already sorted), and each reached cycle component.
pub fn requirements_lines(r: &RequirementsResult) -> Vec<String> {
    if let Some(e) = &r.refused {
        return vec![target_error_line(e)];
    }
    let mut lines: Vec<String> = r.items.iter().map(|a| format!("item {a}")).collect();
    lines.extend(superseded_target_line(&r.target, &r.superseded_by));
    lines.extend(r.direct.iter().map(|e| requirement_line("direct", e)));
    lines.extend(
        r.transitive
            .iter()
            .map(|e| requirement_line("transitive", e)),
    );
    lines.extend(r.soft.iter().map(|e| requirement_line("soft", e)));
    lines.extend(r.cycles.iter().map(cycle_line));
    // 003 FR-011: advisory, after the requirements.
    for m in &r.mentions {
        lines.extend(mention_lines(Some(REQUIREMENTS_MENTION), m));
    }
    lines.extend(notlinks_problem_lines(&r.notlinks_problems));
    lines
}

/// The last line of `requirements` text output.
pub fn requirements_summary(q: &Requirements) -> String {
    let r = &q.result;
    let mut s = if r.refused.is_some() {
        format!("plumb requirements: target `{}` refused", esc(&r.target))
    } else {
        format!(
            "plumb requirements: {}, {} of `{}`",
            plural(r.direct.len(), "direct requirement", "direct requirements"),
            plural(
                r.transitive.len(),
                "transitive requirement",
                "transitive requirements"
            ),
            esc(&r.target)
        )
    };
    if r.soft_requested && r.refused.is_none() {
        s.push_str(&format!(
            ", {}",
            plural(r.soft.len(), "soft target", "soft targets")
        ));
    }
    if !r.mentions.is_empty() {
        s.push_str(&format!(
            "; {} in this text (advisory)",
            plural(r.mentions.len(), "unlinked mention", "unlinked mentions")
        ));
    }
    if !q.complete {
        s.push_str(" (incomplete: some input could not be processed)");
    }
    s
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
        let direct = plural(r.direct.len(), "direct dependent", "direct dependents");
        let transitive = plural(
            r.transitive.len(),
            "transitive dependent",
            "transitive dependents",
        );
        if r.queried {
            // FR-037: what to review if the target changes, not what changed.
            format!(
                "plumb impact: review if `{}` changes: {direct}, {transitive}",
                esc(&r.target)
            )
        } else {
            format!(
                "plumb impact: {direct}, {transitive} of `{}`",
                esc(&r.target)
            )
        }
    };
    if r.soft_requested && r.refused.is_none() {
        s.push_str(&format!(
            ", {}",
            plural(r.soft.len(), "soft referrer", "soft referrers")
        ));
    }
    if !r.mentions.is_empty() {
        s.push_str(&format!(
            "; {} of these items (advisory)",
            plural(r.mentions.len(), "unlinked mention", "unlinked mentions")
        ));
    }
    // FR-038: only declarations missing from the graph can hide dependents.
    if r.graph_findings > 0 {
        s.push_str(&format!(
            "; {} missing from the graph, so dependents may be missing: run `plumb validate`",
            plural(
                r.graph_findings,
                "declared document, section or reference is",
                "declared documents, sections or references are"
            )
        ));
    }
    if !i.complete {
        s.push_str(" (incomplete: some input could not be processed)");
    }
    s
}

/// ` — caveat: <text>` for an acknowledgement's caveat (002 FR-039), else nothing.
fn caveat_suffix(caveat: Option<&str>) -> String {
    caveat.map_or_else(String::new, |c| format!(" — caveat: {}", esc(c)))
}

/// `<status>: <dependent> depends on <dependency> (<why>)`, see [`stale_why`], plus
/// ` — question: <q>` for an escalated pair (002 FR-008) and ` — caveat: <c>` for an
/// acknowledged pair (002 FR-039).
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
    s.push_str(&caveat_suffix(e.caveat.as_deref()));
    s
}

/// The reason code of an unavailable old text, as in the JSON (`no-snapshot`, …).
pub fn unavailable_code(u: plumb_core::output::Unavailable) -> &'static str {
    use plumb_core::output::Unavailable::*;
    match u {
        NoSnapshot => "no-snapshot",
        NoEntry => "no-entry",
        FingerprintMismatch => "fingerprint-mismatch",
        Malformed => "malformed",
    }
}

/// The old → new comparison of a stale entry's changed address (002 FR-016, research R6), one
/// line per item, unindented: the line diff (`@@ -a,b +c,d @@` hunks with two lines of context,
/// `-` removed, `+` added, ` ` unchanged), or why the old text is unavailable. A deleted
/// address shows its old text as removed. Lines are escaped (control characters).
pub fn change_lines(c: &plumb_core::output::TextChange) -> Vec<String> {
    use plumb_core::output::{NewText, OldText};
    let new = match &c.new {
        NewText::Text { text } => Some(text.as_str()),
        NewText::Deleted { .. } => None,
    };
    match &c.old {
        OldText::Unavailable { unavailable, fix } => vec![format!(
            "old text of {} unavailable ({}) — fix: {}; the new text is in `plumb stale --format json`",
            c.address,
            unavailable_code(*unavailable),
            esc(fix)
        )],
        OldText::Text { text } => {
            let diff = plumb_core::textdiff::unified(text, new.unwrap_or(""));
            let mut lines = vec![match new {
                Some(_) if diff.is_empty() => {
                    format!("{}: old and new text are identical", c.address)
                }
                Some(_) => format!("{}: old → new text:", c.address),
                None => format!("{}: deleted; its old text:", c.address),
            }];
            lines.extend(diff.iter().map(|l| esc(l)));
            lines
        }
    }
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
        Some(c) => match r.snapshot_check {
            Some(s) if s != c || s != "match" => format!(
                "plumb lock --check: mismatch (plumb.lock: {c}, plumb.snapshot: {s}); run plumb lock"
            ),
            _ => format!("plumb lock --check: {c}"),
        },
        None if r.written => format!(
            "plumb lock: written ({} in untouched files listed, not blocking)",
            plural(r.untouched_findings, "finding", "findings")
        ),
        None if errors => "plumb lock: not written (input errors above)".to_string(),
        None => {
            // The counts and words of `stale` ("n unresolved, m escalated"): an escalated pair
            // is never counted as unresolved.
            let mut s = format!(
                "plumb lock: refused ({} unresolved, {} escalated, {} in touched files",
                r.refused_by.unresolved.len(),
                r.refused_by.escalated.len(),
                plural(r.refused_by.findings.len(), "finding", "findings")
            );
            if !r.refused_by.escalated_findings.is_empty() {
                s.push_str(&format!(
                    ", {}",
                    plural(
                        r.refused_by.escalated_findings.len(),
                        "escalated finding",
                        "escalated findings"
                    )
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

/// 010 `anchor` text output (contracts/cli.md): `anchored <address> (<path>:<line>)`,
/// `already anchored: <address>`, or `refused: <rule> <path>:<line> "<value>"` followed by the
/// candidate commands (`anchor.ambiguous-heading`) or the hint, each indented by two spaces.
/// 012: then the mention changes (FR-006) and the title line (FR-013); when the title is common,
/// the two setting lines of `plumb mentions`, from `title_name.quiet_names`.
pub fn anchor_lines(r: &plumb_core::edit::anchor::AnchorResult) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(x) = &r.refused {
        let mut head = format!("refused: {}", x.rule);
        match (&x.path, x.line) {
            (Some(p), Some(l)) => head.push_str(&format!(" {}:{l}", esc(p.as_str()))),
            (Some(p), None) => head.push_str(&format!(" {}", esc(p.as_str()))),
            _ => {}
        }
        head.push_str(&format!(" \"{}\"", esc(&x.value)));
        lines.push(head);
        if x.candidates.is_empty() {
            lines.push(format!("  {}", esc(&x.hint)));
        }
        for c in &x.candidates {
            lines.push(format!("  {}", esc(&c.command)));
        }
        return lines;
    }
    let Some(address) = &r.address else {
        return lines;
    };
    let at = match (&r.path, r.line) {
        (Some(p), Some(l)) => format!(" ({}:{l})", esc(p.as_str())),
        _ => String::new(),
    };
    if r.created {
        lines.push(format!("anchored {}{at}", esc(address)));
    } else if r.dry_run && !r.already_anchored {
        lines.push(format!("would anchor {}{at}", esc(address)));
    } else {
        lines.push(format!("already anchored: {}", esc(address)));
    }
    if let Some(c) = &r.mention_changes {
        lines.extend(mention_change_lines(c));
    }
    if let Some(t) = &r.title_name {
        lines.extend(title_name_lines(t, address));
    }
    lines
}

/// 012 FR-013 (contracts/cli.md `anchor`): the title line, built from `TitleName` only; when
/// `common`, the line naming `[mentions]` and the setting `quiet_names = [...]` from
/// `TitleName.quiet_names` (the entries in force, then the title), as `plumb mentions` prints
/// them.
fn title_name_lines(t: &plumb_core::edit::anchor::TitleName, address: &str) -> Vec<String> {
    if !t.carries_name {
        return vec![format!(
            "Title `{}` is no name: {} have it.",
            esc(&t.title),
            plural(t.headings, "heading", "headings")
        )];
    }
    let mut lines = vec![format!(
        "Title `{}` is a name of {} ({}): open mentions in {} of {} documents.",
        esc(&t.title),
        esc(address),
        plural(t.headings, "heading", "headings"),
        t.documents.unwrap_or(0),
        t.scanned.unwrap_or(0)
    )];
    if t.common == Some(true) {
        lines.extend(quiet_setting_lines(&t.quiet_names, []));
    }
    lines
}

/// The two lines of the `quiet_names` setting (012 FR-011, FR-013): the line naming
/// `[mentions]`, then `quiet_names = [...]` as valid TOML: the entries in force (as written, in
/// their order), then `names` not yet listed, each once.
fn quiet_setting_lines<'n>(
    quiet: &[String],
    names: impl IntoIterator<Item = &'n str>,
) -> Vec<String> {
    let mut entries: Vec<&str> = quiet.iter().map(String::as_str).collect();
    for n in names {
        if !entries.contains(&n) {
            entries.push(n);
        }
    }
    let entries: Vec<String> = entries.into_iter().map(toml_basic_string).collect();
    vec![
        "To stop reporting their mentions, set in plumb.toml under [mentions]:".to_string(),
        format!("quiet_names = [{}]", entries.join(", ")),
    ]
}

/// 012 FR-006 (contracts/cli.md `anchor`): the count line, one `added:` line per (list,
/// mentioned item, kind, status) group of added occurrences and one per added element of
/// another list, one `removed:` line per removed element, one `changed:` line per changed pair
/// that is not a move.
pub fn mention_change_lines(c: &plumb_core::mention_changes::MentionChanges) -> Vec<String> {
    use plumb_core::mention_changes::{MentionElement, is_move};
    let n = &c.counts;
    let mut head = format!(
        "Mention changes: {} added",
        n.added.unlinked + n.added.linked + n.added.marked + n.added.dismissed + n.added.other
    );
    let by_status: Vec<String> = [
        (n.added.unlinked, "unlinked"),
        (n.added.linked, "linked"),
        (n.added.marked, "marked"),
        (n.added.dismissed, "dismissed"),
        (n.added.other, "other"),
    ]
    .iter()
    .filter(|(k, _)| *k > 0)
    .map(|(k, s)| format!("{k} {s}"))
    .collect();
    if !by_status.is_empty() {
        head.push_str(&format!(" ({})", by_status.join(", ")));
    }
    head.push_str(&format!(", {} removed, {} changed", n.removed, n.changed));
    if n.moved > 0 {
        head.push_str(&format!(" ({} moved: decisions kept)", n.moved));
    }
    let mut lines = vec![head];
    // Added occurrences by (mentioned item, kind, status), in the order of their first element.
    // (mentioned item, kind, status), the count, the documents.
    type Group = ((String, &'static str, &'static str), usize, Vec<String>);
    let mut groups: Vec<Group> = Vec::new();
    let mut others = Vec::new();
    for e in &c.added {
        match &e.element {
            MentionElement::Mention(m) => {
                let k = (
                    m.target.as_str().to_string(),
                    m.kind.as_str(),
                    m.status.as_str(),
                );
                let path = m.path.as_str().to_string();
                match groups.iter_mut().find(|g| g.0 == k) {
                    Some(g) => {
                        g.1 += 1;
                        if !g.2.contains(&path) {
                            g.2.push(path);
                        }
                    }
                    None => groups.push((k, 1, vec![path])),
                }
            }
            other => others.push(format!("  added: {}", element_text(other))),
        }
    }
    for ((target, kind, status), count, docs) in groups {
        lines.push(format!(
            "  added: {} of {} in {}",
            plural(
                count,
                &format!("{status} {kind} mention"),
                &format!("{status} {kind} mentions")
            ),
            esc(&target),
            plural(docs.len(), "document", "documents")
        ));
    }
    lines.extend(others);
    for e in &c.removed {
        lines.push(format!("  removed: {}", element_text(&e.element)));
    }
    for p in &c.changed {
        if is_move(&p.before, &p.after) {
            continue;
        }
        lines.push(format!("  changed: {}", changed_text(&p.before, &p.after)));
    }
    lines
}

/// One element of the mention report on one line.
fn element_text(e: &plumb_core::mention_changes::MentionElement) -> String {
    use plumb_core::mention_changes::MentionElement as E;
    let at =
        |p: &plumb_core::model::RelPath, l: u32, c: u32| format!("{}:{l}:{c}", esc(p.as_str()));
    match e {
        E::Mention(m) => format!(
            "{} {} ({} {} mention of {})",
            at(&m.path, m.line, m.column),
            esc(&m.text),
            m.status.as_str(),
            m.kind.as_str(),
            esc(m.target.as_str())
        ),
        E::Undefined(u) => format!(
            "{} {} (undefined key of {})",
            at(&u.path, u.line, u.column),
            esc(&u.text),
            esc(&u.numbering)
        ),
        E::UnresolvedPath(u) => format!(
            "{} {} (unresolved path)",
            at(&u.path, u.line, u.column),
            esc(&u.text)
        ),
        E::AmbiguousPath(a) => format!(
            "{} {} (ambiguous path)",
            at(&a.path, a.line, a.column),
            esc(&a.text)
        ),
        E::AmbiguousKey(k) => format!("ambiguous key {} ({})", esc(&k.key), esc(&k.numbering)),
        E::AmbiguousName(n) => format!("ambiguous name {} ({})", esc(&n.name), esc(&n.field)),
        E::UnusedMarker(u) => format!(
            "{}:{} unused marker {} ({})",
            esc(u.path.as_str()),
            u.line,
            esc(&u.target),
            u.reason.as_str()
        ),
        E::UnusedNotlink(u) => format!(
            "unused record {} {} {}",
            esc(&u.from),
            esc(&u.to),
            serde_json::to_string(&u.text).expect("strings serialize")
        ),
        E::LocalKey(k) => format!(
            "{}:{} local key {} ({})",
            esc(k.path.as_str()),
            k.line,
            esc(&k.key),
            plural(k.occurrences, "occurrence", "occurrences")
        ),
    }
}

/// A changed pair that is not a move: its place and text, then each differing member as
/// `before → after` (the mentioned item and the status unlabelled, every other member by its
/// name; the commands and the marker built from the items left out).
fn changed_text(
    before: &plumb_core::mention_changes::MentionElement,
    after: &plumb_core::mention_changes::MentionElement,
) -> String {
    use plumb_core::mention_changes::{MentionElement as E, differing_members};
    let place = match after {
        E::Mention(m) => format!(
            "{}:{}:{} {}",
            esc(m.path.as_str()),
            m.line,
            m.column,
            esc(&m.text)
        ),
        E::Undefined(u) => format!(
            "{}:{}:{} {}",
            esc(u.path.as_str()),
            u.line,
            u.column,
            esc(&u.text)
        ),
        E::UnresolvedPath(u) => {
            format!(
                "{}:{}:{} {}",
                esc(u.path.as_str()),
                u.line,
                u.column,
                esc(&u.text)
            )
        }
        E::AmbiguousPath(a) => {
            format!(
                "{}:{}:{} {}",
                esc(a.path.as_str()),
                a.line,
                a.column,
                esc(&a.text)
            )
        }
        E::UnusedMarker(u) => format!(
            "{}:{} marker {}",
            esc(u.path.as_str()),
            u.line,
            esc(&u.target)
        ),
        E::LocalKey(k) => format!("{} local key {}", esc(k.path.as_str()), esc(&k.key)),
        other => element_text(other),
    };
    let (b, a) = (before.to_value(), after.to_value());
    let mut members = differing_members(before, after);
    // The commands and the marker follow from the other members; named only when nothing
    // else differs (review 012-us1-1: never a bare place).
    let commands = members
        .iter()
        .any(|m| m == "link_command" || m == "notlink_command");
    let marker = members.iter().any(|m| m == "marker");
    members.retain(|m| !["link_command", "notlink_command", "marker"].contains(&m.as_str()));
    // The mentioned item and the status first, unlabelled.
    members.sort_by_key(|m| match m.as_str() {
        "target" => 0,
        "status" => 1,
        _ => 2,
    });
    let parts: Vec<String> = members
        .iter()
        .map(|m| {
            let t = format!("{} → {}", value_text(&b[m]), value_text(&a[m]));
            if m == "target" || m == "status" {
                t
            } else {
                format!("{m} {t}")
            }
        })
        .collect();
    if parts.is_empty() {
        let what = match (commands, marker) {
            (true, true) => "commands and marker changed",
            (true, false) => "commands changed",
            (false, true) => "marker changed",
            (false, false) => "changed",
        };
        format!("{place} {what}")
    } else {
        format!("{place} {}", parts.join(", "))
    }
}

/// A member's value on one line: a string as it is, `none` for null, a list as `[a, b]`.
fn value_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => "none".to_string(),
        serde_json::Value::String(s) => esc(s),
        serde_json::Value::Array(items) => format!(
            "[{}]",
            items.iter().map(value_text).collect::<Vec<_>>().join(", ")
        ),
        serde_json::Value::Object(o) => match o.get("address").or_else(|| o.get("path")) {
            Some(x) => value_text(x),
            None => esc(&v.to_string()),
        },
        other => other.to_string(),
    }
}

/// `notlink` text output (as `ack`'s): one line per added or pruned record, the refusal, the
/// problems of `plumb.notlinks`, and a summary line.
pub fn notlink_lines(r: &plumb_core::notlinks::NotlinkResult) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(x) = &r.refused {
        lines.push(format!(
            "plumb notlink: refused ({}): {}",
            x.code,
            esc(&x.message)
        ));
        lines.extend(notlinks_problem_lines(&r.notlinks_problems));
        return lines;
    }
    let entry = |n: &plumb_core::notlinks::Notlink| {
        format!(
            "{} names {} ({}) — {}",
            n.from,
            esc(&n.to),
            esc(&serde_json::to_string(&n.text).expect("strings serialize")),
            esc(&n.reason)
        )
    };
    // 010 D2: a `related` record names a pair, not a mention.
    let related =
        |n: &plumb_core::notlinks::Notlink| format!("{} and {} — {}", n.from, n.to, esc(&n.reason));
    for n in &r.added {
        lines.push(if n.is_related() {
            format!("not related: {}", related(n))
        } else {
            format!("not a link: {}", entry(n))
        });
    }
    for n in &r.pruned {
        lines.push(if n.is_related() {
            format!("pruned: not related: {}", related(n))
        } else {
            format!("pruned: {}", entry(n))
        });
    }
    lines.extend(notlinks_problem_lines(&r.notlinks_problems));
    lines.push(format!(
        "plumb notlink: {} added, {} pruned{}",
        r.added.len(),
        r.pruned.len(),
        if r.normalized {
            ", plumb.notlinks normalized"
        } else {
            ""
        }
    ));
    lines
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
    let entry = |a: &plumb_core::acks::Ack| {
        format!(
            "{} on {} at {}{} — {}{}",
            a.dependent,
            a.dependency,
            a.fp,
            origin(a),
            esc(&a.reason),
            caveat_suffix(a.caveat.as_deref())
        )
    };
    for a in &r.added {
        lines.push(format!("acknowledged: {}", entry(a)));
    }
    for e in &r.removed_escalations {
        lines.push(format!("escalation removed: {}", escalation_line(e)));
    }
    for a in &r.pruned {
        lines.push(format!("pruned: {}", entry(a)));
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
pub fn check_summary(c: Option<&plumb_core::completion::Completion>, has_lock: bool) -> String {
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
            // Without a lock every file counts as changed (as in `plumb status`).
            let place = if has_lock {
                " in files changed since the last lock"
            } else {
                ""
            };
            let mut s = format!(
                "plumb check: blocked — {}, {}{place}",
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

/// How many changed addresses `plumb status` text lists; the rest are counted, with the command
/// that lists all of them.
pub const STATUS_CHANGED_SHOWN: usize = 20;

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
            for c in r.changed.iter().take(STATUS_CHANGED_SHOWN) {
                let deleted = if c.deleted { " (deleted)" } else { "" };
                lines.push(format!("  {}{deleted}", c.address));
            }
            if r.changed.len() > STATUS_CHANGED_SHOWN {
                lines.push(format!(
                    "  … and {} more: plumb status --format json",
                    r.changed.len() - STATUS_CHANGED_SHOWN
                ));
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
                "  {}:{}: {} (finding {} [{}])",
                esc(f.path.as_str()),
                f.line,
                esc(f.escalation_question.as_deref().unwrap_or_default()),
                f.rule.as_str(),
                esc(&f.value)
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
    // 003 FR-012.
    lines.push(format!(
        "Unlinked mentions: {} in touched files, {} in the corpus (plumb mentions --touched).",
        r.mentions.touched, r.mentions.corpus
    ));
    // 006 FR-036: its own advisory line, only when there are any; never a next step.
    let u = &r.mentions.undefined;
    if u.touched + u.corpus > 0 {
        lines.push(format!(
            "{} in touched files, {} in the corpus (advisory; plumb mentions --touched).",
            plural(
                u.touched,
                "citation of an undefined key",
                "citations of undefined keys"
            ),
            u.corpus
        ));
    }
    // 008 contracts/cli.md: its own advisory line, only when non-zero; never a next step.
    let (u, a) = (&r.mentions.unresolved_paths, &r.mentions.ambiguous_paths);
    if !u.is_zero() || !a.is_zero() {
        lines.push(format!(
            "Paths: {} unresolved and {} ambiguous in touched files, {} and {} in the corpus",
            u.touched, a.touched, u.corpus, a.corpus
        ));
    }
    lines.extend(notlinks_problem_lines(&r.notlinks_problems));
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

/// `plumb plugin` text: the refusal, or one line per path with its state.
pub fn plugin_lines(r: &plumb_core::plugin::PluginResult) -> Vec<String> {
    if let Some(x) = &r.refused {
        return vec![format!(
            "plumb plugin: refused ({}): {} — fix: {}",
            x.code,
            esc(&x.message),
            esc(&x.fix)
        )];
    }
    r.paths
        .iter()
        .map(|p| {
            let what = match p.kind.as_str() {
                "keys" => " (plumb's keys)",
                "block" => " (plumb's block)",
                "lock" | "snapshot" => " (refreshed for plumb's first block)",
                _ => "",
            };
            format!("{} {}{what}", p.state, esc(&p.path))
        })
        .collect()
}

/// The last line of `plumb plugin`.
pub fn plugin_summary(r: &plumb_core::plugin::PluginResult, errors: bool) -> String {
    let count = |state: &str| r.paths.iter().filter(|p| p.state == state).count();
    if r.refused.is_some() {
        return "plumb plugin: refused, nothing written".into();
    }
    match r.check.as_deref() {
        Some("match") => format!("plumb plugin --check: match (layout {})", r.layout),
        Some(_) => format!(
            "plumb plugin --check: mismatch — {} out of date (layout {}); run plumb plugin to regenerate",
            plural(
                r.paths.iter().filter(|p| p.state != "match").count(),
                "path",
                "paths"
            ),
            r.layout
        ),
        None if errors && count("written") == 0 => {
            format!(
                "plumb plugin: nothing written (errors above; layout {})",
                r.layout
            )
        }
        None if errors => format!(
            "plumb plugin: {} written before the error above (layout {})",
            plural(count("written"), "path", "paths"),
            r.layout
        ),
        None => format!(
            "plumb plugin: {}, {} unchanged (layout {})",
            plural(count("written"), "path written", "paths written"),
            count("unchanged"),
            r.layout
        ),
    }
}

/// The `ref-profile` result (003 contracts/cli.md): the refusal, or per reference type a header
/// line, one line per (source type -> target type) pair with its examples below it, then the
/// suggested constraints as TOML blocks to copy.
pub fn ref_profile_lines(r: &plumb_core::profile::ProfileResult) -> Vec<String> {
    if let Some(e) = &r.refused {
        return vec![target_error_line(e)];
    }
    let mut lines = Vec::new();
    for t in &r.ref_types {
        lines.push(format!(
            "{} ({}): {}",
            t.ref_type,
            t.class.as_str(),
            plural(t.total, "reference", "references")
        ));
        for p in &t.pairs {
            let mut line = format!(
                "  {} -> {}  {}  ({}; per {} {}..{})",
                p.from_type,
                p.to_type,
                p.count,
                plural(p.sources, "document", "documents"),
                if p.from_type == plumb_core::profile::NONE_TYPE {
                    "untyped document"
                } else {
                    &p.from_type
                },
                p.per_document.min,
                p.per_document.max
            );
            if !p.constraints.is_empty() {
                let quoted: Vec<String> = p
                    .constraints
                    .iter()
                    .map(|c| format!("\"{}\"", esc(c)))
                    .collect();
                line.push_str(&format!("  constraints: {}", quoted.join(", ")));
            }
            lines.push(line);
            for e in &p.examples {
                lines.push(format!("    {}:{}  {} -> {}", e.path, e.line, e.from, e.to));
            }
        }
    }
    if r.suggestions.is_empty() {
        lines.push("Suggested constraints: none.".into());
    } else {
        lines.push(
            "Suggested constraints (copy into plumb.toml if they state your intent; never applied by plumb):"
                .into(),
        );
        for s in &r.suggestions {
            lines.extend(s.toml.lines().map(str::to_string));
        }
    }
    lines
}

/// The last line of `ref-profile` text output.
pub fn ref_profile_summary(p: &plumb_core::profile::Profile, ref_type: Option<&str>) -> String {
    let r = &p.result;
    let mut s = match (&r.refused, ref_type) {
        (Some(_), Some(t)) => format!("plumb ref-profile: reference type `{}` refused", esc(t)),
        _ => format!(
            "plumb ref-profile: {}, {}",
            plural(r.ref_types.len(), "reference type", "reference types"),
            plural(
                r.suggestions.len(),
                "suggested constraint",
                "suggested constraints"
            )
        ),
    };
    // Only declarations missing from the graph can hide references from the profile.
    if r.graph_findings > 0 {
        s.push_str(&format!(
            "; {} missing from the graph, so references may be missing from the profile: run `plumb validate`",
            plural(
                r.graph_findings,
                "declared document, section or reference is",
                "declared documents, sections or references are"
            )
        ));
    }
    if !p.complete {
        s.push_str(" (incomplete: some input could not be processed)");
    }
    s
}

/// The grouping phrase of `plumb view`'s second line (004 contracts/cli.md): `by folder`,
/// `by type` or `by <field>`, for the first key.
fn view_grouping_phrase(key: &str) -> String {
    match key {
        "dir" => "by folder".to_string(),
        other => format!("by {other}"),
    }
}

/// The text report of `plumb view` (004 contracts/cli.md "Text output"): the written file, the
/// counts, then (only when they apply) the grouping order, the hidden documents, the hidden
/// reference types, the `(no <key>)` groups, `--no-text`, the not-shown line, the findings and the
/// input errors.
/// On a refused or failed write the first line says so and the counts line is left out.
pub fn view_lines(
    r: &plumb_core::output::ViewReport,
    write_error: Option<&OutputError>,
    errors: &[OutputError],
) -> Vec<String> {
    let mut lines = Vec::new();
    match write_error {
        Some(e) => lines.push(format!("plumb view: nothing written: {}", esc(&e.message))),
        None => {
            lines.push(format!(
                "plumb view: wrote {} ({})",
                esc(&r.path),
                plural(r.bytes as usize, "byte", "bytes")
            ));
            lines.push(format!(
                "{}: {}, {}, {} {}",
                esc(&r.title),
                plural(r.documents as usize, "document", "documents"),
                plural(r.links as usize, "link", "links"),
                plural(r.groups as usize, "group", "groups"),
                view_grouping_phrase(r.grouping.first().map_or("dir", String::as_str)),
            ));
        }
    }
    // US5: the `[view]` lines, only when they apply, in the contract's order.
    if r.grouping.len() > 1 {
        let keys: Vec<String> = r
            .grouping
            .iter()
            .map(|k| match k.as_str() {
                "dir" => "folder".to_string(),
                other => esc(other),
            })
            .collect();
        lines.push(format!("grouped by {}", keys.join(", then ")));
    }
    if r.excluded.documents > 0 {
        let by: Vec<String> = r
            .excluded
            .by
            .iter()
            .map(|b| {
                let op = match b.op {
                    plumb_core::coverage::Op::Eq => "=",
                    plumb_core::coverage::Op::Ne => "!=",
                };
                format!("{} {op} {}: {}", esc(&b.field), esc(&b.value), b.documents)
            })
            .collect();
        lines.push(format!(
            "hidden: {} ({})",
            plural(r.excluded.documents as usize, "document", "documents"),
            by.join(", ")
        ));
    }
    if !r.hidden_ref_types.is_empty() {
        let types: Vec<String> = r.hidden_ref_types.iter().map(|t| esc(t)).collect();
        lines.push(format!("hidden reference types: {}", types.join(", ")));
    }
    for u in &r.ungrouped {
        lines.push(format!(
            "{}: {}",
            esc(&u.group),
            plural(u.documents as usize, "document", "documents")
        ));
    }
    // US7: the bodies were left out (`--no-text`).
    if !r.text {
        lines.push("text left out (--no-text)".to_string());
    }
    let n = r.not_shown;
    if n.documents + n.references > 0 {
        lines.push(format!(
            "not shown: {} and {} with validation findings (run `plumb validate`)",
            plural(n.documents as usize, "document", "documents"),
            plural(n.references as usize, "reference", "references"),
        ));
    }
    for f in &r.findings {
        lines.push(finding_line(f));
    }
    for e in errors {
        lines.push(error_line(e));
    }
    lines
}

/// 006 `plumb mentions --apply` (contracts/cli.md "Text output"): the refused lines, or the
/// written paths and the counts.
pub fn apply_lines(r: &plumb_core::review::ApplyResult) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(x) = &r.refused {
        lines.push(format!(
            "plumb mentions --apply: refused, nothing written: {}",
            plural(x.lines.len(), "bad line", "bad lines")
        ));
        for l in &x.lines {
            let rule = l
                .rule
                .map(|r| format!(" ({})", r.as_str()))
                .unwrap_or_default();
            lines.push(format!(
                "line {}: {}{rule}: {}",
                l.line,
                l.code,
                esc(&l.message)
            ));
        }
        lines.extend(notlinks_problem_lines(&r.notlinks_problems));
        return lines;
    }
    if r.edits.is_empty() {
        lines.push("plumb mentions --apply: nothing to change".into());
    }
    for x in &r.edits {
        let verb = if x.kind == "create" {
            "created"
        } else {
            "modified"
        };
        lines.push(format!("{verb} {}", esc(x.path.as_str())));
    }
    lines.push(format!(
        "{} accepted, {} rejected, {} already linked, {} already dismissed, {} undecided",
        r.accepted, r.rejected, r.already_linked, r.already_dismissed, r.undecided
    ));
    lines.extend(notlinks_problem_lines(&r.notlinks_problems));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use plumb_core::model::RelPath;
    use plumb_core::validate::finding::{Issue, RuleCode};

    /// 011 T024 (contracts/cli.md): the setting line is valid TOML: `"` and `\` escaped, a
    /// control character (here a tab) as `\uXXXX`; the existing entries come first.
    #[test]
    fn quiet_terms_setting_escapes_as_toml_basic_strings() {
        use plumb_core::mentions::{CommonTerm, MentionsRequest, mentions};
        let schema = plumb_core::schema::parse_schema(
            "schema_version = 1\n\n[terms]\nfield = \"defines\"\ndescription = \"Terms.\"\n\n\
             [doc_types.note]\ndescription = \"A note.\"\nid_prefix = \"note\"\ndir = \"notes\"\n\n\
             [ref_types.uses-term]\ndescription = \"Uses a term.\"\nclass = \"soft\"\n\n\
             [mentions]\nterms = \"uses-term\"\nquiet_terms = [\"Ledger\"]\n",
        )
        .unwrap();
        let corpus = plumb_core::Corpus::new(schema);
        let mut run = mentions(
            &corpus,
            &MentionsRequest {
                targets: &[],
                touched: false,
                all: false,
            },
        );
        run.result.common_terms = vec![CommonTerm {
            term: "Sluice \"B\"\\2\t".to_string(),
            defined_in: "def-sluice".to_string(),
            documents: 4,
            scanned: 9,
            mentions: 1,
        }];
        let lines = common_term_lines(&run.result);
        assert_eq!(
            lines,
            [
                "Common term `Sluice \"B\"\\2\\t` (defined in def-sluice): open mentions in 4 of 9 documents (1 mention); too common to review one by one.",
                "To stop reporting their mentions, set in plumb.toml under [mentions]:",
                "quiet_terms = [\"Ledger\", \"Sluice \\\"B\\\"\\\\2\\u0009\"]",
            ]
        );
        // The line parses back to the entries.
        let parsed: toml::Table = lines[2].parse().unwrap();
        assert_eq!(
            parsed["quiet_terms"],
            toml::Value::Array(vec![
                toml::Value::String("Ledger".into()),
                toml::Value::String("Sluice \"B\"\\2\t".into()),
            ])
        );
    }

    /// US4 review nit: the other items of a set are named through one source or several.
    #[test]
    fn ambiguous_name_line_names_one_or_several_other_sources() {
        use plumb_core::mentions::AmbiguousName;
        use plumb_core::model::Address;
        let addr = |s: &str| Address::parse(s).unwrap();
        let mut a = AmbiguousName {
            name: "Month close".into(),
            field: "#heading".into(),
            documents: vec![],
            sections: vec![addr("note-c#close")],
            others: vec![addr("note-a"), addr("note-b")],
            other_sources: 2,
        };
        assert_eq!(
            ambiguous_name_line(&a),
            "ambiguous name `Month close` (field #heading): carried by note-c#close and, \
             through other name sources, by note-a, note-b; never matched"
        );
        a.other_sources = 1;
        a.others.pop();
        assert_eq!(
            ambiguous_name_line(&a),
            "ambiguous name `Month close` (field #heading): carried by note-c#close and, \
             through another name source, by note-a; never matched"
        );
    }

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
                plumb_owned_files: 0,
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
            "plumb lock: refused (0 unresolved, 0 escalated, 1 finding in touched files)"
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

    /// Review 012-us1-1 nit: a changed pair that differs only in its commands or its marker
    /// still says what changed, never just the place.
    #[test]
    fn changed_text_names_commands_or_marker_when_nothing_else_differs() {
        use plumb_core::mention_changes::MentionElement;
        use plumb_core::mentions::{Mention, MentionKind, MentionStatus};
        let addr = |s: &str| plumb_core::model::Address::parse(s).unwrap();
        let m = |link: &str, marker: &str| {
            MentionElement::Mention(Mention {
                path: RelPath::new("notes/a.md").unwrap(),
                line: 3,
                column: 5,
                source: addr("note-a"),
                target: addr("note-b"),
                kind: MentionKind::Address,
                text: "note-b".into(),
                status: MentionStatus::Unlinked,
                ref_type: None,
                link_command: Some(link.into()),
                marker: Some(marker.into()),
                notlink_command: "plumb notlink x".into(),
                other_candidates: Vec::new(),
                generated: false,
            })
        };
        assert_eq!(
            changed_text(
                &m("plumb link a", "<!-- m -->"),
                &m("plumb link b", "<!-- m -->")
            ),
            "notes/a.md:3:5 note-b commands changed"
        );
        assert_eq!(
            changed_text(
                &m("plumb link a", "<!-- m -->"),
                &m("plumb link a", "<!-- n -->")
            ),
            "notes/a.md:3:5 note-b marker changed"
        );
        assert_eq!(
            changed_text(
                &m("plumb link a", "<!-- m -->"),
                &m("plumb link b", "<!-- n -->")
            ),
            "notes/a.md:3:5 note-b commands and marker changed"
        );
    }
}
