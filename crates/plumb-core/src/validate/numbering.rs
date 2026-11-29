//! 006 numbering findings (US5): `numbering.duplicate` (FR-031) and
//! `numbering.unknown-register` (FR-030). `citation.undefined` (FR-034) comes with the citation
//! scan (T056).

use super::finding::{Issue, RuleCode};
use super::{Hint, Pending};
use crate::Corpus;
use crate::model::{Location, RelPath};
use crate::numbering::{self, KeyIndex};
use crate::parse::Document;

pub fn check(corpus: &Corpus, docs: &[Document], out: &mut Vec<Pending>) {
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
}
