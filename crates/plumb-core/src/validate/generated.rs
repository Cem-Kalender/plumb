//! 012 FR-043, FR-044 (research R8; data-model.md "Findings `generated.marker`,
//! `generated.unknown`"): plumb markers inside generated files, and `[corpus] generated` globs
//! that match no corpus file.

use super::Pending;
use super::finding::{Issue, RuleCode};
use crate::Corpus;
use crate::model::RelPath;
use crate::parse::Document;

/// FR-043: every plumb marker (as parsing reads it) in a generated file, at its line, value the
/// marker as written: a regeneration drops it. The reference it declares still counts.
pub fn check_markers(corpus: &Corpus, docs: &[Document], out: &mut Vec<Pending>) {
    if corpus.schema.corpus.generated.is_empty() {
        return;
    }
    for d in docs.iter().filter(|d| corpus.is_generated(&d.path)) {
        for (line, raw) in &d.plumb_markers {
            out.push(Pending::plain(
                Issue::new(
                    RuleCode::GeneratedMarker,
                    *line,
                    raw.as_str(),
                    format!(
                        "{} is a generated file ([corpus] generated): a regeneration drops this marker",
                        d.path
                    ),
                    "declare it in the source the file is generated from, then regenerate (the generated file then carries it)",
                )
                .at(&d.path),
            ));
        }
    }
}

/// FR-044: each `[corpus] generated` glob that matches no corpus file, at `plumb.toml` on the
/// line of the `generated` key (as 007's `path-root.unknown`), in the order written.
pub fn check_unknown(corpus: &Corpus, out: &mut Vec<Pending>) {
    let c = &corpus.schema.corpus;
    if c.generated.is_empty() {
        return;
    }
    let Ok(toml) = RelPath::new(crate::SCHEMA_FILE) else {
        return;
    };
    for g in &c.generated {
        let Ok(glob) = globset::GlobBuilder::new(g).literal_separator(true).build() else {
            continue;
        };
        let m = glob.compile_matcher();
        if corpus.files().keys().any(|p| m.is_match(p.as_str())) {
            continue;
        }
        out.push(Pending::plain(
            Issue::new(
                RuleCode::GeneratedUnknown,
                c.generated_line,
                g.as_str(),
                format!("generated glob `{g}` matches no corpus file"),
                "correct the glob so it matches the generated files of the corpus, or remove it",
            )
            .at(&toml),
        ));
    }
}
