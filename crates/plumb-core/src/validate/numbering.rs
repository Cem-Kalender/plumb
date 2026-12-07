//! 006 numbering findings (US5): `numbering.duplicate` (FR-031),
//! `numbering.unknown-register` (FR-030), 007's `numbering.unknown-section` (007/FR-003)
//! and, for numberings with `undefined = "finding"` only, `citation.undefined` (FR-034) from
//! the mention scan's citations (never reading `plumb.notlinks`).

use super::finding::{Issue, RuleCode};
use super::{Hint, Pending};
use crate::model::{Location, RelPath};
use crate::numbering::{self, KeyIndex};
use crate::parse::Document;
use crate::{Corpus, Parsed};

pub fn check(corpus: &Corpus, parsed: &Parsed, out: &mut Vec<Pending>) {
    let docs: &[Document] = &parsed.documents;
    let schema = &corpus.schema;
    if schema.numberings.is_empty() {
        return;
    }
    let toml = RelPath::new("plumb.toml").expect("valid path");
    for (name, id) in numbering::unknown_registers(schema, docs) {
        let f = Issue::new(
            RuleCode::NumberingUnknownRegister,
            1,
            id,
            format!("register `{id}` of numbering `{name}` names no document"),
            format!(
                "set `registers` of [numberings.{name}] in plumb.toml to the ID of the document that defines the keys, or create that document"
            ),
        )
        .at(&toml);
        let ids = docs
            .iter()
            .filter_map(|d| d.id.as_ref().map(|i| i.as_str().to_string()));
        out.push(Pending::new(f, Pending::closest(id, ids)));
    }
    let compiled = numbering::compile(schema);
    unknown_sections(&compiled, docs, &toml, out);
    unknown_binds(corpus, parsed, &toml, out);
    let files = corpus.files();
    let index = KeyIndex::build(&compiled, docs, |di| {
        files.get(&docs[di].path).map(String::as_str)
    });
    for group in index.duplicates() {
        let path = &docs[group[0].doc].path;
        for d in &group {
            let mut f = Issue::new(
                RuleCode::NumberingDuplicate,
                d.line,
                d.key.as_str(),
                format!(
                    "key `{}` of numbering `{}` is defined {} times in this register",
                    d.key,
                    d.numbering,
                    group.len()
                ),
                "keep one definition of the key in the register and give the others their own keys",
            )
            .at(path);
            f.related = group
                .iter()
                .filter(|o| o.line != d.line)
                .map(|o| Location {
                    path: path.clone(),
                    line: o.line,
                })
                .collect();
            out.push(Pending::new(f, Hint::None));
        }
    }
    // FR-034: strict numberings' undefined citations (the same scan as `plumb mentions`).
    for u in crate::mentions::strict_undefined(corpus, parsed) {
        let f = Issue::new(
            RuleCode::CitationUndefined,
            u.line,
            u.key.as_str(),
            format!(
                "key `{}` of numbering `{}` is not defined in any register",
                u.key, u.numbering
            ),
            "define the key in a register or correct the citation",
        )
        .at(&u.path);
        out.push(Pending::new(f, Hint::None));
    }
    // 008 FR-025: ambiguous citations with a candidate of a strict numbering.
    for a in crate::mentions::strict_ambiguous(corpus, parsed) {
        let definitions: Vec<&str> = a.definitions.iter().map(|d| d.as_str()).collect();
        let f = Issue::new(
            RuleCode::CitationAmbiguous,
            a.line,
            a.text.as_str(),
            format!(
                "`{}` has several definitions for this file: {}",
                a.text,
                definitions.join(", ")
            ),
            "write the entry or section address, or bind the region to one numbering with `binds`",
        )
        .at(&a.path);
        out.push(Pending::new(f, Hint::None));
    }
}

/// 008 FR-024 (contracts/schema-toml.md `numbering.unknown-bind`): one finding per (numbering,
/// entry) of `binds` whose region is empty, with the closest document ID or anchor as the hint
/// for `doc:` entries. Output order is `sort_findings`', as for every other finding.
fn unknown_binds(corpus: &Corpus, parsed: &Parsed, toml: &RelPath, out: &mut Vec<Pending>) {
    use crate::bindings::{Unbound, region};
    let docs = &parsed.documents;
    let ids = || {
        docs.iter()
            .filter_map(|d| d.id.as_ref().map(|i| i.as_str().to_string()))
    };
    for n in corpus.schema.numberings.values() {
        let name = n.name.as_str();
        for entry in &n.binds {
            let Err(why) = region(entry, parsed) else {
                continue;
            };
            let (reason, hint) = match why {
                Unbound::NoDocument { id } => (
                    format!("no document has the ID `{id}`"),
                    Pending::closest(&id, ids()),
                ),
                Unbound::NotUnique { id } => {
                    (format!("`{id}` is not a unique document ID"), Hint::None)
                }
                Unbound::NoAnchor { id, anchor } => {
                    let anchors = docs
                        .iter()
                        .filter(|d| d.id.as_ref().is_some_and(|i| i.as_str() == id))
                        .flat_map(|d| d.sections.iter().map(|s| s.anchor.as_str().to_string()))
                        .collect::<Vec<_>>();
                    (
                        format!("`{id}` declares no anchor `{anchor}` (or declares it twice)"),
                        Pending::closest(&anchor, anchors),
                    )
                }
                Unbound::NoFile => ("no corpus file matches it".to_string(), Hint::None),
            };
            let written = entry.as_written();
            let f = Issue::new(
                RuleCode::NumberingUnknownBind,
                1,
                written.as_str(),
                format!(
                    "`binds` entry `{written}` of numbering `{name}` names no part of the corpus: {reason}"
                ),
                format!(
                    "set `binds` of [numberings.{name}] to a document, section, glob or type of the corpus, or remove the entry"
                ),
            )
            .at(toml);
            out.push(Pending::new(f, hint));
        }
    }
}

/// 007 FR-003 (contracts/schema-toml.md "Validation finding `numbering.unknown-section`"): one
/// finding per (numbering, address) of `sections` that names no section of a register, in
/// (numbering, address) order, with the per-reason closest-name hint. An anchor the document
/// declares twice is not reported here (`anchor.duplicate` is).
fn unknown_sections(
    compiled: &[numbering::CompiledNumbering<'_>],
    docs: &[Document],
    toml: &RelPath,
    out: &mut Vec<Pending>,
) {
    for n in compiled {
        let name = n.numbering.name.as_str();
        for addr in &n.numbering.sections {
            let (id, anchor) = (addr.doc_id(), addr.anchor().unwrap_or_default());
            let doc = docs
                .iter()
                .find(|d| d.id.as_ref().is_some_and(|i| i.as_str() == id));
            let (reason, hint) = match doc {
                None => (
                    format!("no document has the ID `{id}`"),
                    Pending::closest(
                        id,
                        docs.iter()
                            .filter_map(|d| d.id.as_ref().map(|i| i.as_str().to_string())),
                    ),
                ),
                Some(d) if !n.is_register(d) => (
                    format!("`{id}` is not a register of the numbering"),
                    Pending::closest(
                        id,
                        docs.iter()
                            .filter(|d| n.is_register(d))
                            .filter_map(|d| d.id.as_ref().map(|i| i.as_str().to_string())),
                    ),
                ),
                Some(d) if !d.sections.iter().any(|s| s.anchor.as_str() == anchor) => (
                    format!("`{id}` declares no anchor `{anchor}`"),
                    Pending::closest(
                        anchor,
                        d.sections.iter().map(|s| s.anchor.as_str().to_string()),
                    ),
                ),
                Some(_) => continue,
            };
            let f = Issue::new(
                RuleCode::NumberingUnknownSection,
                1,
                addr.as_str(),
                format!(
                    "section `{addr}` of numbering `{name}` names no section of a register: {reason}"
                ),
                format!(
                    "set `sections` of [numberings.{name}] to an anchored section of one of its registers, or add the anchor marker under the heading of the definition section"
                ),
            )
            .at(toml);
            out.push(Pending::new(f, hint));
        }
    }
}
