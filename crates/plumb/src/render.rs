//! Text output: a rendering of the same result as JSON, one line per item. Never a source of
//! information the JSON lacks (Principle IV).

use plumb_core::output::OutputError;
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
    format!("error ({}): {loc}{}", e.kind, esc(&e.message))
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
    s
}

/// The last line of `validate` text output.
pub fn validate_summary(v: &Validation) -> String {
    let r = &v.result;
    let mut s = match r.findings.len() {
        0 => format!("plumb validate: no findings in {} files", r.files),
        1 => format!("plumb validate: 1 finding in {} files", r.files),
        n => format!("plumb validate: {n} findings in {} files", r.files),
    };
    if !v.complete {
        s.push_str(" (incomplete: some input could not be processed)");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use plumb_core::model::RelPath;
    use plumb_core::validate::finding::{Issue, RuleCode};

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
