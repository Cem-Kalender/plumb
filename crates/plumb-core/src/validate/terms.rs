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

/// Normalized term → every declaration (path, line, as written), sorted: the order in which
/// `term.duplicate` picks its value, and (011 FR-021) the order whose first declaration gives a
/// term's declared spelling.
fn declarations(docs: &[Document]) -> BTreeMap<String, Vec<(&RelPath, u32, &str)>> {
    let mut by_term: BTreeMap<String, Vec<(&RelPath, u32, &str)>> = BTreeMap::new();
    for d in docs {
        for t in &d.terms {
            crate::work::step(1);
            by_term.entry(normalize_term(&t.term)).or_default().push((
                &d.path,
                t.line,
                t.term.as_str(),
            ));
        }
    }
    for decls in by_term.values_mut() {
        decls.sort();
    }
    by_term
}

/// 011 FR-021 (research R4 "spelling"): every declared term's declared spelling, by its
/// normalized form: the spelling of its first declaration in (path, line) order, declarations on
/// one line by their text in byte order (the order `term.duplicate` sorts in to pick its value).
pub fn declared_spellings(docs: &[Document]) -> BTreeMap<String, String> {
    declarations(docs)
        .into_iter()
        .map(|(term, decls)| (term, decls[0].2.to_string()))
        .collect()
}

pub fn check(docs: &[Document], out: &mut Vec<Pending>) {
    for (term, decls) in declarations(docs) {
        let files: BTreeSet<&RelPath> = decls.iter().map(|(p, _, _)| *p).collect();
        if files.len() < 2 {
            continue;
        }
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

/// 011 FR-024 (research R5; data-model.md finding `quiet-term.unknown`): each `[mentions]
/// quiet_terms` entry that no document declares (compared normalized), at `plumb.toml` on the
/// line of the `quiet_terms` key, with the closest declared term (`hints::closest` over the
/// normalized forms) in its declared spelling. Entries come in file order.
pub fn check_quiet(docs: &[Document], schema: &crate::schema::Schema, out: &mut Vec<Pending>) {
    let m = &schema.mentions;
    if m.quiet_terms.is_empty() {
        return;
    }
    let spellings = declared_spellings(docs);
    let field = schema.terms.as_ref().map_or("", |t| t.field.as_str());
    let Ok(toml) = RelPath::new(crate::SCHEMA_FILE) else {
        return;
    };
    for entry in &m.quiet_terms {
        let normalized = normalize_term(entry);
        if spellings.contains_key(&normalized) {
            continue;
        }
        let f = Issue::new(
            RuleCode::QuietTermUnknown,
            m.quiet_terms_line,
            entry.as_str(),
            format!("quiet term `{entry}` is declared by no document"),
            format!(
                "remove it from [mentions] quiet_terms in plumb.toml, or declare the term in a document's `{field}`"
            ),
        )
        .at(&toml);
        let hint = crate::hints::closest(&normalized, spellings.keys().map(String::as_str))
            .and_then(|t| spellings.get(&t).cloned());
        out.push(match hint {
            Some(h) => Pending::new(f, super::Hint::Exact(h)),
            None => Pending::plain(f),
        });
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
