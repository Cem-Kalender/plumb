//! Text output: a rendering of the same result as JSON, one line per item. Never a source of
//! information the JSON lacks (Principle IV).

use plumb_core::output::OutputError;
use plumb_core::validate::Validation;
use plumb_core::validate::finding::Finding;

/// `error: <path>:<line>: <message>` (path and line omitted when unknown).
pub fn error_line(e: &OutputError) -> String {
    let mut loc = String::new();
    if let Some(p) = &e.path {
        loc.push_str(p);
        if let Some(l) = e.line {
            loc.push_str(&format!(":{l}"));
        }
        loc.push_str(": ");
    }
    if let Some(k) = &e.key {
        loc.push_str(&format!("[{k}] "));
    }
    format!("error ({}): {loc}{}", e.kind, e.message)
}

/// `<path>:<line>: <rule>: <message> [<value>] — fix: <fix>` plus suggestion and related.
pub fn finding_line(f: &Finding) -> String {
    let mut s = format!("{}:{}: {}: {}", f.path, f.line, f.rule.as_str(), f.message);
    if !f.value.is_empty() {
        s.push_str(&format!(" [{}]", f.value));
    }
    s.push_str(&format!(" — fix: {}", f.fix));
    if let Some(sug) = &f.suggestion {
        s.push_str(&format!(" (did you mean `{sug}`?)"));
    }
    for r in &f.related {
        s.push_str(&format!("\n    see {}:{}", r.path, r.line));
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
            message: "m".into(),
        };
        assert_eq!(error_line(&e), "error (schema): plumb.toml: [doc_types] m");
    }
}
