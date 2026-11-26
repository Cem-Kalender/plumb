//! Duplicate term declarations (US7, FR-036; data-model.md `TermsDef`).
//!
//! Terms are declared explicitly in the schema's terms field; prose is never read. Two
//! declarations are the same term when their normalized forms are equal. Normalization is
//! case-fold plus whitespace collapse, nothing else:
//! - case: Rust's `str::to_lowercase` — the Unicode default lowercase mapping (full mappings,
//!   deterministic, locale-independent). It is not full case folding: `ß` and `ss` stay
//!   different, so `Straße` and `STRASSE` are different terms;
//! - whitespace: leading and trailing Unicode whitespace removed, every inner run (spaces, tabs,
//!   newlines, …) replaced by one space.
//!
//! Reporting: a term declared in more than one file gets one `term.duplicate` finding, at its
//! first declaration in (path, line) order, with the term as written there as value; `related`
//! lists every other declaration in the same order. The same term declared twice in one file
//! only is not a finding (FR-036 says "in different files"); when the term is also declared in
//! another file, both declarations of that file are listed. No suggestion: which file should
//! keep the definition is a decision, not a deterministic fix (research R14).

use std::collections::{BTreeMap, BTreeSet};

use super::Pending;
use super::finding::{Issue, RuleCode};
use crate::model::{Location, RelPath};
use crate::parse::Document;

/// The normalized form under which two declarations are the same term.
pub fn normalize_term(term: &str) -> String {
    term.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn check(docs: &[Document], out: &mut Vec<Pending>) {
    // Normalized term → every declaration (path, line, as written), in (path, line) order.
    let mut by_term: BTreeMap<String, Vec<(&RelPath, u32, &str)>> = BTreeMap::new();
    for d in docs {
        for t in &d.terms {
            by_term.entry(normalize_term(&t.term)).or_default().push((
                &d.path,
                t.line,
                t.term.as_str(),
            ));
        }
    }
    for (term, mut decls) in by_term {
        let files: BTreeSet<&RelPath> = decls.iter().map(|(p, _, _)| *p).collect();
        if files.len() < 2 {
            continue;
        }
        decls.sort();
        let (path, line, written) = decls[0];
        let mut f = Issue::new(
            RuleCode::TermDuplicate,
            line,
            written,
            format!(
                "term `{term}` is declared {} times in {} files; each term must be defined in one file",
                decls.len(),
                files.len()
            ),
            "keep the declaration in the one file that defines the term, remove it from the others, and reference that definition (for example with `uses-term`) where the term is used",
        )
        .at(path);
        f.related = decls[1..]
            .iter()
            .map(|(p, l, _)| Location {
                path: (*p).clone(),
                line: *l,
            })
            .collect();
        out.push(Pending::plain(f));
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_term;

    #[test]
    fn normalization_is_case_and_whitespace_only() {
        assert_eq!(normalize_term("  Payment \t Term\n"), "payment term");
        assert_eq!(normalize_term("ÉCHÉANCE"), "échéance");
        assert_eq!(normalize_term("Straße"), "straße");
        assert_eq!(normalize_term("STRASSE"), "strasse");
        assert_eq!(normalize_term("payment-term"), "payment-term");
        assert_ne!(
            normalize_term("payment terms"),
            normalize_term("payment term")
        );
        // Unicode whitespace (no-break space U+00A0, ideographic space U+3000) collapses too.
        assert_eq!(normalize_term("payment\u{a0}\u{3000}term"), "payment term");
    }
}
